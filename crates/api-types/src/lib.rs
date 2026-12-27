//! Request and response types shared by the API and the app (spec §7).

use serde::{Deserialize, Serialize};

mod backup;
mod data_rights;
mod fertility;
mod modes;
#[cfg(feature = "openapi")]
pub mod openapi;
mod profile;
mod reminders;
mod sharing;
mod tracking;

pub use backup::*;
pub use data_rights::*;
pub use fertility::*;
pub use modes::*;
pub use profile::*;
pub use reminders::*;
pub use sharing::*;
pub use tracking::*;

/// RFC 7807 error body, served as `application/problem+json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Problem {
    /// URI that names the problem type. `about:blank` means the HTTP status says it all.
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Problem {
    pub fn new(status: u16, title: impl Into<String>) -> Self {
        Self {
            kind: "about:blank".into(),
            title: title.into(),
            status,
            detail: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Android,
    Ios,
}

impl Platform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Ios => "ios",
        }
    }
}

/// `POST /v1/auth/otp/request`. Answered with 202 and no body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OtpRequest {
    pub email: String,
}

/// `POST /v1/auth/otp/verify`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct OtpVerify {
    pub email: String,
    pub code: String,
    pub platform: Platform,
}

/// `POST /v1/auth/google`: an ID token from Credential Manager for the server (web) client ID.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GoogleSignIn {
    pub id_token: String,
    pub platform: Platform,
}

/// `POST /v1/auth/refresh`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RefreshRequest {
    pub refresh_token: String,
}

/// Answer to a sign-in or refresh. The refresh token rotates on every use: send each one once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TokenPair {
    pub access_token: String,
    /// Seconds until the access token expires.
    pub expires_in: i64,
    pub refresh_token: String,
}

/// An item of `GET /v1/me/sessions`. Times are unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SessionInfo {
    pub id: String,
    pub platform: Platform,
    pub created_at: i64,
    pub last_seen: i64,
    /// The session that made this request.
    pub current: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Temperature {
    C,
    F,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Units {
    pub temperature: Temperature,
}

/// `GET /v1/me`. The `ETag` header carries the version for `PATCH`'s `If-Match`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Me {
    #[serde(default)]
    pub profile: Profile,
    pub id: String,
    pub locale: String,
    /// IANA zone name, e.g. `Asia/Manila`.
    pub timezone: String,
    pub units: Units,
    /// Typical cycle length in days from onboarding (18 to 60). Pads sparse history (spec §6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typical_cycle_length: Option<i32>,
    /// Manual luteal phase length in days (10 to 16). Overrides the learned value (spec §6.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luteal_length: Option<i32>,
}

/// `PATCH /v1/me`. Absent fields stay as they are. `luteal_length: null` clears the override.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MePatch {
    /// Replaces personal details together. Send an empty object to reset the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<Profile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<Units>,
    /// Send null to return to automatic cycle length.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "tracking::double_option"
    )]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<i32>))]
    pub typical_cycle_length: Option<Option<i32>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "tracking::double_option"
    )]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<i32>))]
    pub luteal_length: Option<Option<i32>>,
}

/// `life_stages.mode` (spec §3.6, §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum LifeStage {
    Period,
    Ttc,
    Pregnancy,
    Perimenopause,
}
