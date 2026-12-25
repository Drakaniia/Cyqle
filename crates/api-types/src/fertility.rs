//! Phase 4 fertility & health types (roadmap Epics 4.1 to 4.5, spec §3.4, §3.9, §7): BBT logs,
//! LH and pregnancy test logs, and engine insight re-exports.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

pub use cycle_engine::{BbtShift, CycleRecord, Insights, LengthStats, Phase};

/// `PUT /v1/bbt/{date}`: basal body temperature for a day. Always in °C on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BbtLogPut {
    /// Temperature in degrees Celsius (34.0 to 42.0).
    pub celsius: f64,
    /// Optional local reading time, `HH:MM` (24-hour).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    /// Bad sleep, illness, alcohol, etc. Skipped by 3-over-6 shift detection.
    #[serde(default)]
    pub disturbed: bool,
}

/// A logged basal body temperature. `version` is the ETag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BbtLog {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub date: Date,
    pub celsius: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    pub disturbed: bool,
    pub version: i32,
}

/// Kind of home test strip (spec §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TestType {
    Lh,
    Pregnancy,
}

impl TestType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lh => "lh",
            Self::Pregnancy => "pregnancy",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "lh" => Self::Lh,
            "pregnancy" => Self::Pregnancy,
            _ => return None,
        })
    }
}

/// Result of an LH or pregnancy test (spec §3.4).
///
/// LH allows `negative`, `positive`, `peak`. Pregnancy allows `negative`, `positive`, `faint`, `invalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TestResult {
    Negative,
    Positive,
    Peak,
    Faint,
    Invalid,
}

impl TestResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Negative => "negative",
            Self::Positive => "positive",
            Self::Peak => "peak",
            Self::Faint => "faint",
            Self::Invalid => "invalid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "negative" => Self::Negative,
            "positive" => Self::Positive,
            "peak" => Self::Peak,
            "faint" => Self::Faint,
            "invalid" => Self::Invalid,
            _ => return None,
        })
    }

    pub fn valid_for(self, kind: TestType) -> bool {
        match kind {
            TestType::Lh => matches!(self, Self::Negative | Self::Positive | Self::Peak),
            TestType::Pregnancy => {
                matches!(
                    self,
                    Self::Negative | Self::Positive | Self::Faint | Self::Invalid
                )
            }
        }
    }
}

/// `PUT /v1/tests/{date}`: log an LH or pregnancy test for a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TestLogPut {
    #[serde(rename = "type")]
    pub kind: TestType,
    pub result: TestResult,
}

/// A logged LH or pregnancy test. `version` is the ETag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TestLog {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub date: Date,
    #[serde(rename = "type")]
    pub kind: TestType,
    pub result: TestResult,
    pub version: i32,
}

/// Tombstone for a deleted test log in `Snapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DeletedTest {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub date: Date,
    #[serde(rename = "type")]
    pub kind: TestType,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_result_validation_matches_kind() {
        assert!(TestResult::Peak.valid_for(TestType::Lh));
        assert!(!TestResult::Peak.valid_for(TestType::Pregnancy));
        assert!(TestResult::Faint.valid_for(TestType::Pregnancy));
        assert!(!TestResult::Faint.valid_for(TestType::Lh));
        assert!(TestResult::Positive.valid_for(TestType::Lh));
        assert!(TestResult::Positive.valid_for(TestType::Pregnancy));
    }
}
