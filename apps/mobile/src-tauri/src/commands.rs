//! Typed IPC commands, the webview's only way out (spec §4.2, §8.3). Each is listed in
//! `build.rs` and granted in `capabilities/default.json`.

use crate::cache;
use crate::error::{Error, Result};
use crate::native;
use crate::session::Core;
use api_types::{LifeStage, Me};
use serde::Serialize;
use tauri::{AppHandle, State};

/// The server (web) OAuth client of GCP project `Cyqle`; Google ID tokens are issued for it.
const GOOGLE_SERVER_CLIENT_ID: &str =
    "334043125552-p14i59d41mkpk2uevstbg3fi9if8grb0.apps.googleusercontent.com";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    pub signed_in: bool,
    /// Set once onboarding is done.
    pub life_stage: Option<LifeStage>,
}

/// What the first screen needs: signed in or not, and onboarded or not.
#[tauri::command]
pub async fn launch_state(app: AppHandle, core: State<'_, Core>) -> Result<Launch> {
    let mut state = core.lock().await;
    let signed_in = state.signed_in(&app)?;
    let life_stage = state
        .cache(&app)?
        .get(cache::LIFE_STAGE)?
        .and_then(|s| serde_json::from_str(&s).ok());
    Ok(Launch {
        signed_in,
        life_stage,
    })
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
pub async fn sign_in_with_google(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let id_token = native::google_id_token(&app, GOOGLE_SERVER_CLIENT_ID).await?;
    let pair = core.api.google(&id_token).await?;
    core.lock().await.store(&app, pair)
}

/// The account settings. Also proves the session survives restarts and refreshes.
#[tauri::command]
pub async fn get_me(app: AppHandle, core: State<'_, Core>) -> Result<Me> {
    let mut state = core.lock().await;
    let token = state.access_token(&app, &core.api).await?;
    if let Some(me) = core.api.me(&token).await? {
        return Ok(me);
    }
    // Refused: maybe revoked, maybe the signing key rotated. Refresh once to find out.
    state.expire_access();
    let token = state.access_token(&app, &core.api).await?;
    core.api.me(&token).await?.ok_or(Error::SignedOut)
}

/// Onboarding's last step. Kept on device until the life-stages API lands (Epic 5.1).
#[tauri::command]
pub async fn set_life_stage(app: AppHandle, core: State<'_, Core>, stage: LifeStage) -> Result<()> {
    let value = serde_json::to_string(&stage).map_err(Error::internal)?;
    core.lock()
        .await
        .cache(&app)?
        .set(cache::LIFE_STAGE, &value)
}

/// Ends the session on the server when reachable, then wipes the cache either way.
#[tauri::command]
pub async fn sign_out(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let mut state = core.lock().await;
    if let Ok(token) = state.access_token(&app, &core.api).await
        && let Err(e) = core.api.logout(&token).await
    {
        // Offline or already revoked: the refresh token is deleted below regardless.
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
