mod common;

use api::{backup, db::create_user, me, snapshot};
use api_types::TrackingBackup;
use common::{connect, keys, unique_email};
use serde_json::json;

fn sample() -> TrackingBackup {
    serde_json::from_value(json!({
        "created_at":"2025-01-01T00:00:00Z","units":{"temperature":"f"},"typical_cycle_length":29,
        "cycles":[{"id":"import","start":"2024-01-01","end":"2024-01-04","excluded":false,"keep_outlier":false,"version":1}],
        "logs":[{"date":"2024-01-02","note":"sample","flow":"heavy","version":1}],
        "bbt":[{"date":"2024-01-02","celsius":36.5,"time":"06:30","disturbed":true,"version":1}],
        "tests":[{"date":"2024-01-02","type":"lh","result":"peak","version":1}],
        "life_stages":[{"id":"local","mode":"pregnancy","started_on":"2024-02-01","ended_on":"2024-03-01","version":1}],
        "pregnancies":[{"id":"old","life_stage_id":"local","lmp_date":"2024-01-01","due_date":"2024-10-07","outcome":"ended","ended_on":"2024-03-01","version":1}]
    })).unwrap()
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn replaces_history_with_fresh_ids_encrypted_fields_and_sync_tombstones() {
    let (mut c, keys) = (connect().await, keys());
    let user = create_user(&c, &keys, &unique_email()).await.unwrap();
    backup::replace(&mut c, &keys, user, None, sample())
        .await
        .unwrap();
    let first = snapshot::get(&mut c, &keys, user, 0).await.unwrap();
    assert_eq!(first.cycles.len(), 1);
    assert_eq!(first.logs[0].data.note.as_deref(), Some("sample"));
    assert_eq!(first.bbt, sample().bbt);
    assert_eq!(first.tests, sample().tests);
    assert_eq!(
        first.pregnancies[0].life_stage_id.as_ref(),
        Some(&first.life_stages[0].id)
    );
    assert_eq!(
        me::get(&mut c, &keys, user)
            .await
            .unwrap()
            .0
            .typical_cycle_length,
        Some(29)
    );

    let mut invalid = sample();
    invalid.cycles.push(invalid.cycles[0].clone());
    assert!(
        backup::replace(&mut c, &keys, user, None, invalid)
            .await
            .is_err()
    );
    assert_eq!(snapshot::get(&mut c, &keys, user, 0).await.unwrap(), first);

    let mut next = sample();
    next.pregnancies.clear();
    next.life_stages.clear();
    next.tests.clear();
    next.logs[0].data.note = Some("changed".into());
    backup::replace(&mut c, &keys, user, None, next)
        .await
        .unwrap();
    let delta = snapshot::get(&mut c, &keys, user, first.rev).await.unwrap();
    assert_eq!(delta.deleted_cycles, [first.cycles[0].id.clone()]);
    assert_eq!(delta.deleted_tests.len(), 1);
    assert_eq!(delta.deleted_pregnancies.len(), 1);
    assert_eq!(delta.deleted_life_stages.len(), 1);
    assert_eq!(delta.logs[0].data.note.as_deref(), Some("changed"));
    assert!(delta.logs[0].version > first.logs[0].version);
}
