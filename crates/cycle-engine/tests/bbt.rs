use chrono::{Duration, NaiveDate};
use cycle_engine::{BbtReading, detect_bbt_shift};

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

/// Daily readings from Mar 1; a negative temp marks the reading as disturbed (stored as its absolute value).
fn temps(t: &[f64]) -> Vec<BbtReading> {
    t.iter()
        .enumerate()
        .map(|(i, &c)| BbtReading {
            date: d("2026-03-01") + Duration::days(i as i64),
            celsius: c.abs(),
            disturbed: c < 0.0,
        })
        .collect()
}

const LOW: [f64; 6] = [36.4, 36.5, 36.6, 36.4, 36.5, 36.3]; // cover line 36.6

#[test]
fn three_highs_with_third_0_2_above_cover_line_confirm_ovulation_the_day_before() {
    let r = temps(&[&LOW[..], &[36.7, 36.7, 36.8]].concat());
    assert_eq!(
        detect_bbt_shift(&r).map(|s| s.ovulation),
        Some(d("2026-03-06"))
    ); // first high is Mar 7
}

#[test]
fn shift_reports_the_cover_line_for_the_chart() {
    let r = temps(&[&LOW[..], &[36.7, 36.7, 36.8]].concat());
    assert_eq!(detect_bbt_shift(&r).map(|s| s.cover_line), Some(36.6));
}

#[test]
fn third_high_under_0_2_above_cover_line_is_no_shift() {
    assert_eq!(
        detect_bbt_shift(&temps(&[&LOW[..], &[36.7, 36.7, 36.75]].concat())).map(|s| s.ovulation),
        None
    );
}

#[test]
fn a_dip_to_the_cover_line_breaks_the_run() {
    assert_eq!(
        detect_bbt_shift(&temps(&[&LOW[..], &[36.7, 36.6, 36.8]].concat())).map(|s| s.ovulation),
        None
    );
}

#[test]
fn disturbed_readings_are_skipped() {
    // Disturbed spike in the low phase must not raise the cover line; disturbed dip among highs must not break the run.
    let r = temps(&[
        36.4, 36.5, -37.2, 36.6, 36.4, 36.5, 36.3, 36.7, -36.2, 36.7, 36.8,
    ]);
    assert_eq!(
        detect_bbt_shift(&r).map(|s| s.ovulation),
        Some(d("2026-03-07"))
    );
}

#[test]
fn too_few_readings_is_no_shift() {
    assert_eq!(
        detect_bbt_shift(&temps(&[36.4, 36.5, 36.8, 36.9, 37.0])).map(|s| s.ovulation),
        None
    );
    assert_eq!(detect_bbt_shift(&[]), None);
}

#[test]
fn unsorted_input_is_handled() {
    let mut r = temps(&[&LOW[..], &[36.7, 36.7, 36.8]].concat());
    r.reverse();
    assert_eq!(
        detect_bbt_shift(&r).map(|s| s.ovulation),
        Some(d("2026-03-06"))
    );
}
