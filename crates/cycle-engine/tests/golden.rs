//! Shared golden set (spec §6.7): `fixtures/*.json` hold `{ today, input, expected }`.
//! App and API tests load the same files and must get the same `expected` from their own path.
//! Regenerate after an intended engine change: `UPDATE_GOLDEN=1 cargo test -p cycle-engine --features serde --test golden`,
//! then review the diff.

use chrono::NaiveDate;
use cycle_engine::{Input, Prediction, predict};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Serialize, Deserialize)]
struct Fixture {
    today: NaiveDate,
    input: Input,
    expected: Option<Prediction>,
}

#[test]
fn golden_fixtures_match_the_engine() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut count = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let mut f: Fixture = serde_json::from_str(&fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let actual = predict(&f.input, f.today);
        if update {
            f.expected = Some(actual);
            fs::write(&path, serde_json::to_string_pretty(&f).unwrap() + "\n").unwrap();
        } else {
            assert_eq!(f.expected, Some(actual), "{}", path.display());
        }
        count += 1;
    }
    assert!(count >= 5, "expected the 5 §6.7 fixtures, found {count}");
}
