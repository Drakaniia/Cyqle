//! Rule-based statistics for insight cards and charts (spec §3.9).

use crate::predict::{
    RECENT, completed, confirmed_ovulation, days, forecast, period_lengths, sorted_periods,
    weighted_stats,
};
use crate::{Input, Mode};
use jiff::{ToSpan, civil::Date};

// Regularity and phase thresholds, pending clinical review (spec §12.5).
const REGULAR_BAND: f64 = 3.0;
const MIN_REGULARITY_CYCLES: usize = 3;
const OVULATORY_DAYS: i64 = 1;

/// Plain (unweighted) statistics, so insight cards can cite them ("your last 6 cycles averaged 29 days").
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LengthStats {
    pub count: usize,
    pub mean: f64,
    /// Sample standard deviation; 0 for a single value.
    pub sd: f64,
    pub min: i64,
    pub max: i64,
}

/// One completed cycle for the cycle-length history chart.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CycleRecord {
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub start: Date,
    pub length: i64,
    pub excluded: bool,
    /// Auto-flagged outlier, dropped from statistics.
    pub outlier: bool,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Insights {
    /// The last 12 valid cycles: not excluded, not outliers.
    pub cycle_length: Option<LengthStats>,
    /// The last 12 plausible logged periods.
    pub period_length: Option<LengthStats>,
    /// Percent of those cycles within ±3 days of their median. `None` under 3 cycles.
    pub regularity: Option<u8>,
    /// Every completed cycle, oldest first, excluded ones and outliers marked.
    pub history: Vec<CycleRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum Phase {
    Menstrual,
    Follicular,
    /// Ovulation day ±1.
    Ovulatory,
    Luteal,
}

pub fn insights(input: &Input) -> Insights {
    let periods = sorted_periods(input);
    let cycles = completed(input, &periods);
    let valid: Vec<f64> = cycles
        .iter()
        .filter(|c| !c.period.excluded && !c.outlier)
        .map(|c| c.length as f64)
        .take(RECENT)
        .collect();
    let regularity = (valid.len() >= MIN_REGULARITY_CYCLES).then(|| {
        let mut s = valid.clone();
        s.sort_by(f64::total_cmp);
        let median = (s[(s.len() - 1) / 2] + s[s.len() / 2]) / 2.0;
        let regular = s
            .iter()
            .filter(|&&x| (x - median).abs() <= REGULAR_BAND)
            .count();
        (100.0 * regular as f64 / s.len() as f64).round() as u8
    });
    Insights {
        cycle_length: stats(&valid),
        period_length: stats(&period_lengths(&periods)),
        regularity,
        history: cycles
            .iter()
            .rev()
            .map(|c| CycleRecord {
                start: c.period.start,
                length: c.length,
                excluded: c.period.excluded,
                outlier: c.outlier,
            })
            .collect(),
    }
}

fn stats(values: &[f64]) -> Option<LengthStats> {
    let (mean, sd) = (!values.is_empty()).then(|| weighted_stats(values, 1.0))?;
    Some(LengthStats {
        count: values.len(),
        mean,
        sd,
        min: values.iter().cloned().fold(f64::INFINITY, f64::min) as i64,
        max: values.iter().cloned().fold(f64::NEG_INFINITY, f64::max) as i64,
    })
}

/// Cycle phase on `date`, for the Home screen and symptom frequency by phase.
///
/// Past cycles use their logged period end and confirmed ovulation (BBT, then LH), else the learned
/// luteal length. The current cycle uses the forecast, up to its predicted end. `None` before the
/// first period, in excluded cycles, during pregnancy and after the current cycle's predicted end.
/// Runs a full forecast per call.
pub fn phase_on(input: &Input, date: Date, today: Date) -> Option<Phase> {
    if matches!(input.mode_on(date), Mode::Pregnancy { .. }) {
        return None;
    }
    let f = forecast(input, today)?;
    let periods = sorted_periods(input);
    let i = periods.iter().rposition(|p| p.start <= date)?;
    let p = &periods[i];
    if p.excluded {
        return None;
    }
    let (cycle_end, ovulation) = match periods.get(i + 1) {
        Some(next) => (
            next.start,
            confirmed_ovulation(input, p.start, Some(next.start))
                .map_or(next.start - f.luteal_length.days(), |(ov, _)| ov),
        ),
        None => (f.next[0].start, f.next[0].ovulation),
    };
    if date >= cycle_end {
        return None;
    }
    let bleed_end = p.end.unwrap_or(p.start + (f.period_length - 1).days());
    Some(match () {
        _ if date <= bleed_end => Phase::Menstrual,
        _ if days(ovulation, date).abs() <= OVULATORY_DAYS => Phase::Ovulatory,
        _ if date < ovulation => Phase::Follicular,
        _ => Phase::Luteal,
    })
}
