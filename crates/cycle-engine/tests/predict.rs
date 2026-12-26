use cycle_engine::*;
use jiff::{ToSpan, civil::Date};

fn d(s: &str) -> Date {
    s.parse().unwrap()
}

/// Periods starting at `first` with the given cycle lengths between starts; each lasts 5 days.
fn history(first: &str, lengths: &[i64]) -> Vec<Period> {
    let mut start = d(first);
    let mut out = vec![];
    for i in 0..=lengths.len() {
        out.push(Period {
            start,
            end: Some(start + 4.days()),
            excluded: false,
            keep_outlier: false,
        });
        if i < lengths.len() {
            start += lengths[i].days();
        }
    }
    out
}

fn input(periods: Vec<Period>) -> Input {
    Input {
        periods,
        bbt: vec![],
        lh_positive: vec![],
        fertile_mucus: vec![],
        stages: vec![],
        luteal_override: None,
        typical_length: None,
    }
}

fn always(mode: Mode) -> Vec<Stage> {
    vec![Stage {
        since: Date::MIN,
        mode,
    }]
}

fn forecast(i: &Input, today: &str) -> Forecast {
    match predict(i, d(today)) {
        Prediction::Cycle(f) => f,
        other => panic!("expected forecast, got {other:?}"),
    }
}

#[test]
fn regular_28_day_cycles_predict_next_start_with_high_confidence() {
    // Starts: Jan 1, then every 28 days; last start Jun 18 2026.
    let f = forecast(&input(history("2026-01-01", &[28; 6])), "2026-06-25");
    assert_eq!(f.cycle_day, 8);
    assert!((f.mean_length - 28.0).abs() < 1e-9);
    assert_eq!(f.confidence, Confidence::High);
    assert!(!f.irregular);
    assert_eq!(f.late_by, None);
    assert_eq!(f.period_length, 5);
    let n = &f.next[0];
    assert_eq!(n.start, d("2026-07-16"));
    assert_eq!(n.range, (d("2026-07-15"), d("2026-07-17"))); // σ = 0, floor ±1
    assert_eq!(n.ovulation, d("2026-07-02")); // 14-day default luteal
    assert_eq!(n.ovulation_source, OvulationSource::Calendar);
    assert_eq!(n.fertile, (d("2026-06-27"), d("2026-07-03")));
    assert!(n.precise);
    assert_eq!(f.next.len(), 3);
    assert_eq!(f.next[2].start, d("2026-09-10"));
}

#[test]
fn variable_cycles_use_decayed_mean_and_ranges_widen_by_sqrt_k() {
    // Oldest to newest; last start Jun 21. Weighted mean 28.39, σ 1.97 (Python oracle).
    let f = forecast(
        &input(history("2026-01-01", &[27, 30, 28, 31, 29, 26])),
        "2026-06-22",
    );
    assert!((f.mean_length - 28.3896).abs() < 1e-3);
    assert!((f.sigma - 1.9721).abs() < 1e-3);
    assert_eq!(f.confidence, Confidence::High);
    let n = &f.next;
    assert_eq!(
        (n[0].start, n[0].range, n[0].wide),
        (
            d("2026-07-19"),
            (d("2026-07-17"), d("2026-07-21")),
            (d("2026-07-16"), d("2026-07-22"))
        )
    );
    assert_eq!(
        (n[1].start, n[1].range, n[1].wide),
        (
            d("2026-08-17"),
            (d("2026-08-14"), d("2026-08-20")),
            (d("2026-08-13"), d("2026-08-21"))
        )
    );
    assert_eq!(
        (n[2].start, n[2].range, n[2].wide),
        (
            d("2026-09-14"),
            (d("2026-09-11"), d("2026-09-17")),
            (d("2026-09-09"), d("2026-09-19"))
        )
    );
}

#[test]
fn sparse_history_pads_with_28_day_cycles_and_floors_sigma_at_4() {
    // One real 32-day cycle, padded with two virtual 28s: mean 29.55.
    let f = forecast(&input(history("2026-01-01", &[32])), "2026-02-10");
    assert_eq!(f.confidence, Confidence::Low);
    assert_eq!(f.sigma, 4.0);
    assert_eq!(f.next[0].start, d("2026-03-04"));
    assert_eq!(f.next[0].range, (d("2026-02-28"), d("2026-03-08")));
    assert_eq!(f.next[1].range, (d("2026-03-27"), d("2026-04-08"))); // ±round(4·√2) = ±6
}

#[test]
fn typical_length_replaces_the_28_day_padding() {
    let mut i = input(history("2026-03-01", &[]));
    i.typical_length = Some(32);
    let f = forecast(&i, "2026-03-02");
    assert!((f.mean_length - 32.0).abs() < 1e-9);
    assert_eq!(f.next[0].start, d("2026-04-02"));
    // Real cycles still count: one 28 plus two padded 32s.
    let mut i = input(history("2026-01-01", &[28]));
    i.typical_length = Some(32);
    assert!(forecast(&i, "2026-02-10").mean_length < 32.0);
    // Out-of-range answers are clamped.
    i.typical_length = Some(500);
    assert_eq!(forecast(&i, "2026-02-10").next.len(), 3);
}

#[test]
fn single_period_uses_population_default() {
    let f = forecast(&input(history("2026-03-01", &[])), "2026-03-02");
    assert!((f.mean_length - 28.0).abs() < 1e-9);
    assert_eq!(f.next[0].start, d("2026-03-29"));
    assert_eq!(f.confidence, Confidence::Low);
}

#[test]
fn no_periods_is_empty() {
    assert_eq!(predict(&input(vec![]), d("2026-01-01")), Prediction::Empty);
}

#[test]
fn outlier_cycles_are_dropped_and_flagged_unless_kept() {
    let mut p = history("2026-01-01", &[28, 28, 15, 28, 28, 28, 28]);
    let f = forecast(&input(p.clone()), "2026-06-01");
    assert_eq!(f.outliers, vec![d("2026-02-26")]);
    assert!(f.sigma < 1e-9);
    assert_eq!(f.confidence, Confidence::High);

    p[2].keep_outlier = true;
    let f = forecast(&input(p), "2026-06-01");
    assert!(f.outliers.is_empty());
    assert!(f.sigma > 4.0);
}

#[test]
fn user_excluded_cycle_is_ignored_and_not_flagged() {
    let mut p = history("2026-01-01", &[28, 28, 40, 28, 28, 28, 28]);
    p[2].excluded = true;
    let f = forecast(&input(p), "2026-06-01");
    assert!(f.outliers.is_empty());
    assert!(f.sigma < 1e-9);
}

#[test]
fn range_is_capped_at_10_days() {
    let f = forecast(
        &input(history("2026-01-01", &[20, 50, 20, 50, 20, 50])),
        "2026-07-01",
    );
    let n = &f.next[2];
    assert_eq!(n.range, (n.start - 10.days(), n.start + 10.days()));
    assert_eq!(n.wide, n.range);
}

#[test]
fn high_sigma_is_irregular_and_fertile_window_widens_with_the_range() {
    // σ 5.50 > 4.5; next start Jul 30, range Jul 24..Aug 5 (Python oracle).
    let f = forecast(
        &input(history("2026-01-01", &[25, 35, 25, 35, 25, 35])),
        "2026-07-01",
    );
    assert!(f.irregular);
    let n = &f.next[0];
    assert_eq!(n.range, (d("2026-07-24"), d("2026-08-05")));
    assert_eq!(n.fertile, (d("2026-07-05"), d("2026-07-23"))); // range − 14 luteal, −5 / +1
    assert!(!n.precise);
}

#[test]
fn wide_spread_in_last_6_cycles_is_irregular_even_with_low_sigma() {
    // σ 3.37 but 34 − 24 = 10 > 9; range Jul 16..22.
    let f = forecast(
        &input(history("2026-01-01", &[24, 28, 28, 28, 28, 34])),
        "2026-06-21",
    );
    assert!(f.irregular);
    assert_eq!(f.next[0].fertile, (d("2026-06-27"), d("2026-07-09")));
}

#[test]
fn late_period_reports_days_late_and_reanchors_projections_on_today() {
    // Predicted Jul 16; today Jul 20 with no new period.
    let f = forecast(&input(history("2026-01-01", &[28; 6])), "2026-07-20");
    assert_eq!(f.late_by, Some(4));
    assert_eq!(f.next[0].start, d("2026-07-20"));
    assert_eq!(f.next[0].range, (d("2026-07-20"), d("2026-07-21"))); // never earlier than today
    assert_eq!(f.next[1].start, d("2026-08-17"));
}

#[test]
fn range_never_starts_before_today() {
    let f = forecast(&input(history("2026-01-01", &[28; 6])), "2026-07-16");
    assert_eq!(f.late_by, None);
    assert_eq!(f.next[0].range, (d("2026-07-16"), d("2026-07-17")));
    assert_eq!(f.next[0].wide.0, d("2026-07-16"));
}

#[test]
fn perimenopause_widens_ranges_and_tolerates_skipped_periods() {
    let mut i = input(history("2026-01-01", &[25, 35, 25, 35, 25, 35]));
    i.stages = always(Mode::Perimenopause);
    let f = forecast(&i, "2026-07-01");
    // σ 5.50 × 1.5 = 8.25; k = 3: round(8.25·√3) = 14, under the ±15 cap (period mode caps at 10).
    assert_eq!(f.next[0].range, (d("2026-07-22"), d("2026-08-07")));
    assert_eq!(f.next[2].start, d("2026-09-29"));
    assert_eq!(f.next[2].range, (d("2026-09-15"), d("2026-10-13")));

    let mut i = input(history("2026-01-01", &[28, 70, 28]));
    i.stages = always(Mode::Perimenopause);
    assert!(forecast(&i, "2026-05-01").outliers.is_empty());
    i.stages = vec![];
    assert_eq!(forecast(&i, "2026-05-01").outliers, vec![d("2026-01-29")]);
}

#[test]
fn each_cycle_uses_the_outlier_ceiling_of_the_stage_at_its_start() {
    // Starts Jan 1, Jan 29, Apr 9, May 7, Jul 16. Perimenopause from Apr 1:
    // the 70-day cycle from Jan 29 is an outlier, the one from May 7 is not.
    let mut i = input(history("2026-01-01", &[28, 70, 28, 70]));
    i.stages = vec![Stage {
        since: d("2026-04-01"),
        mode: Mode::Perimenopause,
    }];
    assert_eq!(forecast(&i, "2026-07-20").outliers, vec![d("2026-01-29")]);
}

#[test]
fn current_mode_is_the_latest_stage_started_by_today() {
    let pregnancy = Mode::Pregnancy {
        lmp: d("2026-01-01"),
        due_override: None,
    };
    let mut i = input(history("2025-10-01", &[30, 31, 31]));
    // Unsorted on purpose; the Period stage after the pregnancy is not in effect until Oct 15.
    i.stages = vec![
        Stage {
            since: d("2026-10-15"),
            mode: Mode::Period,
        },
        Stage {
            since: d("2026-01-15"),
            mode: pregnancy.clone(),
        },
    ];
    assert_eq!(i.mode_on(d("2026-01-14")), Mode::Period);
    assert_eq!(i.mode_on(d("2026-10-14")), pregnancy);
    assert!(matches!(
        predict(&i, d("2026-05-01")),
        Prediction::Pregnant { .. }
    ));
    assert!(matches!(predict(&i, d("2026-10-15")), Prediction::Cycle(_)));
}

#[test]
fn pregnancy_pauses_predictions_and_dates_from_lmp_or_override() {
    let mut i = input(history("2026-01-01", &[28, 28]));
    i.stages = always(Mode::Pregnancy {
        lmp: d("2026-03-01"),
        due_override: None,
    });
    assert_eq!(
        predict(&i, d("2026-05-10")),
        Prediction::Pregnant {
            due_date: d("2026-12-06"),
            gestational_age_days: 70
        }
    );
    i.stages = always(Mode::Pregnancy {
        lmp: d("2026-03-01"),
        due_override: Some(d("2026-12-01")),
    });
    assert_eq!(
        predict(&i, d("2026-05-10")),
        Prediction::Pregnant {
            due_date: d("2026-12-01"),
            gestational_age_days: 75
        }
    );
}

/// Six low temps ending on `ovulation`, then three clear highs: detects ovulation on that day.
fn bbt_shift_at(ovulation: &str) -> Vec<BbtReading> {
    let ov = d(ovulation);
    (-5..=3)
        .map(|i| BbtReading {
            date: ov + i.days(),
            celsius: if i <= 0 { 36.4 } else { 36.9 },
            disturbed: false,
        })
        .collect()
}

#[test]
fn current_cycle_ovulation_prefers_bbt_then_lh_then_mucus_then_calendar() {
    // Regular 28s, last start Jun 18; calendar ovulation would be Jul 2, next start Jul 16.
    let mut i = input(history("2026-01-01", &[28; 6]));
    i.fertile_mucus = vec![d("2026-06-25"), d("2026-06-29")];
    let f = forecast(&i, "2026-07-05");
    assert_eq!(
        (f.next[0].ovulation, f.next[0].ovulation_source),
        (d("2026-06-29"), OvulationSource::Mucus)
    );
    assert_eq!(f.next[0].fertile, (d("2026-06-24"), d("2026-06-30")));
    assert_eq!(f.next[0].start, d("2026-07-16")); // mucus does not shift period start

    i.lh_positive = vec![d("2026-06-27")];
    let f = forecast(&i, "2026-07-05");
    assert_eq!(
        (f.next[0].ovulation, f.next[0].ovulation_source),
        (d("2026-06-28"), OvulationSource::Lh)
    );
    assert_eq!(f.next[0].fertile, (d("2026-06-23"), d("2026-06-29")));
    assert_eq!(f.next[0].start, d("2026-07-12")); // LH ovulation + 14-day luteal
    assert_eq!(f.next[1].start, d("2026-08-09"));

    i.bbt = bbt_shift_at("2026-06-30");
    let f = forecast(&i, "2026-07-05");
    assert_eq!(
        (f.next[0].ovulation, f.next[0].ovulation_source),
        (d("2026-06-30"), OvulationSource::Bbt)
    );
    assert_eq!(f.next[1].ovulation_source, OvulationSource::Calendar);
    assert_eq!(f.next[0].start, d("2026-07-14")); // BBT ovulation + 14-day luteal
    assert_eq!(f.next[1].start, d("2026-08-11"));
}

#[test]
fn late_confirmed_ovulation_shifts_next_start_and_prevents_false_late_flag() {
    // Regular 28s, last start Jun 18 (calendar start Jul 16). Late BBT ovulation on Jul 10
    // shifts expected start to Jul 24 with 14-day luteal, so Jul 20 is not late.
    let mut i = input(history("2026-01-01", &[28; 6]));
    i.bbt = bbt_shift_at("2026-07-10");
    let f = forecast(&i, "2026-07-20");
    assert_eq!(f.late_by, None);
    assert_eq!(f.next[0].start, d("2026-07-24"));
    assert_eq!(f.next[1].start, d("2026-08-21"));

    // Past the shifted expected start: reports late_by from ov + luteal and reanchors on today.
    let f_late = forecast(&i, "2026-07-27");
    assert_eq!(f_late.late_by, Some(3));
    assert_eq!(f_late.next[0].start, d("2026-07-27"));
    assert_eq!(f_late.next[0].range.0, d("2026-07-27"));
}

#[test]
fn fertile_mucus_spans_long_patch_ignores_past_cycles_and_helps_irregular_cycles() {
    let mut i = input(history("2026-01-01", &[25, 35, 25, 35, 25, 35])); // last start Jun 30
    i.fertile_mucus = vec![d("2026-06-10")]; // previous cycle -> ignored
    let before = forecast(&i, "2026-07-12");
    assert_eq!(before.next[0].ovulation_source, OvulationSource::Calendar);
    assert!(!before.next[0].precise);

    // 7-day fertile mucus patch in current cycle extends fertile start back to first mucus day.
    i.fertile_mucus.extend([d("2026-07-08"), d("2026-07-15")]);
    let after = forecast(&i, "2026-07-16");
    assert_eq!(after.next[0].ovulation_source, OvulationSource::Mucus);
    assert_eq!(after.next[0].ovulation, d("2026-07-15"));
    assert_eq!(after.next[0].fertile, (d("2026-07-08"), d("2026-07-16")));
    assert!(after.next[0].precise);
}

#[test]
fn lh_tests_from_a_previous_cycle_are_ignored() {
    let mut i = input(history("2026-01-01", &[28; 6]));
    i.lh_positive = vec![d("2026-06-01")];
    assert_eq!(
        forecast(&i, "2026-07-05").next[0].ovulation_source,
        OvulationSource::Calendar
    );
}

#[test]
fn confirmed_ovulation_gives_a_precise_window_even_when_irregular() {
    let mut i = input(history("2026-01-01", &[25, 35, 25, 35, 25, 35])); // last start Jun 30
    i.bbt = bbt_shift_at("2026-07-14");
    let n = forecast(&i, "2026-07-20").next[0].clone();
    assert!(n.precise);
    assert_eq!(n.fertile, (d("2026-07-09"), d("2026-07-15")));
}

#[test]
fn luteal_length_is_learned_from_two_or_more_bbt_confirmed_cycles() {
    // Cycles May 21 -> Jun 18 and Apr 23 -> May 21 ovulate 12 days before the next start.
    let mut i = input(history("2026-01-01", &[28; 6]));
    i.bbt = bbt_shift_at("2026-06-06");
    assert_eq!(forecast(&i, "2026-06-20").luteal_length, 14); // one confirmed cycle is not enough

    i.bbt.extend(bbt_shift_at("2026-05-09"));
    let f = forecast(&i, "2026-06-20");
    assert_eq!(f.luteal_length, 12);
    assert_eq!(f.next[0].ovulation, d("2026-07-04"));

    i.luteal_override = Some(11);
    assert_eq!(forecast(&i, "2026-06-20").luteal_length, 11);
    i.luteal_override = Some(20);
    assert_eq!(forecast(&i, "2026-06-20").luteal_length, 16); // clamped to 10..=16
}

#[test]
fn clinician_prompt_when_3_of_last_4_cycles_are_short_or_long() {
    let prompt = |lengths: &[i64]| {
        forecast(&input(history("2025-01-01", lengths)), "2025-08-01").see_clinician
    };
    assert!(prompt(&[28, 28, 20, 19, 28, 20]));
    assert!(!prompt(&[28, 28, 28, 20, 19, 28]));
    assert!(prompt(&[28, 28, 45, 45, 45]));
    // Outlier cycles are dropped from statistics but still count as a health signal.
    assert!(prompt(&[28, 65, 65, 65]));
}

#[test]
fn clinician_prompt_after_more_than_90_days_without_a_period() {
    let i = input(history("2026-01-01", &[28; 6])); // last start Jun 18
    assert!(!forecast(&i, "2026-09-16").see_clinician); // 90 days
    assert!(forecast(&i, "2026-09-17").see_clinician);
}

#[test]
fn period_length_ignores_implausible_and_ongoing_periods() {
    let mut p = history("2026-01-01", &[28; 4]);
    for (period, len) in p.iter_mut().zip([3, 3, 30, 0]) {
        period.end = Some(period.start + (len - 1).days()); // 30 days and an end before start are both invalid
    }
    p[4].end = None; // ongoing
    assert_eq!(forecast(&input(p.clone()), "2026-05-01").period_length, 3);

    for period in &mut p {
        period.end = None;
    }
    assert_eq!(forecast(&input(p), "2026-05-01").period_length, 5);
}
