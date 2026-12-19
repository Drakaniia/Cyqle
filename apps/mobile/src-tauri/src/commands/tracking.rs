//! Tracking commands (Epics 3.5, 3.6). Reads come from the cache and work offline; writes go to
//! the API (no offline write queue in v1, spec §9) and then pull the change back into the cache.

use crate::cache;
use crate::error::Result;
use crate::session::Core;
use crate::sync;
use api_types::{
    BbtLog, BbtLogPut, Cycle, CycleCreate, CyclePatch, DayLog, DayLogPut, ExcludeReason, LifeStage,
    LifeStageCreate, LifeStageEntry, Me, MePatch, Pregnancy, PregnancyCreate, PregnancyOutcome,
    PregnancyPatch, SymptomCatalog, Temperature, TestLog, TestLogPut, TestResult, TestType, Units,
};
use chrono::NaiveDate;
use cycle_engine::{BbtReading, BbtShift, Input, Insights, Mode, Period, Phase, Prediction, Stage};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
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
    /// Dated life-stage history, oldest first.
    life_stages: Vec<LifeStageEntry>,
    /// Pregnancy records, newest first.
    pregnancies: Vec<Pregnancy>,
    /// Active life-stage mode in effect today.
    current_mode: LifeStage,
    /// Ongoing pregnancy record, if any.
    active_pregnancy: Option<Pregnancy>,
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
    /// UTC epoch seconds of the last successful sync, for stale-data indicators (Epic 7.1).
    last_synced_at: Option<i64>,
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
    let life_stages = cache.life_stages()?;
    let pregnancies = cache.pregnancies()?;
    let fallback_stage: Option<LifeStage> = cache
        .get(cache::LIFE_STAGE)?
        .and_then(|s| serde_json::from_str(&s).ok());
    let me: Option<Me> = cache
        .get(cache::ME)?
        .and_then(|json| serde_json::from_str(&json).ok());
    let last_synced_at: Option<i64> = cache
        .get(cache::LAST_SYNCED_AT)?
        .and_then(|s| s.parse().ok());
    // shortcut: the device's date, while the server uses `users.timezone`. They differ only for
    // a user away from their home timezone; use `me.timezone` once a tz database ships.
    let today = chrono::Local::now().date_naive();
    let stages = build_engine_stages(&life_stages, &pregnancies);
    let current_mode = life_stages
        .iter()
        .filter(|s| s.started_on <= today)
        .max_by_key(|s| s.started_on)
        .map(|s| s.mode)
        .or(fallback_stage)
        .unwrap_or(LifeStage::Period);
    let active_pregnancy = pregnancies
        .iter()
        .find(|p| p.outcome == PregnancyOutcome::Ongoing)
        .cloned();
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
        stages,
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
        life_stages,
        pregnancies,
        current_mode,
        active_pregnancy,
        synced: cache.sync_rev()? > 0 || me.is_some(),
        last_synced_at,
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
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if typical_length.is_some() {
            cache.patch_guest_me(&MePatch {
                typical_cycle_length: typical_length,
                ..MePatch::default()
            })?;
        }
        if let Some(start) = last_start {
            cache.upsert_cycle(&Cycle {
                id: guest_id("guest-cycle"),
                start,
                end: None,
                excluded: false,
                exclude_reason: None,
                keep_outlier: false,
                version: 1,
            })?;
        }
        return Ok(());
    }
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
    if !state.signed_in(&app)? {
        return state.cache(&app)?.upsert_cycle(&Cycle {
            id: guest_id("guest-cycle"),
            start,
            end: None,
            excluded: false,
            exclude_reason: None,
            keep_outlier: false,
            version: 1,
        });
    }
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
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if let Some(mut cycle) = cache.cycle_by_id(&id)? {
            cycle.end = end;
            cycle.version += 1;
            cache.upsert_cycle(&cycle)?;
        }
        return Ok(());
    }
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
    if !state.signed_in(&app)? {
        return state.cache(&app)?.delete_cycle_local(&id);
    }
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
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if empty {
            return cache.delete_day_log_local(date);
        }
        return cache.upsert_day_log(&DayLog {
            date,
            flow: log.flow,
            data: log.data,
            version: version.max(1),
        });
    }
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
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        return match bbt {
            Some(body) => cache.upsert_bbt_log(&BbtLog {
                date,
                celsius: body.celsius,
                time: body.time,
                disturbed: body.disturbed,
                version: version.max(1),
            }),
            None => cache.delete_bbt_log_local(date),
        };
    }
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
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        return match result {
            Some(res) => cache.upsert_test_log(&TestLog {
                date,
                kind,
                result: res,
                version: version.max(1),
            }),
            None => cache.delete_test_log_local(date, kind),
        };
    }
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
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if let Some(mut cycle) = cache.cycle_by_id(&id)? {
            cycle.excluded = excluded;
            cycle.exclude_reason = if excluded { exclude_reason } else { None };
            cycle.keep_outlier = keep_outlier;
            cycle.version += 1;
            cache.upsert_cycle(&cycle)?;
        }
        return Ok(());
    }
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
    if !state.signed_in(&app)? {
        return state.cache(&app)?.patch_guest_me(&patch);
    }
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

/// Switches the user's life stage (Period, TTC, Perimenopause) via `POST /v1/life-stages`.
#[tauri::command]
pub async fn switch_life_stage(
    app: AppHandle,
    core: State<'_, Core>,
    mode: LifeStage,
    started_on: Option<NaiveDate>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        cache.upsert_life_stage(&LifeStageEntry {
            id: guest_id("guest-stage"),
            mode,
            started_on: started_on.unwrap_or_else(|| chrono::Local::now().date_naive()),
            ended_on: None,
            version: 1,
        })?;
        if let Ok(value) = serde_json::to_string(&mode) {
            cache.set(cache::LIFE_STAGE, &value)?;
        }
        return Ok(());
    }
    let body = LifeStageCreate { mode, started_on };
    state
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.create_life_stage(&t, body).await }
        })
        .await?;
    if let Ok(value) = serde_json::to_string(&mode) {
        let _ = state
            .cache(&app)
            .and_then(|c| c.set(cache::LIFE_STAGE, &value));
    }
    sync::pull(&mut state, &app, api).await
}

/// Starts pregnancy mode via `POST /v1/pregnancy` (Epic 5.2).
#[tauri::command]
pub async fn start_pregnancy(
    app: AppHandle,
    core: State<'_, Core>,
    lmp_date: NaiveDate,
    due_override: Option<NaiveDate>,
    started_on: Option<NaiveDate>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        let stage_id = guest_id("guest-stage");
        let start_date = started_on.unwrap_or_else(|| chrono::Local::now().date_naive());
        cache.upsert_life_stage(&LifeStageEntry {
            id: stage_id.clone(),
            mode: LifeStage::Pregnancy,
            started_on: start_date,
            ended_on: None,
            version: 1,
        })?;
        cache.upsert_pregnancy(&Pregnancy {
            id: guest_id("guest-preg"),
            life_stage_id: Some(stage_id),
            lmp_date,
            due_date: due_override.unwrap_or_else(|| lmp_date + chrono::Days::new(280)),
            due_override,
            outcome: PregnancyOutcome::Ongoing,
            ended_on: None,
            version: 1,
        })?;
        if let Ok(value) = serde_json::to_string(&LifeStage::Pregnancy) {
            cache.set(cache::LIFE_STAGE, &value)?;
        }
        return Ok(());
    }
    let body = PregnancyCreate {
        lmp_date,
        due_override,
        started_on,
    };
    state
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.create_pregnancy(&t, body).await }
        })
        .await?;
    if let Ok(value) = serde_json::to_string(&LifeStage::Pregnancy) {
        let _ = state
            .cache(&app)
            .and_then(|c| c.set(cache::LIFE_STAGE, &value));
    }
    sync::pull(&mut state, &app, api).await
}

/// Updates pregnancy dates or ends the pregnancy (postpartum / ended transition) via `PATCH /v1/pregnancy/{id}`.
#[tauri::command]
pub async fn update_pregnancy(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    version: i32,
    patch: PregnancyPatch,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if let Some(mut p) = cache.pregnancy_by_id(&id)? {
            if let Some(lmp) = patch.lmp_date {
                p.lmp_date = lmp;
            }
            if let Some(due_override) = patch.due_override {
                p.due_override = due_override;
            }
            p.due_date = p.due_override.unwrap_or_else(|| p.lmp_date + chrono::Days::new(280));
            if let Some(outcome) = patch.outcome {
                p.outcome = outcome;
            }
            if let Some(ended_on) = patch.ended_on {
                p.ended_on = Some(ended_on);
            }
            p.version += 1;
            cache.upsert_pregnancy(&p)?;
        }
        if patch
            .outcome
            .is_some_and(|o| o != PregnancyOutcome::Ongoing)
        {
            let next_mode = patch.next_mode.unwrap_or(LifeStage::Period);
            cache.upsert_life_stage(&LifeStageEntry {
                id: guest_id("guest-stage"),
                mode: next_mode,
                started_on: patch
                    .ended_on
                    .unwrap_or_else(|| chrono::Local::now().date_naive()),
                ended_on: None,
                version: 1,
            })?;
            if let Ok(value) = serde_json::to_string(&next_mode) {
                cache.set(cache::LIFE_STAGE, &value)?;
            }
        }
        return Ok(());
    }
    state
        .authed(&app, api, |t| {
            let id = &id;
            let patch = &patch;
            async move { api.patch_pregnancy(&t, id, version, patch).await }
        })
        .await?;
    if patch
        .outcome
        .is_some_and(|o| o != PregnancyOutcome::Ongoing)
        && let Ok(value) = serde_json::to_string(&patch.next_mode.unwrap_or(LifeStage::Period))
    {
        let _ = state
            .cache(&app)
            .and_then(|c| c.set(cache::LIFE_STAGE, &value));
    }
    sync::pull(&mut state, &app, api).await
}

fn guest_id(prefix: &str) -> String {
    format!("{prefix}-{}", chrono::Utc::now().timestamp_millis())
}

fn build_engine_stages(life_stages: &[LifeStageEntry], pregnancies: &[Pregnancy]) -> Vec<Stage> {
    let preg_by_stage: HashMap<&str, &Pregnancy> = pregnancies
        .iter()
        .filter_map(|p| p.life_stage_id.as_deref().map(|sid| (sid, p)))
        .collect();
    life_stages
        .iter()
        .map(|s| {
            let mode = match s.mode {
                LifeStage::Period => Mode::Period,
                LifeStage::Ttc => Mode::TryingToConceive,
                LifeStage::Perimenopause => Mode::Perimenopause,
                LifeStage::Pregnancy => match preg_by_stage.get(s.id.as_str()) {
                    Some(p) => Mode::Pregnancy {
                        lmp: p.lmp_date,
                        due_override: p.due_override,
                    },
                    None => Mode::Period,
                },
            };
            Stage {
                since: s.started_on,
                mode,
            }
        })
        .collect()
}
