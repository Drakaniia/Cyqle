//! Partner sharing types (roadmap Epic 6.1, spec §3.11, §7, gate G5).
//!
//! Symptoms, mood, notes, flow, BBT, and test results are never included in partner responses.

use crate::{Avatar, Confidence};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// Data categories an owner may grant to a partner (spec §3.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ShareScope {
    PeriodDates,
    Predictions,
    FertileWindow,
    EditPeriods,
    Pregnancy,
    FullControl,
}

impl ShareScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EditPeriods => "edit_periods",
            Self::Pregnancy => "pregnancy",
            Self::PeriodDates => "period_dates",
            Self::Predictions => "predictions",
            Self::FertileWindow => "fertile_window",
            Self::FullControl => "full_control",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "edit_periods" => Self::EditPeriods,
            "pregnancy" => Self::Pregnancy,
            "period_dates" => Self::PeriodDates,
            "predictions" => Self::Predictions,
            "fertile_window" => Self::FertileWindow,
            "full_control" => Self::FullControl,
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

/// Public-to-partner identity projected from a user's profile. Never includes `birth_date`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerIdentity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar: Avatar,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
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
    /// Display name and avatar of the other participant in this grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<PartnerIdentity>,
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
    #[serde(default)]
    pub edits: Vec<PartnerEdit>,
    #[serde(default)]
    pub check_ins: Vec<CheckIn>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<PeriodTarget>,
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub start: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub end: Option<Date>,
}

/// Next period summary visible when `predictions` is granted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerNextPeriod {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub start: Date,
    #[cfg_attr(feature = "openapi", schema(value_type = (String, String)))]
    pub range: (Date, Date),
    pub confidence: Confidence,
    pub irregular: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late_by: Option<i64>,
}

/// Fertile window summary visible only when `fertile_window` is granted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerFertileWindow {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub start: Date,
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub end: Date,
    /// False in irregular mode: show "possible fertile days" with no single ovulation date.
    pub precise: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub ovulation: Option<Date>,
}

/// Pregnancy progress visible with explicit pregnancy permission during pregnancy mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerPregnancy {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub due_date: Date,
    pub gestational_age_days: i64,
}

/// `GET /v1/partner/{owner_id}/summary`. Fields outside granted scopes are omitted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerSummary {
    pub owner_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<PartnerIdentity>,
    pub scopes: Vec<ShareScope>,
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub as_of: Date,
    #[serde(default)]
    pub edits: Vec<PartnerEdit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_in: Option<CheckIn>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PeriodTarget {
    pub id: String,
    pub version: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PartnerEdit {
    pub id: String,
    pub grant_id: Option<String>,
    pub previous: Option<PartnerPeriod>,
    pub period: PartnerPeriod,
    pub created_at: i64,
    pub undone: bool,
    pub can_undo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CheckIn {
    pub grant_id: String,
    pub sent_at: i64,
    pub acknowledged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ShareAction {
    SavePeriod {
        owner_id: String,
        grant_id: String,
        target: Option<PeriodTarget>,
        #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
        start: Date,
        #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
        end: Option<Date>,
    },
    Undo {
        edit_id: String,
    },
    CheckIn {
        grant_id: String,
    },
    Acknowledge {
        grant_id: String,
    },
}
