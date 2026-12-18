//! Partner sharing types (roadmap Epic 6.1, spec §3.11, §7, gate G5).
//!
//! Symptoms, mood, notes, flow, BBT, and test results are never included in partner responses.

use crate::{Confidence, LifeStage};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Data categories an owner may grant to a partner (spec §3.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ShareScope {
    PeriodDates,
    Predictions,
    FertileWindow,
}

impl ShareScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PeriodDates => "period_dates",
            Self::Predictions => "predictions",
            Self::FertileWindow => "fertile_window",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "period_dates" => Self::PeriodDates,
            "predictions" => Self::Predictions,
            "fertile_window" => Self::FertileWindow,
            _ => return None,
        })
    }
}

/// `POST /v1/shares/invites`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareInviteCreate {
    pub scopes: Vec<ShareScope>,
}

/// Returned once when an invite is created. Only the token hash is stored server-side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareInviteResponse {
    pub id: String,
    pub token: String,
    pub invite_url: String,
    pub scopes: Vec<ShareScope>,
    /// Unix seconds when the invite expires (48 hours after creation).
    pub expires_at: i64,
}

/// An active unredeemed invite listed in `GET /v1/shares`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PendingInvite {
    pub id: String,
    pub scopes: Vec<ShareScope>,
    pub expires_at: i64,
    pub created_at: i64,
}

/// `POST /v1/shares/redeem`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareRedeemRequest {
    pub token: String,
}

/// An active sharing grant between an owner and a partner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareGrant {
    pub id: String,
    pub owner_id: String,
    pub partner_id: String,
    pub scopes: Vec<ShareScope>,
    pub created_at: i64,
}

/// `GET /v1/shares`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SharesList {
    /// Active grants where the current user is the owner.
    pub owned: Vec<ShareGrant>,
    /// Active grants where the current user is the partner.
    pub received: Vec<ShareGrant>,
    /// Unredeemed, unexpired invites created by the current user.
    pub pending_invites: Vec<PendingInvite>,
}

/// `PATCH /v1/shares/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ShareGrantPatch {
    pub scopes: Vec<ShareScope>,
}

/// A logged period date span visible when `period_dates` is granted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerPeriod {
    pub start: NaiveDate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<NaiveDate>,
}

/// Next period summary visible when `predictions` is granted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerNextPeriod {
    pub start: NaiveDate,
    pub range: (NaiveDate, NaiveDate),
    pub confidence: Confidence,
    pub irregular: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_by: Option<i64>,
}

/// Fertile window summary visible only when `fertile_window` is granted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerFertileWindow {
    pub start: NaiveDate,
    pub end: NaiveDate,
    /// False in irregular mode: show "possible fertile days" with no single ovulation date.
    pub precise: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ovulation: Option<NaiveDate>,
}

/// Pregnancy progress visible when `predictions` is granted during pregnancy mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerPregnancy {
    pub due_date: NaiveDate,
    pub gestational_age_days: i64,
}

/// `GET /v1/partner/{owner_id}/summary`. Fields outside granted scopes are omitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerSummary {
    pub owner_id: String,
    pub scopes: Vec<ShareScope>,
    pub as_of: NaiveDate,
    pub mode: LifeStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periods: Option<Vec<PartnerPeriod>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_period: Option<PartnerNextPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fertile_window: Option<PartnerFertileWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pregnancy: Option<PartnerPregnancy>,
}
