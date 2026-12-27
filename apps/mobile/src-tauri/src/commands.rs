//! Typed IPC commands, the webview's only way out (spec §4.2, §8.3). Each is listed in
//! `build.rs` and granted in `capabilities/default.json`.

pub mod backup;
pub mod data_rights;
pub mod export;
pub mod google_photo;
pub mod privacy;
pub mod reminders;
pub mod settings;
pub mod sharing;
pub mod tracking;
pub mod updater;

use crate::cache;
use crate::error::{Error, Result};
use crate::native;
use crate::session::Core;
use api_types::{LifeStage, LifeStageEntry, Me};
use jiff::{Timestamp, Zoned};
use serde::Serialize;
use tauri::{AppHandle, State};

/// The server (web) OAuth client of GCP project `Cyqle`; Google ID tokens are issued for it.
const GOOGLE_SERVER_CLIENT_ID: &str =
    "334043125552-p14i59d41mkpk2uevstbg3fi9if8grb0.apps.googleusercontent.com";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    pub signed_in: bool,
    /// True when the user skipped sign-in and tracks locally on this device.
    pub guest: bool,
    /// Set once onboarding is done.
    pub life_stage: Option<LifeStage>,
    /// True when any life stage or tracking record is already in the cache.
    pub has_data: bool,
    /// True when app lock is enabled and the cache key is not yet unlocked.
    pub locked: bool,
}

/// What the first screen needs: locked, signed in or not, and onboarded or not.
#[tauri::command]
pub async fn launch_state(app: AppHandle, core: State<'_, Core>) -> Result<Launch> {
    if native::lock_status(&app)?.locked {
        return Ok(Launch {
            signed_in: false,
            guest: false,
            life_stage: None,
            has_data: false,
            locked: true,
        });
    }
    let mut state = core.lock().await;
    let signed_in = state.signed_in(&app)?;
    let cache = state.cache(&app)?;
    let guest = !signed_in && cache.get(cache::GUEST_MODE)?.is_some();
    let life_stage = cache
        .get(cache::LIFE_STAGE)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .or_else(|| {
            cache
                .life_stages()
                .ok()
                .and_then(|mut s| s.pop().map(|e| e.mode))
        });
    let has_data = cache.has_tracking_data()?;
    Ok(Launch {
        signed_in,
        guest,
        life_stage,
        has_data,
        locked: false,
    })
}

/// Marks this device as local-only guest mode so the app can enter Home without an account.
#[tauri::command]
pub async fn enter_guest_mode(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let mut state = core.lock().await;
    if state.signed_in(&app)? {
        return Err(Error::Api("Already Signed In".into()));
    }
    state.prepare_session(&app)?;
    state.cache(&app)?.set(cache::GUEST_MODE, "1")
}

#[tauri::command]
pub async fn request_code(core: State<'_, Core>, email: String) -> Result<()> {
    core.api.request_code(&email).await
}

#[tauri::command]
pub async fn verify_code(
    app: AppHandle,
    core: State<'_, Core>,
    email: String,
    code: String,
) -> Result<()> {
    let pair = core.api.verify_code(&email, &code).await?;
    core.lock().await.store(&app, pair)
}

#[tauri::command]
pub async fn sign_in_with_password(
    app: AppHandle,
    core: State<'_, Core>,
    email: String,
    password: String,
) -> Result<()> {
    let pair = core.api.sign_in_password(&email, &password).await?;
    core.lock().await.store(&app, pair)
}

#[tauri::command]
pub async fn sign_up_with_password(
    app: AppHandle,
    core: State<'_, Core>,
    email: String,
    password: String,
    name: String,
) -> Result<()> {
    let pair = core.api.sign_up_password(&email, &password, &name).await?;
    core.lock().await.store(&app, pair)
}

#[tauri::command]
pub async fn sign_in_with_google(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let id_token = native::google_id_token(&app, GOOGLE_SERVER_CLIENT_ID).await?;
    let picture = google_photo::picture_url(&id_token);
    let pair = core.api.google(&id_token).await?;
    let mut state = core.lock().await;
    state.store(&app, pair)?;
    let cache = state.cache(&app)?;
    match picture {
        Some(url) => cache.set(cache::GOOGLE_PICTURE, &url),
        None => cache.remove(cache::GOOGLE_PICTURE),
    }
}

/// The account settings. Also proves the session survives restarts and refreshes.
#[tauri::command]
pub async fn get_me(app: AppHandle, core: State<'_, Core>) -> Result<Me> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        return state.cache(&app)?.guest_me();
    }
    let scoped = state.partner_api(api);
    let (me, _) = state
        .authed(&app, &scoped, |t| {
            let scoped = &scoped;
            async move { scoped.me(&t).await }
        })
        .await?;
    Ok(me)
}

/// Onboarding's life-stage step. Persists non-pregnancy stages to `/v1/life-stages` (Epic 5.1)
/// and keeps the local marker so onboarding completes cleanly.
#[tauri::command]
pub async fn set_life_stage(app: AppHandle, core: State<'_, Core>, stage: LifeStage) -> Result<()> {
    let value = serde_json::to_string(&stage).map_err(Error::internal)?;
    let api = &core.api;
    let mut state = core.lock().await;
    if state.signed_in(&app)? {
        if stage != LifeStage::Pregnancy {
            let body = api_types::LifeStageCreate {
                mode: stage,
                started_on: None,
            };
            let _ = state
                .authed(&app, api, |t| {
                    let body = &body;
                    async move { api.create_life_stage(&t, body).await }
                })
                .await;
        }
    } else if stage != LifeStage::Pregnancy {
        let entry = LifeStageEntry {
            id: format!("guest-stage-{}", Timestamp::now().as_millisecond()),
            mode: stage,
            started_on: Zoned::now().date(),
            ended_on: None,
            version: 1,
        };
        state.cache(&app)?.upsert_life_stage(&entry)?;
    }
    state.cache(&app)?.set(cache::LIFE_STAGE, &value)
}

/// Ends the session on the server when reachable, then wipes the cache either way.
#[tauri::command]
pub async fn sign_out(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let mut state = core.lock().await;
    if let Ok(Some(session_token)) = state.cache(&app).and_then(|c| c.get(cache::REFRESH_TOKEN))
        && let Err(e) = core.api.logout(&session_token).await
    {
        // Offline or already revoked: the stored token is deleted below regardless.
        log::warn!("logout request failed: {e:?}");
    }
    state.wipe(&app)
}

/// Screenshot and app-switcher protection. Settings UI lands with the app lock (Epic 6.3).
#[tauri::command]
pub fn set_secure_screen(app: AppHandle, enabled: bool) -> Result<()> {
    native::set_secure_screen(&app, enabled)
}

/// The discreet launcher icon and name. Settings UI lands with discreet mode (Epic 6.4).
#[tauri::command]
pub fn set_app_icon(app: AppHandle, icon: native::AppIcon) -> Result<()> {
    native::set_app_icon(&app, icon)
}
