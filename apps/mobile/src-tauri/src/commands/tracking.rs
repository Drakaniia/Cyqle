//! Tracking commands (Epics 3.5, 3.6). Reads come from the cache and work offline; writes go to
//! the API (no offline write queue in v1, spec §9) and then pull the change back into the cache.

use crate::cache;
use crate::error::Result;
use crate::session::Core;
use crate::sync;
use api_types::{
    BbtLog, BbtLogPut, Cycle, CycleCreate, CyclePatch, DayLog, DayLogPut, ExcludeReason, Me,
    MePatch, SymptomCatalog, Temperature, TestLog, TestLogPut, TestResult, TestType, Units,
};
use chrono::NaiveDate;
use cycle_engine::{BbtReading, BbtShift, Input, Insights, Period, Phase, Prediction};
use serde::Serialize;
use std::collections::BTreeMap;
use tauri::{AppHandle, State};

/// How often a symptom key appeared in each cycle phase (Epic 4.5, spec §3.9).
#[derive(Serialize)]
pub struct SymptomPhaseCount {
    pub key: String,
    pub menstrual: u32,
    pub follicular: u32,
    pub ovulatory: u32,
    pub luteal: u32,
    pub total: u32,
}

/// Everything the Home, Calendar, Daily log and Insights screens show, from the cache.
#[derive(Serialize)]
pub struct Tracking {
    /// The device's local date. Predictions are computed for it.
    today: NaiveDate,
    /// Oldest first.
    cycles: Vec<Cycle>,
    /// Oldest first.
    logs: Vec<DayLog>,
    /// Oldest first.
    bbt: Vec<BbtLog>,
    /// Oldest first.
    tests: Vec<TestLog>,
    /// Detected BBT thermal shift for the current cycle, if any.
    bbt_shift: Option<BbtShift>,
    prediction: Prediction,
    phase: Option<Phase>,
    insights: Insights,
    symptom_by_phase: Vec<SymptomPhaseCount>,
    catalog: Option<SymptomCatalog>,
    me: Option<Me>,
    /// False until the first sync landed, so the UI can tell "nothing logged" from "not loaded".
    synced: bool,
}

/// Pulls changes from the server into the cache. `Offline` leaves the cache as it was.
#[tauri::command]
pub async fn sync(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let mut state = core.lock().await;
    sync::pull(&mut state, &app, &core.api).await
}

#[tauri::command]
pub async fn get_tracking(app: AppHandle, core: State<'_, Core>) -> Result<Tracking> {
    let mut state = core.lock().await;
    let catalog = sync::catalog(&mut state, &app)?;
    let cache = state.cache(&app)?;
    let cycles = cache.cycles()?;
    let logs = cache.day_logs()?;
    let bbt = cache.bbt_logs()?;
    let tests = cache.test_logs()?;
    let me: Option<Me> = cache
        .get(cache::ME)?
        .and_then(|json| serde_json::from_str(&json).ok());
    // shortcut: the device's date, while the server uses `users.timezone`. They differ only for
    // a user away from their home timezone; use `me.timezone` once a tz database ships.
    let today = chrono::Local::now().date_naive();
    let bbt_readings: Vec<BbtReading> = bbt
        .iter()
        .map(|b| BbtReading {
            date: b.date,
            celsius: b.celsius,
            disturbed: b.disturbed,
        })
        .collect();
    let lh_positive: Vec<NaiveDate> = tests
        .iter()
        .filter(|t| {
            t.kind == TestType::Lh && matches!(t.result, TestResult::Positive | TestResult::Peak)
        })
        .map(|t| t.date)
        .collect();
    let input = Input {
        periods: cycles
            .iter()
            .map(|c| Period {
                start: c.start,
                end: c.end,
                excluded: c.excluded,
                keep_outlier: c.keep_outlier,
            })
            .collect(),
        bbt: bbt_readings.clone(),
        lh_positive,
        // Life stages join the input with their API in Epic 5.1, on both sides at once.
        stages: Vec::new(),
        luteal_override: me.as_ref().and_then(|m| m.luteal_length).map(i64::from),
        typical_length: me
            .as_ref()
            .and_then(|m| m.typical_cycle_length)
            .map(i64::from),
    };
    let current_start = cycles.last().map(|c| c.start);
    let current_bbt: Vec<BbtReading> = match current_start {
        Some(start) => bbt_readings
            .into_iter()
            .filter(|r| r.date >= start)
            .collect(),
        None => bbt_readings,
    };
    let bbt_shift = cycle_engine::detect_bbt_shift(&current_bbt);
    let symptom_by_phase = symptom_frequencies(&input, &logs, today);
    Ok(Tracking {
        today,
        prediction: cycle_engine::predict(&input, today),
        phase: cycle_engine::phase_on(&input, today, today),
        insights: cycle_engine::insights(&input),
        symptom_by_phase,
        bbt_shift,
        logs,
        bbt,
        tests,
        synced: cache.sync_rev()? > 0 || me.is_some(),
        cycles,
        catalog,
        me,
    })
}

fn symptom_frequencies(input: &Input, logs: &[DayLog], today: NaiveDate) -> Vec<SymptomPhaseCount> {
    let mut counts: BTreeMap<&str, [u32; 4]> = BTreeMap::new();
    for log in logs {
        if log.data.symptoms.is_empty() {
            continue;
        }
        let Some(phase) = cycle_engine::phase_on(input, log.date, today) else {
            continue;
        };
        let idx = match phase {
            Phase::Menstrual => 0,
            Phase::Follicular => 1,
            Phase::Ovulatory => 2,
            Phase::Luteal => 3,
        };
        for key in &log.data.symptoms {
            counts.entry(key.as_str()).or_default()[idx] += 1;
        }
    }
    let mut out: Vec<SymptomPhaseCount> = counts
        .into_iter()
        .map(|(key, c)| SymptomPhaseCount {
            key: key.to_owned(),
            menstrual: c[0],
            follicular: c[1],
            ovulatory: c[2],
            luteal: c[3],
            total: c[0] + c[1] + c[2] + c[3],
        })
        .collect();
    out.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.key.cmp(&b.key)));
    out
}

/// Onboarding's cycle questions (Epic 3.6). Either answer may be skipped.
#[tauri::command]
pub async fn save_cycle_basics(
    app: AppHandle,
    core: State<'_, Core>,
    last_start: Option<NaiveDate>,
    typical_length: Option<i32>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if typical_length.is_some() {
        let patch = MePatch {
            typical_cycle_length: typical_length,
            ..MePatch::default()
        };
        state
            .authed(&app, api, |t| {
                let patch = &patch;
                async move {
                    let Some((_, version)) = api.me(&t).await? else {
                        return Ok(None);
                    };
                    api.patch_me(&t, version, patch).await
                }
            })
            .await?;
    }
    if let Some(start) = last_start {
        let body = CycleCreate { start, end: None };
        state
            .authed(&app, api, |t| {
                let body = &body;
                async move { api.create_cycle(&t, body).await }
            })
            .await?;
    }
    sync::pull(&mut state, &app, api).await
}

#[tauri::command]
pub async fn start_period(app: AppHandle, core: State<'_, Core>, start: NaiveDate) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    let body = CycleCreate { start, end: None };
    state
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.create_cycle(&t, body).await }
        })
        .await?;
    sync::pull(&mut state, &app, api).await
}

/// Sets the last bleeding day of a period, or reopens it with `end` absent.
#[tauri::command]
pub async fn end_period(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    version: i32,
    end: Option<NaiveDate>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    let body = CyclePatch {
        end: Some(end),
        ..CyclePatch::default()
    };
    state
        .authed(&app, api, |t| {
            let id = &id;
            let body = &body;
            async move { api.patch_cycle(&t, id, version, body).await }
        })
        .await?;
    sync::pull(&mut state, &app, api).await
}

#[tauri::command]
pub async fn delete_period(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    version: i32,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    state
        .authed(&app, api, |t| {
            let id = &id;
            async move { api.delete_cycle(&t, id, version).await }
        })
        .await?;
    sync::pull(&mut state, &app, api).await
}

/// Saves a day's log. `version` is the cached log's, or 0 when there was none. `Conflict` means
/// another device changed it; the UI asks which copy to keep.
#[tauri::command]
pub async fn save_day_log(
    app: AppHandle,
    core: State<'_, Core>,
    date: NaiveDate,
    version: i32,
    log: DayLogPut,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    let empty = log.flow.is_none() && log.data.is_empty();
    let result = if empty && version == 0 {
        Ok(())
    } else if empty {
        state
            .authed(&app, api, |t| async move {
                api.delete_log(&t, date, version).await
            })
            .await
    } else {
        state
            .authed(&app, api, |t| {
                let log = &log;
                async move { api.put_log(&t, date, version, log).await }
            })
            .await
            .map(drop)
    };
    // Pull either way: after a conflict the cache should hold the server's copy.
    let pulled = sync::pull(&mut state, &app, api).await;
    match (result, pulled) {
        (Err(e), _) | (Ok(()), Err(e)) => Err(e),
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// Saves or clears a day's BBT reading (°C). `bbt: None` deletes when `version > 0`.
#[tauri::command]
pub async fn save_bbt(
    app: AppHandle,
    core: State<'_, Core>,
    date: NaiveDate,
    version: i32,
    bbt: Option<BbtLogPut>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    match bbt {
        Some(body) => {
            state
                .authed(&app, api, |t| {
                    let body = &body;
                    async move { api.put_bbt(&t, date, version, body).await }
                })
                .await?;
        }
        None if version > 0 => {
            state
                .authed(&app, api, |t| async move {
                    api.delete_bbt(&t, date, version).await
                })
                .await?;
        }
        None => return Ok(()),
    }
    sync::pull(&mut state, &app, api).await
}

/// Saves or clears an LH or pregnancy test result for `date`.
#[tauri::command]
pub async fn save_test(
    app: AppHandle,
    core: State<'_, Core>,
    date: NaiveDate,
    kind: TestType,
    version: i32,
    result: Option<TestResult>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    match result {
        Some(res) => {
            let body = TestLogPut { kind, result: res };
            state
                .authed(&app, api, |t| {
                    let body = &body;
                    async move { api.put_test(&t, date, version, body).await }
                })
                .await?;
        }
        None if version > 0 => {
            state
                .authed(&app, api, |t| async move {
                    api.delete_test(&t, date, kind, version).await
                })
                .await?;
        }
        None => return Ok(()),
    }
    sync::pull(&mut state, &app, api).await
}

/// Excludes or includes a cycle, or confirms an auto-flagged outlier is real (Epic 4.4).
#[tauri::command]
pub async fn update_cycle_exclusion(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    version: i32,
    excluded: bool,
    exclude_reason: Option<ExcludeReason>,
    keep_outlier: bool,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    let body = CyclePatch {
        excluded: Some(excluded),
        exclude_reason: Some(if excluded { exclude_reason } else { None }),
        keep_outlier: Some(keep_outlier),
        ..CyclePatch::default()
    };
    state
        .authed(&app, api, |t| {
            let id = &id;
            let body = &body;
            async move { api.patch_cycle(&t, id, version, body).await }
        })
        .await?;
    sync::pull(&mut state, &app, api).await
}

/// Updates temperature unit (°C/°F) and/or manual luteal-length override (10 to 16, or null).
#[tauri::command]
pub async fn save_fertility_settings(
    app: AppHandle,
    core: State<'_, Core>,
    temperature: Option<Temperature>,
    luteal_length: Option<Option<i32>>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    let patch = MePatch {
        units: temperature.map(|temperature| Units { temperature }),
        luteal_length,
        ..MePatch::default()
    };
    state
        .authed(&app, api, |t| {
            let patch = &patch;
            async move {
                let Some((_, version)) = api.me(&t).await? else {
                    return Ok(None);
                };
                api.patch_me(&t, version, patch).await
            }
        })
        .await?;
    sync::pull(&mut state, &app, api).await
}
