//! Life-stage modes and pregnancy types (roadmap Epics 5.1, 5.2, spec §3.5, §3.6, §5, §7).

use crate::{LifeStage, tracking::double_option};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

impl LifeStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Period => "period",
            Self::Ttc => "ttc",
            Self::Pregnancy => "pregnancy",
            Self::Perimenopause => "perimenopause",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "period" => Self::Period,
            "ttc" => Self::Ttc,
            "pregnancy" => Self::Pregnancy,
            "perimenopause" => Self::Perimenopause,
            _ => return None,
        })
    }
}

/// One dated life-stage entry (`GET /v1/life-stages`, spec §3.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LifeStageEntry {
    pub id: String,
    pub mode: LifeStage,
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub started_on: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub ended_on: Option<Date>,
    pub version: i32,
}

/// `POST /v1/life-stages`. Switches to `mode` starting on `started_on` (defaults to today).
/// Use `POST /v1/pregnancy` to enter pregnancy mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LifeStageCreate {
    pub mode: LifeStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub started_on: Option<Date>,
}

/// Outcome of a pregnancy record (`pregnancies.outcome`, spec §3.5, §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum PregnancyOutcome {
    Ongoing,
    Birth,
    Loss,
    Ended,
}

impl PregnancyOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ongoing => "ongoing",
            Self::Birth => "birth",
            Self::Loss => "loss",
            Self::Ended => "ended",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "ongoing" => Self::Ongoing,
            "birth" => Self::Birth,
            "loss" => Self::Loss,
            "ended" => Self::Ended,
            _ => return None,
        })
    }
}

/// A pregnancy record (spec §3.5). `version` is the ETag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Pregnancy {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_stage_id: Option<String>,
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub lmp_date: Date,
    /// Effective due date: `due_override` when set, otherwise `lmp_date + 280 days`.
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub due_date: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub due_override: Option<Date>,
    pub outcome: PregnancyOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub ended_on: Option<Date>,
    pub version: i32,
}

/// `POST /v1/pregnancy`. Starts pregnancy mode and creates the ongoing pregnancy record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PregnancyCreate {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub lmp_date: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub due_override: Option<Date>,
    /// Date pregnancy mode began (defaults to the user's local today).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub started_on: Option<Date>,
}

/// `PATCH /v1/pregnancy/{id}`. Updates dates or ends the pregnancy (postpartum / ended transition).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PregnancyPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub lmp_date: Option<Date>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "double_option"
    )]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub due_override: Option<Option<Date>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<PregnancyOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub ended_on: Option<Date>,
    /// Mode to switch to when ending a pregnancy (defaults to `period`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_mode: Option<LifeStage>,
    /// Whether ending the pregnancy excludes the affected cycle (defaults to `true`, spec §3.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_affected_cycle: Option<bool>,
}
