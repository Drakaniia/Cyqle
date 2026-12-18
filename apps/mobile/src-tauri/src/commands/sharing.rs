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
