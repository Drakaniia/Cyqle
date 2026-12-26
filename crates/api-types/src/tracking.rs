//! Core tracking types (roadmap Phase 3, spec §3.1, §3.2, §7): periods, day logs, the symptom
//! catalog and predictions. Dates are local calendar dates, `YYYY-MM-DD`.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

pub use cycle_engine::{Confidence, Forecast, OvulationSource, Prediction, Projection};

const MAX_AUTO_PERIOD_DAYS: i64 = 15;
const MAX_FLOW_LINK_GAP_DAYS: i64 = 2;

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
    pub fn is_bleeding(self) -> bool {
        matches!(self, Self::Light | Self::Medium | Self::Heavy)
    }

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

impl Mucus {
    pub fn is_fertile(self) -> bool {
        matches!(self, Self::Watery | Self::EggWhite)
    }
}

/// Period update derived from saving a day log's bleeding flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowCycleAction {
    None,
    Create {
        start: Date,
        end: Date,
    },
    Update {
        id: String,
        start: Date,
        end: Option<Date>,
    },
}

/// Plans how a logged `flow` on `date` should link into existing `cycles`.
/// Spotting and empty flow are ignored; light/medium/heavy flow starts or extends a period.
pub fn flow_cycle_action(cycles: &[Cycle], date: Date, flow: Option<Flow>) -> FlowCycleAction {
    if !flow.is_some_and(Flow::is_bleeding) {
        return FlowCycleAction::None;
    }
    let mut sorted: Vec<&Cycle> = cycles.iter().collect();
    sorted.sort_by_key(|c| c.start);

    for (i, c) in sorted.iter().enumerate() {
        let next_start = sorted.get(i + 1).map(|n| n.start);
        let covered = match c.end {
            Some(end) => c.start <= date && date <= end,
            None => {
                date >= c.start
                    && i64::from((date - c.start).get_days()) < MAX_AUTO_PERIOD_DAYS
                    && next_start.is_none_or(|ns| date < ns)
            }
        };
        if covered {
            return FlowCycleAction::None;
        }
    }

    let prev = sorted.iter().rev().find(|c| c.start < date).copied();
    let next = sorted.iter().find(|c| c.start > date).copied();

    let extend_right = prev.and_then(|c| {
        let end = c.end?;
        let gap = i64::from((date - end).get_days());
        let span = i64::from((date - c.start).get_days()) + 1;
        ((1..=MAX_FLOW_LINK_GAP_DAYS).contains(&gap) && span <= MAX_AUTO_PERIOD_DAYS).then(|| {
            (
                gap,
                FlowCycleAction::Update {
                    id: c.id.clone(),
                    start: c.start,
                    end: Some(date),
                },
            )
        })
    });

    let extend_left = next.and_then(|c| {
        let gap = i64::from((c.start - date).get_days());
        let eff_end = c.end.unwrap_or(c.start);
        let span = i64::from((eff_end - date).get_days()) + 1;
        ((1..=MAX_FLOW_LINK_GAP_DAYS).contains(&gap) && span <= MAX_AUTO_PERIOD_DAYS).then(|| {
            (
                gap,
                FlowCycleAction::Update {
                    id: c.id.clone(),
                    start: date,
                    end: c.end,
                },
            )
        })
    });

    match (extend_right, extend_left) {
        (Some((rg, ra)), Some((lg, la))) => {
            if rg <= lg {
                ra
            } else {
                la
            }
        }
        (Some((_, ra)), None) => ra,
        (None, Some((_, la))) => la,
        (None, None) => FlowCycleAction::Create {
            start: date,
            end: date,
        },
    }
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

    #[test]
    fn flow_cycle_action_links_bleeding_and_ignores_spotting() {
        let d = |s: &str| s.parse::<Date>().unwrap();
        let cy = |id: &str, start: &str, end: Option<&str>| Cycle {
            id: id.into(),
            start: d(start),
            end: end.map(d),
            excluded: false,
            exclude_reason: None,
            keep_outlier: false,
            version: 1,
        };

        assert_eq!(
            flow_cycle_action(&[], d("2026-05-01"), Some(Flow::Spotting)),
            FlowCycleAction::None
        );
        assert_eq!(
            flow_cycle_action(&[], d("2026-05-01"), None),
            FlowCycleAction::None
        );
        assert_eq!(
            flow_cycle_action(&[], d("2026-05-01"), Some(Flow::Light)),
            FlowCycleAction::Create {
                start: d("2026-05-01"),
                end: d("2026-05-01"),
            }
        );

        let closed = vec![cy("c1", "2026-05-01", Some("2026-05-03"))];
        assert_eq!(
            flow_cycle_action(&closed, d("2026-05-02"), Some(Flow::Heavy)),
            FlowCycleAction::None
        );
        assert_eq!(
            flow_cycle_action(&closed, d("2026-05-05"), Some(Flow::Medium)),
            FlowCycleAction::Update {
                id: "c1".into(),
                start: d("2026-05-01"),
                end: Some(d("2026-05-05")),
            }
        );
        assert_eq!(
            flow_cycle_action(&closed, d("2026-04-30"), Some(Flow::Light)),
            FlowCycleAction::Update {
                id: "c1".into(),
                start: d("2026-04-30"),
                end: Some(d("2026-05-03")),
            }
        );
        // 3-day gap starts a new period instead of extending.
        assert_eq!(
            flow_cycle_action(&closed, d("2026-05-06"), Some(Flow::Light)),
            FlowCycleAction::Create {
                start: d("2026-05-06"),
                end: d("2026-05-06"),
            }
        );

        // Ongoing cycle covers days within 15 days without mutating it, then allows a new cycle.
        let ongoing = vec![cy("c2", "2026-05-01", None)];
        assert_eq!(
            flow_cycle_action(&ongoing, d("2026-05-02"), Some(Flow::Heavy)),
            FlowCycleAction::None
        );
        assert_eq!(
            flow_cycle_action(&ongoing, d("2026-05-20"), Some(Flow::Heavy)),
            FlowCycleAction::Create {
                start: d("2026-05-20"),
                end: d("2026-05-20"),
            }
        );
    }
}
