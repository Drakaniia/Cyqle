use chrono::{Duration, NaiveDate};
use cycle_engine::*;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

/// Periods from Jan 1 2026 with the given cycle lengths; each lasts 5 days.
fn input(lengths: &[i64]) -> Input {
    let mut start = d("2026-01-01");
    let mut periods = vec![];
    for i in 0..=lengths.len() {
        periods.push(Period {
            start,
            end: Some(start + Duration::days(4)),
            excluded: false,
            keep_outlier: false,
        });
        if i < lengths.len() {
            start += Duration::days(lengths[i]);
        }
    }
    Input {
        periods,
        bbt: vec![],
        lh_positive: vec![],
        stages: vec![],
        luteal_override: None,
        typical_length: None,
    }
}

#[test]
fn averages_variability_and_regularity_of_valid_cycles() {
    let s = insights(&input(&[27, 30, 28, 31, 29, 26]));
    let c = s.cycle_length.unwrap();
    assert_eq!((c.count, c.min, c.max), (6, 26, 31));
    assert!((c.mean - 28.5).abs() < 1e-9);
    assert!((c.sd - 3.5f64.sqrt()).abs() < 1e-9); // sample σ: 17.5 / 5
    let p = s.period_length.unwrap();
    assert_eq!((p.count, p.mean, p.sd), (7, 5.0, 0.0));
    assert_eq!(s.regularity, Some(100));
}

#[test]
fn regularity_is_the_share_of_cycles_within_3_days_of_the_median() {
    assert_eq!(insights(&input(&[20, 28, 28, 28, 36])).regularity, Some(60));
    assert_eq!(insights(&input(&[28, 28])).regularity, None);
}

#[test]
fn history_marks_excluded_and_outlier_cycles_and_stats_skip_them() {
    let mut i = input(&[28, 15, 28]);
    i.periods[0].excluded = true;
    let s = insights(&i);
    let marks: Vec<_> = s
        .history
        .iter()
        .map(|c| (c.start, c.length, c.excluded, c.outlier))
        .collect();
    assert_eq!(
        marks,
        vec![
            (d("2026-01-01"), 28, true, false),
            (d("2026-01-29"), 15, false, true),
            (d("2026-02-13"), 28, false, false),
        ]
    );
    assert_eq!(s.cycle_length.unwrap().count, 1);
    assert_eq!(s.period_length.unwrap().count, 3); // the excluded cycle's period is skipped
}

#[test]
fn no_periods_means_no_insights() {
    let mut i = input(&[]);
    i.periods.clear();
    let s = insights(&i);
    assert_eq!(
        (s.cycle_length, s.period_length, s.regularity),
        (None, None, None)
    );
    assert!(s.history.is_empty());
}

#[test]
fn phases_of_a_past_cycle_use_the_period_and_calendar_ovulation() {
    // Regular 28s; past cycle May 21 -> Jun 18, so calendar ovulation is Jun 4.
    let i = input(&[28; 6]);
    let today = d("2026-06-25");
    let phase = |s: &str| phase_on(&i, d(s), today);
    assert_eq!(phase("2025-12-31"), None);
    assert_eq!(phase("2026-05-25"), Some(Phase::Menstrual));
    assert_eq!(phase("2026-05-26"), Some(Phase::Follicular));
    assert_eq!(phase("2026-06-02"), Some(Phase::Follicular));
    assert_eq!(phase("2026-06-03"), Some(Phase::Ovulatory));
    assert_eq!(phase("2026-06-05"), Some(Phase::Ovulatory));
    assert_eq!(phase("2026-06-06"), Some(Phase::Luteal));
    assert_eq!(phase("2026-06-17"), Some(Phase::Luteal));
}

#[test]
fn phases_of_the_current_cycle_follow_the_forecast_until_its_end() {
    // Last start Jun 18; predicted ovulation Jul 2, next start Jul 16.
    let i = input(&[28; 6]);
    let today = d("2026-06-25");
    let phase = |s: &str| phase_on(&i, d(s), today);
    assert_eq!(phase("2026-06-18"), Some(Phase::Menstrual));
    assert_eq!(phase("2026-06-25"), Some(Phase::Follicular));
    assert_eq!(phase("2026-07-02"), Some(Phase::Ovulatory));
    assert_eq!(phase("2026-07-15"), Some(Phase::Luteal));
    assert_eq!(phase("2026-07-16"), None);
}

#[test]
fn confirmed_ovulation_moves_a_past_cycles_phases() {
    let mut i = input(&[28; 6]);
    // Six lows ending Jun 8, then three highs: BBT ovulation Jun 8 instead of the calendar Jun 4.
    i.bbt = (-5..=3)
        .map(|k| BbtReading {
            date: d("2026-06-08") + Duration::days(k),
            celsius: if k <= 0 { 36.4 } else { 36.9 },
            disturbed: false,
        })
        .collect();
    let today = d("2026-06-25");
    assert_eq!(
        phase_on(&i, d("2026-06-05"), today),
        Some(Phase::Follicular)
    );
    assert_eq!(phase_on(&i, d("2026-06-08"), today), Some(Phase::Ovulatory));
}

#[test]
fn no_phase_in_excluded_cycles_or_during_pregnancy() {
    let mut i = input(&[28; 6]);
    i.periods[5].excluded = true; // May 21 -> Jun 18
    let today = d("2026-06-25");
    assert_eq!(phase_on(&i, d("2026-06-01"), today), None);
    assert_eq!(
        phase_on(&i, d("2026-04-30"), today),
        Some(Phase::Follicular)
    );

    i.stages = vec![Stage {
        since: d("2026-04-01"),
        mode: Mode::Pregnancy {
            lmp: d("2026-03-26"),
            due_override: None,
        },
    }];
    assert_eq!(phase_on(&i, d("2026-04-30"), today), None);
    assert_eq!(phase_on(&i, d("2026-03-27"), today), Some(Phase::Menstrual));
}
