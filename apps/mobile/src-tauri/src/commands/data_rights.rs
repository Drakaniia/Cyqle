//! Data rights & session IPC commands (roadmap Epic 6.5, spec §3.12, §8.4).

use crate::error::{Error, Result};
use crate::native;
use crate::session::Core;
use api_types::{AccountDeleteResponse, ExportStorage, SessionInfo};
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn list_sessions(app: AppHandle, core: State<'_, Core>) -> Result<Vec<SessionInfo>> {
    let api = &core.api;
    core.lock()
        .await
        .authed(&app, api, |t| async move { api.list_sessions(&t).await })
        .await
}

#[tauri::command]
pub async fn revoke_session(app: AppHandle, core: State<'_, Core>, id: String) -> Result<()> {
    let api = &core.api;
    core.lock()
        .await
        .authed(&app, api, |t| {
            let id = &id;
            async move { api.revoke_session(&t, id).await }
        })
        .await
}

/// Requests a JSON data export, writes it to app cache, and opens the Android share sheet.
#[tauri::command]
pub async fn export_account_json(app: AppHandle, core: State<'_, Core>) -> Result<String> {
    let api = &core.api;
    let export = core
        .lock()
        .await
        .authed(&app, api, |t| async move { api.request_export(&t).await })
        .await?;

    let json_bytes = match export.storage {
        ExportStorage::Inline => {
            let bundle = export
                .bundle
                .ok_or_else(|| Error::internal("missing inline export bundle"))?;
            serde_json::to_vec_pretty(&bundle).map_err(Error::internal)?
        }
        ExportStorage::R2 => {
            let path = export
                .download_path
                .ok_or_else(|| Error::internal("missing export download path"))?;
            core.lock()
                .await
                .authed(&app, api, |t| {
                    let path = &path;
                    async move { api.download_export_bytes(&t, path).await }
                })
                .await?
        }
    };

    let today = chrono::Local::now().date_naive();
    let cache_dir = app.path().app_cache_dir().map_err(Error::internal)?;
    std::fs::create_dir_all(&cache_dir).map_err(Error::internal)?;
    let file_path = cache_dir.join(format!("cyqle-data-export-{today}.json"));
    std::fs::write(&file_path, json_bytes).map_err(Error::internal)?;

    let path_str = file_path.to_string_lossy().into_owned();
    native::share_file(
        &app,
        &path_str,
        "application/json",
        "Export your Cyqle data",
    )?;
    Ok(path_str)
}

/// Soft-locks the account on the server and wipes the local encrypted cache immediately.
#[tauri::command]
pub async fn delete_account(
    app: AppHandle,
    core: State<'_, Core>,
) -> Result<AccountDeleteResponse> {
    let api = &core.api;
    let mut state = core.lock().await;
    let resp = state
        .authed(&app, api, |t| async move { api.delete_account(&t).await })
        .await?;
    state.wipe(&app)?;
    let _ = native::set_lock(&app, false, None, false, 60).await;
    Ok(resp)
}
