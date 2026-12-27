mod format;
#[cfg(test)]
mod tests;

use crate::cache::{self, Cache};
use crate::error::{Error, Result};
use crate::session::{Core, State as Session};
use crate::{native, sync};
use api_types::{Me, TrackingBackup};
use jiff::Timestamp;
use serde::Serialize;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct Preview {
    owner: String,
    created_at: Timestamp,
    periods: usize,
    daily_logs: usize,
    temperatures: usize,
    tests: usize,
    stages: usize,
    pregnancies: usize,
    typical_length: Option<i32>,
    sync_pending: bool,
}

fn owner(state: &mut Session, app: &AppHandle) -> Result<Me> {
    if state.partner.is_some() || native::lock_status(app)?.locked {
        return Err(Error::Api(
            "Unlock your own profile to manage backups.".into(),
        ));
    }
    let signed_in = state.signed_in(app)?;
    let cache = state.cache(app)?;
    if !signed_in && cache.get(cache::GUEST_MODE)?.is_some() {
        return cache.guest_me();
    }
    if signed_in
        && cache.get(cache::GUEST_MODE)?.is_none()
        && let Some(json) = cache.get(cache::ME)?
    {
        return serde_json::from_str(&json).map_err(Error::internal);
    }
    Err(Error::Api(
        "Sync your profile before managing backups.".into(),
    ))
}

fn collect(cache: &Cache, me: Me) -> Result<TrackingBackup> {
    Ok(TrackingBackup {
        created_at: Timestamp::now(),
        units: me.units,
        typical_cycle_length: me.typical_cycle_length,
        luteal_length: me.luteal_length,
        cycles: cache.cycles()?,
        logs: cache.day_logs()?,
        bbt: cache.bbt_logs()?,
        tests: cache.test_logs()?,
        life_stages: cache.life_stages()?,
        pregnancies: cache.pregnancies()?,
    })
}

#[tauri::command]
pub async fn export_backup(
    app: AppHandle,
    core: State<'_, Core>,
    password: Option<String>,
) -> Result<bool> {
    let mut state = core.lock().await;
    let me = owner(&mut state, &app)?;
    let today = super::settings::today(Some(&me));
    let data = collect(state.cache(&app)?, me)?;
    drop(state);
    data.validate(today)
        .map_err(|message| Error::Api(message.into()))?;
    let file =
        tauri::async_runtime::spawn_blocking(move || format::encode(&data, password.as_deref()))
            .await
            .map_err(Error::internal)??;
    native::backup_document(&app, Some(file))
        .await
        .map(|result| result.is_some())
}

#[tauri::command]
pub async fn pick_backup(app: AppHandle, core: State<'_, Core>) -> Result<Option<String>> {
    {
        let mut state = core.lock().await;
        owner(&mut state, &app)?;
    }
    native::backup_document(&app, None).await
}

/// A null confirmation only previews. Bind confirmation to the account that saw the preview.
#[tauri::command]
pub async fn import_backup(
    app: AppHandle,
    core: State<'_, Core>,
    file: String,
    password: Option<String>,
    confirm_owner: Option<String>,
) -> Result<Preview> {
    let data =
        tauri::async_runtime::spawn_blocking(move || format::decode(&file, password.as_deref()))
            .await
            .map_err(Error::internal)??;
    let mut state = core.lock().await;
    let me = owner(&mut state, &app)?;
    let today = super::settings::today(Some(&me));
    data.validate(today)
        .map_err(|message| Error::Api(message.into()))?;
    let mut preview = Preview {
        owner: me.id,
        created_at: data.created_at,
        periods: data.cycles.len(),
        daily_logs: data.logs.len(),
        temperatures: data.bbt.len(),
        tests: data.tests.len(),
        stages: data.life_stages.len(),
        pregnancies: data.pregnancies.len(),
        typical_length: data.typical_cycle_length,
        sync_pending: false,
    };
    let Some(confirmed) = confirm_owner else {
        return Ok(preview);
    };
    if confirmed != preview.owner {
        return Err(Error::SignedOut);
    }
    if !state.signed_in(&app)? {
        state.cache(&app)?.restore_guest(data)?;
    } else {
        let api = &core.api;
        state
            .authed(&app, api, |token| {
                let data = &data;
                async move { api.replace_tracking(&token, data).await }
            })
            .await?;
        let mode = serde_json::to_string(&data.mode(today)).map_err(Error::internal)?;
        state.cache(&app)?.set(cache::LIFE_STAGE, &mode)?;
        preview.sync_pending = sync::pull(&mut state, &app, api).await.is_err();
    }
    Ok(preview)
}
