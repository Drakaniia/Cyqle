use crate::BbtReading;
use jiff::{ToSpan, civil::Date};

const BBT_SHIFT_C: f64 = 0.2;

/// A detected thermal shift, for the ovulation estimate and the temperature chart (spec §3.4).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct BbtShift {
    /// Confirmed ovulation: the day before the first high temp.
    #[cfg_attr(feature = "openapi", schema(value_type = String, format = Date))]
    pub ovulation: Date,
    /// Max of the 6 undisturbed temps before the shift, in °C.
    pub cover_line: f64,
}

/// "3-over-6" thermal shift: the first 3 undisturbed temps above the prior-6 max, the 3rd by ≥ 0.2 °C.
pub fn detect_bbt_shift(readings: &[BbtReading]) -> Option<BbtShift> {
    let mut r: Vec<&BbtReading> = readings.iter().filter(|r| !r.disturbed).collect();
    r.sort_by_key(|r| r.date);
    r.windows(9).find_map(|w| {
        let cover_line = w[..6].iter().map(|r| r.celsius).fold(f64::MIN, f64::max);
        let highs = &w[6..];
        // Epsilon absorbs float noise, e.g. 36.6 + 0.2 = 36.800000000000004.
        (highs.iter().all(|r| r.celsius > cover_line)
            && highs[2].celsius >= cover_line + BBT_SHIFT_C - 1e-9)
            .then(|| BbtShift {
                ovulation: highs[0].date - 1.days(),
                cover_line,
            })
    })
}
