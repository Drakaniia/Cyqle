//! `GET /v1/snapshot` and the typical cycle length against Postgres (roadmap Epics 3.5, 3.6).
//! `#[ignore]`d locally; CI runs them with `--include-ignored` after the migrations.

mod common;

use api::db::create_user;
use api::error::ApiError;
use api::{cycles, logs, me, predictions, snapshot};
use api_types::{Cycle, CycleCreate, DayLogPut, Flow, MePatch, Prediction};
use chrono::{Duration, NaiveDate};
use common::{connect, keys, unique_email};

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn status(e: ApiError) -> u16 {
    e.into_problem().status
}

fn flow(f: Flow) -> DayLogPut {
    DayLogPut {
        flow: Some(f),
        ..DayLogPut::default()
    }
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn snapshot_reads_full_then_deltas_with_tombstones() {
    let (mut c, keys) = (connect().await, keys());
    let u = create_user(&c, &keys, &unique_email()).await.unwrap();

    let empty = snapshot::get(&mut c, &keys, u, 0).await.unwrap();
    assert!(empty.cycles.is_empty() && empty.logs.is_empty() && !empty.more);
    assert_eq!(empty.rev, 0);

    let mut ids = Vec::new();
    for start in ["2026-01-01", "2026-01-30"] {
        let body = CycleCreate {
            start: d(start),
            end: None,
        };
        let reply = cycles::create(&mut c, &keys, u, None, &body).await.unwrap();
        ids.push(
            serde_json::from_str::<Cycle>(&reply.body.unwrap())
                .unwrap()
                .id,
        );
    }
    let day = d("2026-01-02");
    logs::put(&mut c, &keys, u, day, 0, None, &flow(Flow::Heavy))
        .await
        .unwrap();

    let full = snapshot::get(&mut c, &keys, u, 0).await.unwrap();
    assert_eq!(full.cycles.len(), 2);
    assert_eq!(full.logs.len(), 1);
    assert_eq!(full.logs[0].flow, Some(Flow::Heavy));
    assert!(!full.more);

    // A delta carries only what changed, deletions as tombstones.
    let first: uuid::Uuid = ids[0].parse().unwrap();
    cycles::delete(&mut c, &keys, u, first, 1, None)
        .await
        .unwrap();
    logs::delete(&mut c, &keys, u, day, 1, None).await.unwrap();
    let delta = snapshot::get(&mut c, &keys, u, full.rev).await.unwrap();
    assert!(delta.cycles.is_empty() && delta.logs.is_empty());
    assert_eq!(delta.deleted_cycles, [ids[0].clone()]);
    assert_eq!(delta.deleted_logs, [day]);
    assert!(delta.rev > full.rev);

    // A full read leaves tombstones out; nothing new means an empty delta at the same rev.
    let again = snapshot::get(&mut c, &keys, u, 0).await.unwrap();
    assert_eq!(again.cycles.len(), 1);
    assert!(again.deleted_cycles.is_empty() && again.deleted_logs.is_empty());
    let none = snapshot::get(&mut c, &keys, u, delta.rev).await.unwrap();
    assert_eq!(
        none,
        api_types::Snapshot {
            rev: delta.rev,
            ..Default::default()
        }
    );

    assert_eq!(
        status(snapshot::get(&mut c, &keys, u, -1).await.unwrap_err()),
        400
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn snapshot_pages_by_rev() {
    let (mut c, keys) = (connect().await, keys());
    let u = create_user(&c, &keys, &unique_email()).await.unwrap();
    let total = snapshot::PAGE + 5;
    for i in 0..total {
        let day = d("2025-01-01") + Duration::days(i64::try_from(i).unwrap());
        logs::put(&mut c, &keys, u, day, 0, None, &flow(Flow::Light))
            .await
            .unwrap();
    }
    let page = snapshot::get(&mut c, &keys, u, 0).await.unwrap();
    assert_eq!(page.logs.len(), snapshot::PAGE);
    assert!(page.more);
    let rest = snapshot::get(&mut c, &keys, u, page.rev).await.unwrap();
    assert_eq!(rest.logs.len(), 5);
    assert!(!rest.more);
    assert_eq!(
        rest.logs.last().unwrap().date,
        d("2025-01-01") + Duration::days(104)
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn typical_cycle_length_reaches_predictions() {
    let (mut c, keys) = (connect().await, keys());
    let u = create_user(&c, &keys, &unique_email()).await.unwrap();
    let body = CycleCreate {
        start: d("2026-03-01"),
        end: None,
    };
    cycles::create(&mut c, &keys, u, None, &body).await.unwrap();

    let (_, v) = me::get(&mut c, &keys, u).await.unwrap();
    let bad = MePatch {
        typical_cycle_length: Some(Some(5)),
        ..MePatch::default()
    };
    assert_eq!(
        status(me::patch(&mut c, &keys, u, v, &bad).await.unwrap_err()),
        400
    );
    let patch = MePatch {
        typical_cycle_length: Some(Some(32)),
        ..MePatch::default()
    };
    let (me, _) = me::patch(&mut c, &keys, u, v, &patch).await.unwrap();
    assert_eq!(me.typical_cycle_length, Some(32));

    let Prediction::Cycle(f) = predictions::get(&mut c, &keys, u).await.unwrap() else {
        panic!("expected a cycle forecast");
    };
    assert!((f.mean_length - 32.0).abs() < 1e-9);
}
