//! Tracking commands (Epics 3.5, 3.6). Reads come from the cache and work offline; writes go to
//! the API (no offline write queue in v1, spec §9) and then pull the change back into the cache.

use crate::cache;
use crate::error::Result;
use crate::session::Core;
use crate::sync;
use api_types::{Cycle, CycleCreate, CyclePatch, DayLog, DayLogPut, Me, MePatch, SymptomCatalog};
use chrono::NaiveDate;
use cycle_engine::{Input, Period, Phase, Prediction};
use serde::Serialize;
use tauri::{AppHandle, State};

/// Everything the Home, Calendar and Daily log screens show, from the cache.
#[derive(Serialize)]
pub struct Tracking {
    /// The device's local date. Predictions are computed for it.
    today: NaiveDate,
    /// Oldest first.
    cycles: Vec<Cycle>,
    /// Oldest first.
    logs: Vec<DayLog>,
    prediction: Prediction,
    phase: Option<Phase>,
    catalog: Option<SymptomCatalog>,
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
    let me: Option<Me> = cache
        .get(cache::ME)?
        .and_then(|json| serde_json::from_str(&json).ok());
    // shortcut: the device's date, while the server uses `users.timezone`. They differ only for
    // a user away from their home timezone; use `me.timezone` once a tz database ships.
    let today = chrono::Local::now().date_naive();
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
        bbt: Vec::new(),
        lh_positive: Vec::new(),
        // Life stages join the input with their API in Epic 5.1, on both sides at once.
        stages: Vec::new(),
        luteal_override: None,
        typical_length: me
            .as_ref()
            .and_then(|m| m.typical_cycle_length)
            .map(i64::from),
    };
    Ok(Tracking {
        today,
        prediction: cycle_engine::predict(&input, today),
        phase: cycle_engine::phase_on(&input, today, today),
        logs: cache.day_logs()?,
        synced: cache.sync_rev()? > 0 || me.is_some(),
        cycles,
        catalog,
    })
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
