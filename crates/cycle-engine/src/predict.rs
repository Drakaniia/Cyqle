use crate::{
    BbtReading, Confidence, Forecast, Input, Mode, OvulationSource, Period, Prediction, Projection,
    detect_bbt_shift,
};
use jiff::{ToSpan, civil::Date};

const DECAY: f64 = 0.85;
const PREGNANCY_DAYS: i64 = 280;
pub(crate) const RECENT: usize = 12;
const PROJECTIONS: i64 = 3;
const DEFAULT_LUTEAL: i64 = 14;
const MIN_LUTEAL: i64 = 10;
const MAX_LUTEAL: i64 = 16;
const LUTEAL_SAMPLES: usize = 6;
const MIN_CYCLES: usize = 3;
const DEFAULT_LENGTH: f64 = 28.0;
const DEFAULT_SIGMA: f64 = 4.0;
const DEFAULT_PERIOD: i64 = 5;
const MAX_PERIOD: i64 = 15;
const MIN_LENGTH: i64 = 18;
const MAX_LENGTH: i64 = 60;
const MAX_RANGE: f64 = 10.0;
const PERI_MAX_LENGTH: i64 = 90;
const PERI_MAX_RANGE: f64 = 15.0;
const PERI_WIDEN: f64 = 1.5;
// Clinician prompt thresholds, pending clinical review (spec §12.5).
const CLINICIAN_MIN: i64 = 21;
const CLINICIAN_MAX: i64 = 38;
const MISSED_DAYS: i64 = 90;
const IRREGULAR_SIGMA: f64 = 4.5;
const IRREGULAR_SPREAD: f64 = 9.0;

/// A completed cycle: a period's start to the next period's start.
pub(crate) struct Cycle<'a> {
    pub period: &'a Period,
    pub length: i64,
    /// Outside the plausible range for the stage at its start, and not kept by the user.
    pub outlier: bool,
}

pub(crate) fn sorted_periods(input: &Input) -> Vec<Period> {
    let mut periods = input.periods.clone();
    periods.sort_by_key(|p| p.start);
    periods
}

/// Completed cycles, most recent first, user-excluded ones included. `periods` must be sorted.
pub(crate) fn completed<'a>(input: &Input, periods: &'a [Period]) -> Vec<Cycle<'a>> {
    periods
        .windows(2)
        .rev()
        .map(|w| {
            let (p, length) = (&w[0], days(w[0].start, w[1].start));
            let max_length = match input.mode_on(p.start) {
                Mode::Perimenopause => PERI_MAX_LENGTH,
                _ => MAX_LENGTH,
            };
            let outlier =
                !p.excluded && !p.keep_outlier && !(MIN_LENGTH..=max_length).contains(&length);
            Cycle {
                period: p,
                length,
                outlier,
            }
        })
        .collect()
}

/// Confirmed ovulation between `start` and `end` (exclusive; `None` = open-ended). A BBT shift beats
/// an LH surge, which implies ovulation the day after the first positive.
pub(crate) fn confirmed_ovulation(
    input: &Input,
    start: Date,
    end: Option<Date>,
) -> Option<(Date, OvulationSource)> {
    let within = |d: Date| d >= start && end.is_none_or(|e| d < e);
    let bbt: Vec<BbtReading> = input
        .bbt
        .iter()
        .filter(|r| within(r.date))
        .cloned()
        .collect();
    detect_bbt_shift(&bbt)
        .map(|s| (s.ovulation, OvulationSource::Bbt))
        .or_else(|| {
            input
                .lh_positive
                .iter()
                .filter(|&&lh| within(lh))
                .min()
                .map(|&lh| (lh + 1.days(), OvulationSource::Lh))
        })
}

/// Earliest and latest (peak) fertile mucus dates between `start` and `end` (exclusive).
fn mucus_window(input: &Input, start: Date, end: Option<Date>) -> Option<(Date, Date)> {
    let within = |d: Date| d >= start && end.is_none_or(|e| d < e);
    let mut dates = input.fertile_mucus.iter().copied().filter(|&d| within(d));
    let first = dates.next()?;
    let (mut min_d, mut max_d) = (first, first);
    for d in dates {
        min_d = min_d.min(d);
        max_d = max_d.max(d);
    }
    Some((min_d, max_d))
}

pub fn predict(input: &Input, today: Date) -> Prediction {
    if let Mode::Pregnancy { lmp, due_override } = input.mode_on(today) {
        let due_date = due_override.unwrap_or(lmp + PREGNANCY_DAYS.days());
        return Prediction::Pregnant {
            due_date,
            gestational_age_days: PREGNANCY_DAYS - days(today, due_date),
        };
    }
    forecast(input, today).map_or(Prediction::Empty, Prediction::Cycle)
}

/// The cycle forecast regardless of pregnancy mode. `None` when no periods are logged.
pub(crate) fn forecast(input: &Input, today: Date) -> Option<Forecast> {
    let periods = sorted_periods(input);
    let last = periods.last()?;

    let (max_range, widen) = match input.mode_on(today) {
        Mode::Perimenopause => (PERI_MAX_RANGE, PERI_WIDEN),
        _ => (MAX_RANGE, 1.0),
    };

    let cycles: Vec<Cycle> = completed(input, &periods)
        .into_iter()
        .filter(|c| !c.period.excluded)
        .collect();
    let outliers = cycles
        .iter()
        .filter(|c| c.outlier)
        .map(|c| c.period.start)
        .rev()
        .collect();
    let lengths: Vec<f64> = cycles
        .iter()
        .filter(|c| !c.outlier)
        .map(|c| c.length as f64)
        .take(RECENT)
        .collect();
    let sparse = lengths.len() < MIN_CYCLES;
    let mut padded = lengths.clone();
    let pad = input
        .typical_length
        .map_or(DEFAULT_LENGTH, |l| l.clamp(MIN_LENGTH, MAX_LENGTH) as f64);
    padded.resize(MIN_CYCLES.max(lengths.len()), pad);
    let (mean, mut sigma) = weighted_stats(&padded, DECAY);
    if sparse {
        sigma = sigma.max(DEFAULT_SIGMA);
    }
    let period_lengths = period_lengths(&periods);
    let period_length = if period_lengths.is_empty() {
        DEFAULT_PERIOD
    } else {
        weighted_stats(&period_lengths, DECAY).0.round() as i64
    };
    let confidence = match () {
        _ if sparse => Confidence::Low,
        _ if sigma <= 2.0 && lengths.len() >= 6 => Confidence::High,
        _ if sigma <= 4.0 => Confidence::Medium,
        _ => Confidence::Low,
    };
    let last6 = &lengths[..lengths.len().min(6)];
    let spread = last6.iter().cloned().fold(f64::NAN, f64::max)
        - last6.iter().cloned().fold(f64::NAN, f64::min);
    let irregular = sigma > IRREGULAR_SIGMA || spread > IRREGULAR_SPREAD;

    // Luteal length learned from BBT-confirmed completed cycles: next start − confirmed ovulation.
    let learned: Vec<i64> = cycles
        .iter()
        .filter_map(|c| {
            let next_start = c.period.start + c.length.days();
            confirmed_ovulation(input, c.period.start, Some(next_start))
                .filter(|&(_, source)| source == OvulationSource::Bbt)
                .map(|(ov, _)| days(ov, next_start))
        })
        .take(LUTEAL_SAMPLES)
        .collect();
    let luteal = input
        .luteal_override
        .or_else(|| {
            (learned.len() >= 2)
                .then(|| (learned.iter().sum::<i64>() as f64 / learned.len() as f64).round() as i64)
        })
        .unwrap_or(DEFAULT_LUTEAL)
        .clamp(MIN_LUTEAL, MAX_LUTEAL);
    let confirmed = confirmed_ovulation(input, last.start, None);
    let mucus = confirmed
        .is_none()
        .then(|| mucus_window(input, last.start, None))
        .flatten();

    let atypical = cycles
        .iter()
        .take(4)
        .filter(|c| !(CLINICIAN_MIN..=CLINICIAN_MAX).contains(&c.length))
        .count();
    let see_clinician = atypical >= 3 || days(last.start, today) > MISSED_DAYS;

    let expected = match confirmed {
        Some((ov, _)) => ov + luteal.days(),
        None => last.start + (mean.round() as i64).days(),
    };
    let late_by = (today > expected).then(|| days(expected, today));
    let shift = late_by.unwrap_or(0).days();

    let next = (1..=PROJECTIONS)
        .map(|k| {
            let start = if confirmed.is_some() {
                expected + (((k - 1) as f64 * mean).round() as i64).days() + shift
            } else {
                last.start + ((k as f64 * mean).round() as i64).days() + shift
            };
            let spread = widen * sigma * (k as f64).sqrt();
            let half = spread.round().clamp(1.0, max_range) as i64;
            let wide = (1.5 * spread).round().clamp(1.0, max_range) as i64;
            // No new period logged yet, so it cannot start before today.
            let range = ((start - half.days()).max(today), start + half.days());
            let calendar = (start - luteal.days(), OvulationSource::Calendar);
            let (ovulation, ovulation_source, fertile, precise) =
                if let Some((ov, src)) = confirmed.filter(|_| k == 1) {
                    (ov, src, (ov - 5.days(), ov + 1.days()), true)
                } else if let Some((first_mucus, peak_mucus)) = mucus.filter(|_| k == 1) {
                    (
                        peak_mucus,
                        OvulationSource::Mucus,
                        (
                            (peak_mucus - 5.days()).min(first_mucus),
                            peak_mucus + 1.days(),
                        ),
                        true,
                    )
                } else {
                    let (ov, src) = calendar;
                    let precise = !irregular;
                    // Not precise: no single ovulation date, so the window spans the whole start range.
                    let (early, late) = if precise {
                        (ov, ov)
                    } else {
                        (range.0 - luteal.days(), range.1 - luteal.days())
                    };
                    (ov, src, (early - 5.days(), late + 1.days()), precise)
                };
            Projection {
                start,
                range,
                wide: ((start - wide.days()).max(today), start + wide.days()),
                ovulation,
                ovulation_source,
                fertile,
                precise,
            }
        })
        .collect();

    Some(Forecast {
        cycle_day: days(last.start, today) + 1,
        mean_length: mean,
        sigma,
        confidence,
        irregular,
        late_by,
        period_length,
        luteal_length: luteal,
        next,
        outliers,
        see_clinician,
    })
}

/// Plausible logged period lengths (1 to 15 days), most recent first, last 12, excluded cycles skipped.
/// `periods` must be sorted.
pub(crate) fn period_lengths(periods: &[Period]) -> Vec<f64> {
    periods
        .iter()
        .rev()
        .filter(|p| !p.excluded)
        .filter_map(|p| p.end.map(|e| days(p.start, e) + 1))
        .filter(|len| (1..=MAX_PERIOD).contains(len))
        .map(|len| len as f64)
        .take(RECENT)
        .collect()
}

pub(crate) fn days(from: Date, to: Date) -> i64 {
    i64::from((to - from).get_days())
}

/// Exponentially decayed mean and unbiased (reliability-weighted) standard deviation.
/// `values` are most recent first: weight = decay^age. `decay` 1.0 gives the plain mean and sample σ.
pub(crate) fn weighted_stats(values: &[f64], decay: f64) -> (f64, f64) {
    let w: Vec<f64> = (0..values.len())
        .map(|age| decay.powi(age as i32))
        .collect();
    let v1: f64 = w.iter().sum();
    let v2: f64 = w.iter().map(|x| x * x).sum();
    let mean = values.iter().zip(&w).map(|(x, w)| x * w).sum::<f64>() / v1;
    let ss = values
        .iter()
        .zip(&w)
        .map(|(x, w)| w * (x - mean).powi(2))
        .sum::<f64>();
    let denom = v1 - v2 / v1;
    (
        mean,
        if denom > 0.0 {
            (ss / denom).sqrt()
        } else {
            0.0
        },
    )
}
