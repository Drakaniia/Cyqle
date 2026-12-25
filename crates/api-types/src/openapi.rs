//! OpenAPI 3.1 specification generated from `api-types` (spec §7).

use utoipa::openapi::security::{Http, HttpAuthScheme, SecurityScheme};
use utoipa::{Modify, OpenApi};

mod phase6;
mod tracking;

use crate::{
    Avatar, GoogleSignIn, LifeStage, Me, MePatch, OtpRequest, OtpVerify, Platform, Problem,
    Profile, RefreshRequest, SessionInfo, Temperature, TokenPair, Units,
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Cyqle API",
        version = "0.1.0",
        description = "Period tracker API (spec §7)."
    ),
    paths(
        health,
        otp_request,
        otp_verify,
        google_sign_in,
        refresh,
        logout,
        get_me,
        patch_me,
        list_sessions,
        revoke_session,
    ),
    components(schemas(
        Problem,
        Platform,
        OtpRequest,
        OtpVerify,
        GoogleSignIn,
        RefreshRequest,
        TokenPair,
        SessionInfo,
        Temperature,
        Units,
        Me,
        MePatch,
        Profile,
        Avatar,
        LifeStage,
    )),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearerAuth",
            SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
        );
    }
}

/// Returns the pretty-printed OpenAPI JSON document.
pub fn spec_json() -> String {
    ApiDoc::openapi()
        .merge_from(tracking::TrackingDoc::openapi())
        .merge_from(phase6::Phase6Doc::openapi())
        .to_pretty_json()
        .expect("OpenAPI spec serializes to JSON")
}

#[utoipa::path(
    get,
    path = "/v1/health",
    responses(
        (status = 200, description = "Service and database healthy", body = String),
        (status = 503, description = "Database unavailable", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn health() {}

#[utoipa::path(
    post,
    path = "/v1/auth/otp/request",
    request_body = OtpRequest,
    responses(
        (status = 202, description = "OTP accepted for delivery"),
        (status = 400, description = "Invalid request", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Email delivery not configured", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn otp_request() {}

#[utoipa::path(
    post,
    path = "/v1/auth/otp/verify",
    request_body = OtpVerify,
    responses(
        (status = 200, description = "Authenticated", body = TokenPair),
        (status = 400, description = "Invalid request", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Invalid or expired code", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn otp_verify() {}

#[utoipa::path(
    post,
    path = "/v1/auth/google",
    request_body = GoogleSignIn,
    responses(
        (status = 200, description = "Authenticated", body = TokenPair),
        (status = 400, description = "Invalid request", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Invalid Google ID token", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn google_sign_in() {}

#[utoipa::path(
    post,
    path = "/v1/auth/refresh",
    request_body = RefreshRequest,
    responses(
        (status = 200, description = "Tokens rotated", body = TokenPair),
        (status = 400, description = "Invalid request", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Invalid or reused refresh token", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn refresh() {}

#[utoipa::path(
    post,
    path = "/v1/auth/logout",
    security(("bearerAuth" = [])),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn logout() {}

#[utoipa::path(
    get,
    path = "/v1/me",
    security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Current user settings", body = Me, headers(
            ("ETag" = String, description = "Entity version for If-Match")
        )),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn get_me() {}

#[utoipa::path(
    patch,
    path = "/v1/me",
    security(("bearerAuth" = [])),
    params(
        ("If-Match" = String, Header, description = "Current ETag version")
    ),
    request_body = MePatch,
    responses(
        (status = 200, description = "Updated user settings", body = Me, headers(
            ("ETag" = String, description = "Updated entity version")
        )),
        (status = 400, description = "Invalid request", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 412, description = "Precondition failed", body = Problem, content_type = "application/problem+json"),
        (status = 428, description = "If-Match required", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn patch_me() {}

#[utoipa::path(
    get,
    path = "/v1/me/sessions",
    security(("bearerAuth" = [])),
    responses(
        (status = 200, description = "Active sessions", body = Vec<SessionInfo>),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn list_sessions() {}

#[utoipa::path(
    delete,
    path = "/v1/me/sessions/{id}",
    security(("bearerAuth" = [])),
    params(
        ("id" = String, Path, description = "Session UUID")
    ),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Unauthorized", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Session not found", body = Problem, content_type = "application/problem+json")
    )
)]
#[allow(dead_code)]
fn revoke_session() {}
