//! Partner sharing IPC commands (roadmap Epic 6.1, spec §3.11).

use crate::error::Result;
use crate::session::Core;
use api_types::{
    PartnerSummary, ShareGrant, ShareGrantPatch, ShareInviteCreate, ShareInviteResponse,
    ShareRedeemRequest, ShareScope, SharesList,
};
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn list_shares(app: AppHandle, core: State<'_, Core>) -> Result<SharesList> {
    let api = &core.api;
    core.lock()
        .await
        .authed(&app, api, |t| async move { api.list_shares(&t).await })
        .await
}

#[tauri::command]
pub async fn create_share_invite(
    app: AppHandle,
    core: State<'_, Core>,
    scopes: Vec<ShareScope>,
) -> Result<ShareInviteResponse> {
    let api = &core.api;
    let body = ShareInviteCreate { scopes };
    core.lock()
        .await
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.create_share_invite(&t, body).await }
        })
        .await
}

#[tauri::command]
pub async fn redeem_share_invite(
    app: AppHandle,
    core: State<'_, Core>,
    token: String,
) -> Result<ShareGrant> {
    let api = &core.api;
    let body = ShareRedeemRequest { token };
    core.lock()
        .await
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.redeem_share_invite(&t, body).await }
        })
        .await
}

#[tauri::command]
pub async fn update_share_scopes(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    scopes: Vec<ShareScope>,
) -> Result<ShareGrant> {
    let api = &core.api;
    let body = ShareGrantPatch { scopes };
    core.lock()
        .await
        .authed(&app, api, |t| {
            let id = &id;
            let body = &body;
            async move { api.patch_share_grant(&t, id, body).await }
        })
        .await
}

#[tauri::command]
pub async fn revoke_share(app: AppHandle, core: State<'_, Core>, id: String) -> Result<()> {
    let api = &core.api;
    core.lock()
        .await
        .authed(&app, api, |t| {
            let id = &id;
            async move { api.revoke_share_grant(&t, id).await }
        })
        .await
}

#[tauri::command]
pub async fn set_partner_control(
    app: AppHandle,
    core: State<'_, Core>,
    owner_id: Option<String>,
) -> Result<()> {
    let mut state = core.lock().await;
    match owner_id {
        Some(owner_id) => {
            state.open_partner(&app, &owner_id)?;
            if let Err(err) = crate::sync::pull(&mut state, &app, &core.api).await {
                let has_cached = state.partner.as_ref().is_some_and(|p| {
                    p.cache.sync_rev().unwrap_or(0) > 0
                        || p.cache.get(crate::cache::ME).ok().flatten().is_some()
                });
                if matches!(err, crate::error::Error::Offline) && has_cached {
                    log::info!("set_partner_control offline; using cached partner data");
                    return Ok(());
                }
                log::warn!("set_partner_control sync failed: {err:?}");
                state.partner = None;
                return Err(err);
            }
        }
        None => {
            state.partner = None;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn get_partner_summary(
    app: AppHandle,
    core: State<'_, Core>,
    owner_id: String,
) -> Result<PartnerSummary> {
    let api = &core.api;
    core.lock()
        .await
        .authed(&app, api, |t| {
            let owner_id = &owner_id;
            async move { api.partner_summary(&t, owner_id).await }
        })
        .await
}

#[tauri::command]
pub async fn share_action(
    app: AppHandle,
    core: State<'_, Core>,
    body: api_types::ShareAction,
) -> Result<()> {
    let api = &core.api;
    core.lock()
        .await
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.share_action(&t, body).await }
        })
        .await
}

#[tauri::command]
pub fn take_partner_invite(app: AppHandle) -> Result<Option<String>> {
    crate::native::take_partner_invite(&app)
}

#[tauri::command]
pub async fn partner_reminder(app: AppHandle, enabled: Option<bool>) -> Result<i64> {
    if enabled == Some(true) && !crate::native::request_notification_permission(&app).await? {
        return Err(crate::error::Error::Api("Notifications Disabled".into()));
    }
    crate::native::partner_reminder(&app, enabled)
}
