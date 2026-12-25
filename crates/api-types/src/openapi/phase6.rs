//! OpenAPI paths for Phase 6 routes (partner sharing and data rights, spec §3.11, §3.12, §7).

#![allow(
    dead_code,
    reason = "the functions only carry #[utoipa::path] attributes"
)]

use utoipa::OpenApi;

use crate::{
    AccountDeleteResponse, AccountExportBundle, CheckIn, ExportResponse, ExportStorage,
    PartnerEdit, PartnerFertileWindow, PartnerIdentity, PartnerNextPeriod, PartnerPeriod,
    PartnerPregnancy, PartnerSummary, PendingInvite, PeriodTarget, Problem, ShareAction,
    ShareGrant, ShareGrantPatch, ShareInviteCreate, ShareInviteResponse, ShareRedeemRequest,
    ShareScope, SharesList,
};

#[derive(OpenApi)]
#[openapi(
    paths(
        share_activity,
        create_share_invite,
        redeem_share_invite,
        list_shares,
        patch_share_grant,
        revoke_share_grant,
        partner_summary,
        export_account,
        download_export,
        delete_account,
    ),
    components(schemas(
        CheckIn,
        PartnerEdit,
        PartnerIdentity,
        PeriodTarget,
        ShareAction,
        ShareScope,
        ShareInviteCreate,
        ShareInviteResponse,
        PendingInvite,
        ShareRedeemRequest,
        ShareGrant,
        SharesList,
        ShareGrantPatch,
        PartnerPeriod,
        PartnerNextPeriod,
        PartnerFertileWindow,
        PartnerPregnancy,
        PartnerSummary,
        AccountExportBundle,
        ExportStorage,
        ExportResponse,
        AccountDeleteResponse,
    ))
)]
pub struct Phase6Doc;

#[utoipa::path(
    post, path = "/v1/shares/activity", tag = "sharing", security(("bearerAuth" = [])),
    request_body = ShareAction,
    responses(
        (status = 204, description = "Saved period, undid partner change or updated check-in"),
        (status = 404, description = "No matching permission", body = Problem),
        (status = 409, description = "Stale edit, overlap or unavailable check-in", body = Problem),
        (status = 422, description = "Invalid dates", body = Problem)
    )
)]
fn share_activity() {}

#[utoipa::path(
    post, path = "/v1/shares/invites", tag = "sharing", security(("bearerAuth" = [])),
    request_body = ShareInviteCreate,
    responses(
        (status = 201, description = "Single-use invite created (48h TTL)", body = ShareInviteResponse),
        (status = 400, description = "Invalid scopes", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn create_share_invite() {}

#[utoipa::path(
    post, path = "/v1/shares/redeem", tag = "sharing", security(("bearerAuth" = [])),
    request_body = ShareRedeemRequest,
    responses(
        (status = 200, description = "Invite redeemed", body = ShareGrant),
        (status = 400, description = "Invalid token or self-redeem", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Invite invalid or expired", body = Problem, content_type = "application/problem+json")
    )
)]
fn redeem_share_invite() {}

#[utoipa::path(
    get, path = "/v1/shares", tag = "sharing", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Active owned/received grants and pending invites", body = SharesList),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn list_shares() {}

#[utoipa::path(
    patch, path = "/v1/shares/{id}", tag = "sharing", security(("bearerAuth" = [])),
    params(("id" = String, Path, description = "Share grant UUID")),
    request_body = ShareGrantPatch,
    responses(
        (status = 200, description = "Scopes updated", body = ShareGrant),
        (status = 400, description = "Invalid scopes", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Share not found", body = Problem, content_type = "application/problem+json")
    )
)]
fn patch_share_grant() {}

#[utoipa::path(
    delete, path = "/v1/shares/{id}", tag = "sharing", security(("bearerAuth" = [])),
    params(("id" = String, Path, description = "Share grant UUID")),
    responses(
        (status = 204, description = "Share revoked"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Share not found", body = Problem, content_type = "application/problem+json")
    )
)]
fn revoke_share_grant() {}

#[utoipa::path(
    get, path = "/v1/partner/{owner_id}/summary", tag = "sharing", security(("bearerAuth" = [])),
    params(("owner_id" = String, Path, description = "Owner user UUID")),
    responses(
        (status = 200, description = "Scope-filtered read-only partner summary", body = PartnerSummary),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No active share", body = Problem, content_type = "application/problem+json")
    )
)]
fn partner_summary() {}

#[utoipa::path(
    post, path = "/v1/me/export", tag = "account", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Encrypted R2 export handle or inline JSON fallback", body = ExportResponse),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn export_account() {}

#[utoipa::path(
    get, path = "/v1/me/export/{id}", tag = "account", security(("bearerAuth" = [])),
    params(("id" = String, Path, description = "Export bundle UUID")),
    responses(
        (status = 200, description = "Decrypted JSON export bundle", body = AccountExportBundle),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Export not found or expired", body = Problem, content_type = "application/problem+json")
    )
)]
fn download_export() {}

#[utoipa::path(
    delete, path = "/v1/me", tag = "account", security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Account soft-locked; scheduled for hard deletion in 30 days", body = AccountDeleteResponse),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
fn delete_account() {}
