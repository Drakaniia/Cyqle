//! §6.7 property checks as deterministic sweeps over generated histories.
use chrono::{Duration, NaiveDate};
use cycle_engine::*;

/// Tiny deterministic generator so failures reproduce exactly.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        lo + ((self.0 >> 33) as i64).rem_euclid(hi - lo + 1)
    }
}

fn history(lengths: &[i64]) -> Vec<Period> {
    let mut start: NaiveDate = "2024-01-01".parse().unwrap();
    let mut out = vec![Period {
        start,
        end: Some(start + Duration::days(4)),
        excluded: false,
        keep_outlier: false,
    }];
    for &len in lengths {
        start += Duration::days(len);
        out.push(Period {
            start,
            end: Some(start + Duration::days(4)),
            excluded: false,
            keep_outlier: false,
        });
    }
    out
}

fn forecast(periods: Vec<Period>, mode: Mode, today: NaiveDate) -> Forecast {
    let input = Input {
        periods,
        bbt: vec![],
        lh_positive: vec![],
        stages: vec![Stage {
            since: NaiveDate::MIN,
            mode,
        }],
        luteal_override: None,
        typical_length: None,
    };
    match predict(&input, today) {
        Prediction::Cycle(f) => f,
        other => panic!("expected forecast, got {other:?}"),
    }
}

fn cases() -> impl Iterator<Item = (Vec<i64>, i64)> {
    let mut rng = Lcg(42);
    (0..500).map(move |_| {
        let n = rng.next(0, 15);
        ((0..n).map(|_| rng.next(15, 70)).collect(), rng.next(0, 120))
    })
}

#[test]
fn ranges_contain_the_start_nest_and_widen_with_each_projection() {
    for (lengths, offset) in cases() {
        for mode in [Mode::Period, Mode::Perimenopause] {
            let p = history(&lengths);
            let today = p.last().unwrap().start + Duration::days(offset);
            let f = forecast(p, mode, today);
            let width = |r: (NaiveDate, NaiveDate)| (r.1 - r.0).num_days();
            for (k, n) in f.next.iter().enumerate() {
                assert!(
                    n.range.0 >= today && n.range.0 <= n.start && n.start <= n.range.1,
                    "{lengths:?} k={k}"
                );
                assert!(
                    n.wide.0 <= n.range.0 && n.range.1 <= n.wide.1,
                    "{lengths:?} k={k}"
                );
                assert!(
                    n.fertile.0 <= n.ovulation && n.ovulation < n.fertile.1,
                    "{lengths:?} k={k}"
                );
                if k > 0 {
                    assert!(
                        width(n.range) >= width(f.next[k - 1].range),
                        "{lengths:?} k={k}"
                    );
                    assert!(n.start > f.next[k - 1].start, "{lengths:?} k={k}");
                }
            }
        }
    }
}

#[test]
fn an_excluded_cycle_never_affects_statistics() {
    for (lengths, _) in cases().filter(|(l, _)| l.len() >= 3) {
        let mid = lengths.len() / 2;
        let mut altered = lengths.clone();
        altered[mid] += 7;
        let mut a = history(&lengths);
        let mut b = history(&altered);
        a[mid].excluded = true;
        b[mid].excluded = true;
        let fa = forecast(a, Mode::Period, "2030-01-01".parse().unwrap());
        let fb = forecast(b, Mode::Period, "2030-01-01".parse().unwrap());
        assert_eq!(
            (fa.mean_length, fa.sigma, fa.confidence, fa.irregular),
            (fb.mean_length, fb.sigma, fb.confidence, fb.irregular)
        );
    }
}

#[test]
fn period_order_does_not_matter() {
    for (lengths, offset) in cases() {
        let p = history(&lengths);
        let today = p.last().unwrap().start + Duration::days(offset);
        let mut shuffled = p.clone();
        shuffled.reverse();
        assert_eq!(
            forecast(p, Mode::Period, today),
            forecast(shuffled, Mode::Period, today)
        );
    }
}
