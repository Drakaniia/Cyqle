//! Cycle prediction engine (spec §6, decisions in §1.3). Pure and deterministic: `today` is an input.
//!
//! The `serde` feature derives `Serialize`/`Deserialize` on every public type for `api-types` and Tauri IPC.

mod bbt;
mod insights;
mod predict;

pub use bbt::{BbtShift, detect_bbt_shift};
pub use insights::{CycleRecord, Insights, LengthStats, Phase, insights, phase_on};
pub use predict::predict;

use chrono::NaiveDate;

/// One logged period. It also starts the cycle that runs until the next period's start.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Period {
    pub start: NaiveDate,
    /// Last bleeding day, inclusive. `None` while ongoing or not logged.
    pub end: Option<NaiveDate>,
    /// User excluded this cycle from predictions and statistics.
    pub excluded: bool,
    /// User confirmed an auto-flagged outlier cycle is real, so it counts again.
    pub keep_outlier: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BbtReading {
    pub date: NaiveDate,
    pub celsius: f64,
    /// Bad sleep, illness, alcohol and so on. Skipped by shift detection.
    pub disturbed: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Mode {
    Period,
    TryingToConceive,
    Pregnancy {
        lmp: NaiveDate,
        due_override: Option<NaiveDate>,
    },
    Perimenopause,
}

/// One life stage (spec §3.6). It runs until the next stage's `since`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Stage {
    pub since: NaiveDate,
    pub mode: Mode,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Input {
    pub periods: Vec<Period>,
    pub bbt: Vec<BbtReading>,
    /// Dates of positive or peak LH tests.
    pub lh_positive: Vec<NaiveDate>,
    /// Dated life-stage history, any order. No stage in effect on a date means `Mode::Period`.
    /// The current mode is the stage in effect today. Each cycle is judged by the stage at its start.
    pub stages: Vec<Stage>,
    /// Manual luteal length setting; wins over the learned value.
    pub luteal_override: Option<i64>,
    /// The user's own typical cycle length (onboarding). Pads sparse history in place of the
    /// 28-day population default; clamped to the plausible 18 to 60 days.
    #[cfg_attr(feature = "serde", serde(default))]
    pub typical_length: Option<i64>,
}

impl Input {
    /// The mode in effect on `date`: the latest stage that started on or before it.
    pub fn mode_on(&self, date: NaiveDate) -> Mode {
        self.stages
            .iter()
            .filter(|s| s.since <= date)
            .max_by_key(|s| s.since)
            .map_or(Mode::Period, |s| s.mode.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum OvulationSource {
    Calendar,
    Lh,
    Bbt,
}

/// One projected cycle: the next period start and the fertile window before it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Projection {
    pub start: NaiveDate,
    /// About a 68% interval (±σ·√k).
    pub range: (NaiveDate, NaiveDate),
    /// Wider "likely" display band (±1.5σ·√k).
    pub wide: (NaiveDate, NaiveDate),
    pub ovulation: NaiveDate,
    pub ovulation_source: OvulationSource,
    pub fertile: (NaiveDate, NaiveDate),
    /// False when irregular and calendar-based: show "possible fertile days", no single ovulation date.
    pub precise: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Forecast {
    /// 1-based day of the current cycle.
    pub cycle_day: i64,
    pub mean_length: f64,
    pub sigma: f64,
    pub confidence: Confidence,
    pub irregular: bool,
    pub late_by: Option<i64>,
    pub period_length: i64,
    pub luteal_length: i64,
    /// Next 3 cycles, confidence widening with each.
    pub next: Vec<Projection>,
    /// Starts of cycles dropped as outliers, for the UI to flag.
    pub outliers: Vec<NaiveDate>,
    /// Informational "consider talking to a clinician" prompt. No diagnosis.
    pub see_clinician: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Prediction {
    /// No periods logged yet.
    Empty,
    /// Pregnancy mode: cycle predictions paused.
    Pregnant {
        due_date: NaiveDate,
        gestational_age_days: i64,
    },
    Cycle(Forecast),
}
