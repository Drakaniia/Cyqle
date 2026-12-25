//! Core tracking types (roadmap Phase 3, spec §3.1, §3.2, §7): periods, day logs, the symptom
//! catalog and predictions. Dates are local calendar dates, `YYYY-MM-DD`.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

pub use cycle_engine::{Confidence, Forecast, OvulationSource, Prediction, Projection};

/// Why a cycle is excluded from predictions and statistics (spec §3.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ExcludeReason {
    Pregnancy,
    Postpartum,
    Illness,
    Medication,
    Stress,
    Other,
}

impl ExcludeReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pregnancy => "pregnancy",
            Self::Postpartum => "postpartum",
            Self::Illness => "illness",
            Self::Medication => "medication",
            Self::Stress => "stress",
            Self::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "pregnancy" => Self::Pregnancy,
            "postpartum" => Self::Postpartum,
            "illness" => Self::Illness,
            "medication" => Self::Medication,
            "stress" => Self::Stress,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

/// A logged period. Its cycle runs until the next period's start. `version` is the ETag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Cycle {
    pub id: String,
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub start: Date,
    /// Last bleeding day, inclusive. Absent while the period is ongoing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub end: Option<Date>,
    pub excluded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_reason: Option<ExcludeReason>,
    /// The user confirmed an engine-flagged outlier is real, so it counts again.
    pub keep_outlier: bool,
    pub version: i32,
}

/// `POST /v1/cycles`. Backfill is allowed; a start in the future is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CycleCreate {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub start: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub end: Option<Date>,
}

/// `PATCH /v1/cycles/{id}`. Absent fields stay as they are. `end: null` reopens the period.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CyclePatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub start: Option<Date>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "double_option"
    )]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub end: Option<Option<Date>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excluded: Option<bool>,
    /// Only kept while `excluded` is true; cleared when the cycle is included again.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "double_option"
    )]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<ExcludeReason>))]
    pub exclude_reason: Option<Option<ExcludeReason>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_outlier: Option<bool>,
}

/// One page of a list. Pass `next` back as `cursor` for the following page; absent at the end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// Flow intensity on a day (spec §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    Spotting,
    Light,
    Medium,
    Heavy,
}

impl Flow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Spotting => "spotting",
            Self::Light => "light",
            Self::Medium => "medium",
            Self::Heavy => "heavy",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "spotting" => Self::Spotting,
            "light" => Self::Light,
            "medium" => Self::Medium,
            "heavy" => Self::Heavy,
            _ => return None,
        })
    }
}

/// Cervical mucus (spec §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Mucus {
    Dry,
    Sticky,
    Creamy,
    Watery,
    EggWhite,
}

/// Sexual activity on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    None,
    Protected,
    Unprotected,
}

/// The encrypted part of a day log. The server stores it sealed and never inspects it beyond
/// validation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DayData {
    /// Catalog keys (`GET /v1/catalog/symptoms`), symptoms and moods together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symptoms: Vec<String>,
    /// The user's own tags, free text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mucus: Option<Mucus>,
}

impl DayData {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// `PUT /v1/logs/{date}`: the whole log for that day.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DayLogPut {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<Flow>,
    #[serde(flatten)]
    pub data: DayData,
}

/// A day log. `version` is the ETag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DayLog {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub date: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<Flow>,
    #[serde(flatten)]
    pub data: DayData,
    pub version: i32,
}

/// The 409 body when a day log changed since the client read it (spec §5): the server's copy,
/// for the app to show in a "keep mine or theirs" prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DayLogConflict {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    /// Absent when the server's copy was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<DayLog>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SymptomCategory {
    Pain,
    Discharge,
    Mood,
    Energy,
    Sleep,
    Digestion,
    Skin,
    SexContraception,
    Other,
}

impl SymptomCategory {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "pain" => Self::Pain,
            "discharge" => Self::Discharge,
            "mood" => Self::Mood,
            "energy" => Self::Energy,
            "sleep" => Self::Sleep,
            "digestion" => Self::Digestion,
            "skin" => Self::Skin,
            "sex_contraception" => Self::SexContraception,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

/// A catalog entry. The app's display string is the i18n key `symptom.<key>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Symptom {
    pub key: String,
    pub category: SymptomCategory,
    pub sort: i32,
    /// Retired entries are still sent so old logs render; hide them from pickers.
    pub retired: bool,
}

/// `GET /v1/catalog/symptoms`. With `?version=` equal to the current one, the server answers 304.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SymptomCatalog {
    pub version: i32,
    pub items: Vec<Symptom>,
}

/// Serde for `Option<Option<T>>`: absent is `None`, `null` is `Some(None)`.
pub(crate) mod double_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(
        value: &Option<Option<T>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(inner) => inner.serialize(s),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Option::<T>::deserialize(d).map(Some)
    }
}

/// `GET /v1/snapshot?since=`: what changed after `since`, oldest first (spec §9). `since=0` is a
/// full read and carries no tombstones. Pages are capped, so call again with `since = rev` while
/// `more` is true.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Snapshot {
    pub cycles: Vec<Cycle>,
    /// Ids of deleted cycles.
    pub deleted_cycles: Vec<String>,
    pub logs: Vec<DayLog>,
    /// Dates whose log was deleted.
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<String>, format = Date))]
    pub deleted_logs: Vec<Date>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bbt: Vec<crate::BbtLog>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<String>, format = Date))]
    pub deleted_bbt: Vec<Date>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<crate::TestLog>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_tests: Vec<crate::DeletedTest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub life_stages: Vec<crate::LifeStageEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_life_stages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pregnancies: Vec<crate::Pregnancy>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_pregnancies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminders: Vec<crate::Reminder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_reminders: Vec<String>,
    /// The cursor to send as `since` next time.
    pub rev: i64,
    pub more: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_patch_tells_absent_from_null() {
        let p: CyclePatch = serde_json::from_str(r#"{"end":null}"#).unwrap();
        assert_eq!(p.end, Some(None));
        let p: CyclePatch = serde_json::from_str("{}").unwrap();
        assert_eq!(p.end, None);
        let p: CyclePatch = serde_json::from_str(r#"{"end":"2026-01-05"}"#).unwrap();
        assert_eq!(p.end, Some(Date::new(2026, 1, 5).ok()));
        assert_eq!(
            serde_json::to_string(&CyclePatch {
                end: Some(None),
                ..Default::default()
            })
            .unwrap(),
            r#"{"end":null}"#
        );
    }

    #[test]
    fn day_log_put_is_flat_and_defaults_empty() {
        let p: DayLogPut =
            serde_json::from_str(r#"{"flow":"light","symptoms":["cramps"],"mucus":"egg_white"}"#)
                .unwrap();
        assert_eq!(p.flow, Some(Flow::Light));
        assert_eq!(p.data.symptoms, ["cramps"]);
        assert_eq!(p.data.mucus, Some(Mucus::EggWhite));
        assert!(DayData::default().is_empty());
    }
}
