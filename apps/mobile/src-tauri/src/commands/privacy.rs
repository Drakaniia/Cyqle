//! App lock, discreet mode, and local crash diagnostics IPC commands (roadmap Epics 6.3, 6.4, G4).

use crate::crash;
use crate::error::{Error, Result};
use crate::native::{self, DiscreetStatus, LockStatus};
use crate::session::Core;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub fn get_lock_status(app: AppHandle) -> Result<LockStatus> {
    native::lock_status(&app)
}

#[tauri::command]
pub async fn configure_app_lock(
    app: AppHandle,
    enabled: bool,
    pin: Option<String>,
    biometric_enabled: bool,
    timeout_secs: i32,
) -> Result<()> {
    native::set_lock(
        &app,
        enabled,
        pin.as_deref(),
        biometric_enabled,
        timeout_secs,
    )
    .await?;
    // Turn on FLAG_SECURE automatically when the lock is enabled (spec §8.3, Epic 6.3).
    if enabled {
        let _ = native::set_secure_screen(&app, true);
    }
    Ok(())
}

#[tauri::command]
pub fn unlock_with_pin(app: AppHandle, pin: String) -> Result<()> {
    native::unlock_with_pin(&app, &pin)
}

#[tauri::command]
pub async fn unlock_with_biometric(app: AppHandle) -> Result<()> {
    native::unlock_with_biometric(&app).await
}

#[tauri::command]
pub async fn lock_app(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    core.lock().await.lock_cache();
    native::lock_now(&app)
}

#[tauri::command]
pub fn get_discreet_status(app: AppHandle) -> Result<DiscreetStatus> {
    native::discreet_status(&app)
}

/// Shares the sanitized local crash log via the Android share sheet. Returns `false` if no
/// crashes have been recorded.
#[tauri::command]
pub fn export_crash_log(app: AppHandle) -> Result<bool> {
    let cache_dir = app.path().app_cache_dir().map_err(Error::internal)?;
    if crash::read_log(&cache_dir)
        .map_err(Error::internal)?
        .is_none()
    {
        return Ok(false);
    }
    let path = crash::log_path(&cache_dir);
    native::share_file(
        &app,
        &path.to_string_lossy(),
        "text/plain",
        "Share crash log",
    )?;
    Ok(true)
}

#[tauri::command]
pub fn clear_crash_log(app: AppHandle) -> Result<()> {
    let cache_dir = app.path().app_cache_dir().map_err(Error::internal)?;
    crash::clear_log(&cache_dir).map_err(Error::internal)
}
