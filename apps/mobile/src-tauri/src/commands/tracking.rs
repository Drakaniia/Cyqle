//! Tracking commands (Epics 3.5, 3.6). Reads come from the cache and work offline; writes go to
//! the API (no offline write queue in v1, spec §9) and then pull the change back into the cache.

use crate::cache;
use crate::error::Result;
use crate::session::Core;
use crate::sync;
use api_types::{
    BbtLog, BbtLogPut, Cycle, CycleCreate, CyclePatch, DayLog, DayLogPut, ExcludeReason, Flow,
    FlowCycleAction, LifeStage, LifeStageCreate, LifeStageEntry, Me, MePatch, Mucus, Pregnancy,
    PregnancyCreate, PregnancyOutcome, PregnancyPatch, SymptomCatalog, TestLog, TestLogPut,
    TestResult, TestType, flow_cycle_action,
};
use cycle_engine::{BbtReading, BbtShift, Input, Insights, Mode, Period, Phase, Prediction, Stage};
use jiff::{Timestamp, ToSpan, civil::Date};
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
    /// The local date in the selected time zone. Predictions are computed for it.
    today: Date,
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
    let is_partner = state.partner.is_some();
    let cache = if let Some(partner) = &state.partner {
        &partner.cache
    } else {
        state.cache(&app)?
    };
    let fallback_stage: Option<LifeStage> = if is_partner {
        None
    } else {
        cache
            .get(cache::LIFE_STAGE)?
            .and_then(|s| serde_json::from_str(&s).ok())
    };
    let me: Option<Me> = cache
        .get(cache::ME)?
        .and_then(|json| serde_json::from_str(&json).ok());
    let last_synced_at: Option<i64> = cache
        .get(cache::LAST_SYNCED_AT)?
        .and_then(|s| s.parse().ok());
    let synced = cache.sync_rev()? > 0 || me.is_some();
    let cycles = cache.cycles()?;
    let logs = cache.day_logs()?;
    let bbt = cache.bbt_logs()?;
    let tests = cache.test_logs()?;
    let life_stages = cache.life_stages()?;
    let pregnancies = cache.pregnancies()?;
    let today = super::settings::today(me.as_ref());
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
    let lh_positive: Vec<Date> = tests
        .iter()
        .filter(|t| {
            t.kind == TestType::Lh && matches!(t.result, TestResult::Positive | TestResult::Peak)
        })
        .map(|t| t.date)
        .collect();
    let fertile_mucus: Vec<Date> = logs
        .iter()
        .filter(|l| l.data.mucus.is_some_and(Mucus::is_fertile))
        .map(|l| l.date)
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
        fertile_mucus,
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
        synced,
        last_synced_at,
        cycles,
        catalog,
        me,
    })
}

fn symptom_frequencies(input: &Input, logs: &[DayLog], today: Date) -> Vec<SymptomPhaseCount> {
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
    last_start: Option<Date>,
    typical_length: Option<i32>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if typical_length.is_some() {
            cache.patch_guest_me(&MePatch {
                typical_cycle_length: Some(typical_length),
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
            typical_cycle_length: Some(typical_length),
            ..MePatch::default()
        };
        let scoped = state.partner_api(api);
        state
            .authed(&app, &scoped, |t| {
                let patch = &patch;
                let scoped = &scoped;
                async move {
                    let Some((_, version)) = scoped.me(&t).await? else {
                        return Ok(None);
                    };
                    scoped.patch_me(&t, version, patch).await
                }
            })
            .await?;
    }
    if let Some(start) = last_start {
        let body = CycleCreate { start, end: None };
        let scoped = state.partner_api(api);
        let created = state
            .authed(&app, &scoped, |t| {
                let body = &body;
                let scoped = &scoped;
                async move { scoped.create_cycle(&t, body).await }
            })
            .await?;
        let pulled = sync::pull(&mut state, &app, api).await;
        apply_confirmed_cycle(&mut state, &app, &created)?;
        return pulled;
    }
    sync::pull(&mut state, &app, api).await
}

#[tauri::command]
pub async fn start_period(app: AppHandle, core: State<'_, Core>, start: Date) -> Result<()> {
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
    let scoped = state.partner_api(api);
    let created = state
        .authed(&app, &scoped, |t| {
            let body = &body;
            let scoped = &scoped;
            async move { scoped.create_cycle(&t, body).await }
        })
        .await?;
    let pulled = sync::pull(&mut state, &app, api).await;
    apply_confirmed_cycle(&mut state, &app, &created)?;
    pulled
}

/// Sets the last bleeding day of a period, or reopens it with `end` absent.
#[tauri::command]
pub async fn end_period(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    version: i32,
    start: Option<Date>,
    end: Option<Date>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if let Some(mut cycle) = cache.cycle_by_id(&id)? {
            cycle.start = start.unwrap_or(cycle.start);
            cycle.end = end;
            cycle.version += 1;
            cache.upsert_cycle(&cycle)?;
        }
        return Ok(());
    }
    let body = CyclePatch {
        start,
        end: Some(end),
        ..CyclePatch::default()
    };
    let scoped = state.partner_api(api);
    let updated = state
        .authed(&app, &scoped, |t| {
            let id = &id;
            let body = &body;
            let scoped = &scoped;
            async move { scoped.patch_cycle(&t, id, version, body).await }
        })
        .await?;
    let pulled = sync::pull(&mut state, &app, api).await;
    apply_confirmed_cycle(&mut state, &app, &updated)?;
    pulled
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
    let scoped = state.partner_api(api);
    state
        .authed(&app, &scoped, |t| {
            let id = &id;
            let scoped = &scoped;
            async move { scoped.delete_cycle(&t, id, version).await }
        })
        .await?;
    let pulled = sync::pull(&mut state, &app, api).await;
    if let Some(partner) = &state.partner {
        partner.cache.delete_cycle_local(&id)?;
    } else {
        state.cache(&app)?.delete_cycle_local(&id)?;
    }
    pulled
}

/// Saves a day's log. `version` is the cached log's, or 0 when there was none. `Conflict` means
/// another device changed it; the UI asks which copy to keep.
#[tauri::command]
pub async fn save_day_log(
    app: AppHandle,
    core: State<'_, Core>,
    date: Date,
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
        let flow = log.flow;
        cache.upsert_day_log(&DayLog {
            date,
            flow,
            data: log.data,
            version: version.max(1),
        })?;
        return apply_guest_flow_cycle_link(cache, date, flow);
    }
    let scoped = state.partner_api(api);
    let result = if empty && version == 0 {
        Ok(())
    } else if empty {
        state
            .authed(&app, &scoped, |t| {
                let scoped = &scoped;
                async move { scoped.delete_log(&t, date, version).await }
            })
            .await
    } else {
        state
            .authed(&app, &scoped, |t| {
                let log = &log;
                let scoped = &scoped;
                async move { scoped.put_log(&t, date, version, log).await }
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
    date: Date,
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
    let scoped = state.partner_api(api);
    match bbt {
        Some(body) => {
            state
                .authed(&app, &scoped, |t| {
                    let body = &body;
                    let scoped = &scoped;
                    async move { scoped.put_bbt(&t, date, version, body).await }
                })
                .await?;
        }
        None if version > 0 => {
            state
                .authed(&app, &scoped, |t| {
                    let scoped = &scoped;
                    async move { scoped.delete_bbt(&t, date, version).await }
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
    date: Date,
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
    let scoped = state.partner_api(api);
    match result {
        Some(res) => {
            let body = TestLogPut { kind, result: res };
            state
                .authed(&app, &scoped, |t| {
                    let body = &body;
                    let scoped = &scoped;
                    async move { scoped.put_test(&t, date, version, body).await }
                })
                .await?;
        }
        None if version > 0 => {
            state
                .authed(&app, &scoped, |t| {
                    let scoped = &scoped;
                    async move { scoped.delete_test(&t, date, kind, version).await }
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
    let scoped = state.partner_api(api);
    let updated = state
        .authed(&app, &scoped, |t| {
            let id = &id;
            let body = &body;
            let scoped = &scoped;
            async move { scoped.patch_cycle(&t, id, version, body).await }
        })
        .await?;
    let pulled = sync::pull(&mut state, &app, api).await;
    apply_confirmed_cycle(&mut state, &app, &updated)?;
    pulled
}

/// Switches the user's life stage (Period, TTC, Perimenopause) via `POST /v1/life-stages`.
#[tauri::command]
pub async fn switch_life_stage(
    app: AppHandle,
    core: State<'_, Core>,
    mode: LifeStage,
    started_on: Option<Date>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        cache.upsert_life_stage(&LifeStageEntry {
            id: guest_id("guest-stage"),
            mode,
            started_on: started_on.unwrap_or(super::settings::today(Some(&cache.guest_me()?))),
            ended_on: None,
            version: 1,
        })?;
        if let Ok(value) = serde_json::to_string(&mode) {
            cache.set(cache::LIFE_STAGE, &value)?;
        }
        return Ok(());
    }
    let body = LifeStageCreate { mode, started_on };
    let scoped = state.partner_api(api);
    state
        .authed(&app, &scoped, |t| {
            let body = &body;
            let scoped = &scoped;
            async move { scoped.create_life_stage(&t, body).await }
        })
        .await?;
    if state.partner.is_none()
        && let Ok(value) = serde_json::to_string(&mode)
    {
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
    lmp_date: Date,
    due_override: Option<Date>,
    started_on: Option<Date>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        let stage_id = guest_id("guest-stage");
        let start_date = started_on.unwrap_or(super::settings::today(Some(&cache.guest_me()?)));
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
            due_date: due_override.unwrap_or_else(|| lmp_date + 280.days()),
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
    let scoped = state.partner_api(api);
    state
        .authed(&app, &scoped, |t| {
            let body = &body;
            let scoped = &scoped;
            async move { scoped.create_pregnancy(&t, body).await }
        })
        .await?;
    if state.partner.is_none()
        && let Ok(value) = serde_json::to_string(&LifeStage::Pregnancy)
    {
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
            p.due_date = p.due_override.unwrap_or_else(|| p.lmp_date + 280.days());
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
                    .unwrap_or(super::settings::today(Some(&cache.guest_me()?))),
                ended_on: None,
                version: 1,
            })?;
            if let Ok(value) = serde_json::to_string(&next_mode) {
                cache.set(cache::LIFE_STAGE, &value)?;
            }
        }
        return Ok(());
    }
    let scoped = state.partner_api(api);
    state
        .authed(&app, &scoped, |t| {
            let id = &id;
            let patch = &patch;
            let scoped = &scoped;
            async move { scoped.patch_pregnancy(&t, id, version, patch).await }
        })
        .await?;
    if state.partner.is_none()
        && patch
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

fn upsert_if_newer(cache: &cache::Cache, cycle: &Cycle) -> Result<()> {
    if cache
        .cycle_by_id(&cycle.id)?
        .is_some_and(|existing| existing.version > cycle.version)
    {
        return Ok(());
    }
    cache.upsert_cycle(cycle)
}

fn apply_confirmed_cycle(
    state: &mut crate::session::State,
    app: &AppHandle,
    cycle: &Cycle,
) -> Result<()> {
    if let Some(partner) = &state.partner {
        upsert_if_newer(&partner.cache, cycle)
    } else {
        upsert_if_newer(state.cache(app)?, cycle)
    }
}

fn apply_guest_flow_cycle_link(
    cache: &cache::Cache,
    date: Date,
    flow: Option<Flow>,
) -> Result<()> {
    if !flow.is_some_and(Flow::is_bleeding) {
        return Ok(());
    }
    let existing = cache.cycles()?;
    match flow_cycle_action(&existing, date, flow) {
        FlowCycleAction::None => Ok(()),
        FlowCycleAction::Create { start, end } => cache.upsert_cycle(&Cycle {
            id: guest_id("guest-cycle"),
            start,
            end: Some(end),
            excluded: false,
            exclude_reason: None,
            keep_outlier: false,
            version: 1,
        }),
        FlowCycleAction::Update { id, start, end } => {
            if let Some(mut cycle) = cache.cycle_by_id(&id)? {
                cycle.start = start;
                cycle.end = end;
                cycle.version += 1;
                cache.upsert_cycle(&cycle)?;
            }
            Ok(())
        }
    }
}

fn guest_id(prefix: &str) -> String {
    format!("{prefix}-{}", Timestamp::now().as_millisecond())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_if_newer_keeps_higher_version() {
        let dir = std::env::temp_dir().join(format!("cyqle-upsert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let _ = std::fs::remove_file(&path);
        let cache = cache::Cache::open(&path, &[3; 32]).unwrap();

        let v2 = Cycle {
            id: "c1".into(),
            start: "2026-12-01".parse().unwrap(),
            end: Some("2026-12-05".parse().unwrap()),
            excluded: false,
            exclude_reason: None,
            keep_outlier: false,
            version: 2,
        };
        let v1_stale = Cycle {
            end: Some("2026-12-03".parse().unwrap()),
            version: 1,
            ..v2.clone()
        };
        let v3 = Cycle {
            end: Some("2026-12-06".parse().unwrap()),
            version: 3,
            ..v2.clone()
        };

        upsert_if_newer(&cache, &v2).unwrap();
        assert_eq!(cache.cycle_by_id("c1").unwrap(), Some(v2.clone()));

        // Stale snapshot row must not overwrite newer confirmed version.
        upsert_if_newer(&cache, &v1_stale).unwrap();
        assert_eq!(cache.cycle_by_id("c1").unwrap(), Some(v2));

        upsert_if_newer(&cache, &v3).unwrap();
        assert_eq!(cache.cycle_by_id("c1").unwrap(), Some(v3));

        drop(cache);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
