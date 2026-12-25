//! Core tracking against Postgres (roadmap Epics 3.1 to 3.4). `#[ignore]`d locally; CI runs them
//! with `--include-ignored` after the migrations.

mod common;

use api::catalog;
use api::crypto::ServerKeys;
use api::db::create_user;
use api::error::ApiError;
use api::write::{Idempotency, Reply};
use api::{cycles, logs, predictions};
use api_types::{
    Cycle, CycleCreate, CyclePatch, DayData, DayLog, DayLogPut, ExcludeReason, Flow, Prediction,
};
use chrono::NaiveDate;
use common::{connect, keys, unique_email};
use cycle_engine::{Input, predict};
use serde::Deserialize;
use std::path::Path;
use tokio_postgres::Client;
use uuid::Uuid;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn status(e: ApiError) -> u16 {
    e.into_problem().status
}

async fn user(client: &Client, keys: &ServerKeys) -> Uuid {
    create_user(client, keys, &unique_email()).await.unwrap()
}

async fn add(
    client: &mut Client,
    keys: &ServerKeys,
    u: Uuid,
    start: &str,
    end: Option<&str>,
) -> Cycle {
    let body = CycleCreate {
        start: d(start),
        end: end.map(d),
    };
    let reply = cycles::create(client, keys, u, None, &body).await.unwrap();
    assert_eq!(reply.status, 201);
    serde_json::from_str(&reply.body.unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn cycles_enforce_date_rules() {
    let (mut c, keys) = (connect().await, keys());
    let u = user(&c, &keys).await;
    add(&mut c, &keys, u, "2026-01-01", Some("2026-01-05")).await;
    // An open period occupies only its start day.
    add(&mut c, &keys, u, "2026-02-01", None).await;
    add(&mut c, &keys, u, "2026-02-02", Some("2026-02-03")).await;

    let cases = [
        ("2026-01-05", Some("2026-01-07"), 409), // shares 01-05
        ("2025-12-30", Some("2026-01-01"), 409),
        ("2026-02-01", None, 409),
        ("2026-03-05", Some("2026-03-04"), 422), // end before start
        ("2099-01-01", None, 422),               // future
    ];
    for (start, end, want) in cases {
        let body = CycleCreate {
            start: d(start),
            end: end.map(d),
        };
        let e = cycles::create(&mut c, &keys, u, None, &body)
            .await
            .unwrap_err();
        assert_eq!(status(e), want, "{start} {end:?}");
    }
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn cycle_patch_and_delete_check_versions_and_owner() {
    let (mut c, keys) = (connect().await, keys());
    let (u, other) = (user(&c, &keys).await, user(&c, &keys).await);
    let cy = add(&mut c, &keys, u, "2026-03-01", None).await;
    let id = Uuid::parse_str(&cy.id).unwrap();

    let exclude = CyclePatch {
        end: Some(Some(d("2026-03-04"))),
        excluded: Some(true),
        exclude_reason: Some(Some(ExcludeReason::Illness)),
        ..Default::default()
    };
    let r = cycles::patch(&mut c, &keys, u, id, 1, None, &exclude)
        .await
        .unwrap();
    let patched: Cycle = serde_json::from_str(r.body.as_deref().unwrap()).unwrap();
    assert_eq!((patched.version, r.etag), (2, Some(2)));
    assert_eq!(patched.end, Some(d("2026-03-04")));
    assert_eq!(patched.exclude_reason, Some(ExcludeReason::Illness));

    // Stale version.
    let e = cycles::patch(&mut c, &keys, u, id, 1, None, &exclude)
        .await
        .unwrap_err();
    assert_eq!(status(e), 412);
    // Another user cannot see it (RLS).
    let e = cycles::patch(&mut c, &keys, other, id, 2, None, &exclude)
        .await
        .unwrap_err();
    assert_eq!(status(e), 404);

    // Including it again drops the reason.
    let include = CyclePatch {
        excluded: Some(false),
        ..Default::default()
    };
    let r = cycles::patch(&mut c, &keys, u, id, 2, None, &include)
        .await
        .unwrap();
    let back: Cycle = serde_json::from_str(r.body.as_deref().unwrap()).unwrap();
    assert_eq!((back.excluded, back.exclude_reason), (false, None));

    assert_eq!(
        cycles::delete(&mut c, &keys, u, id, 3, None)
            .await
            .unwrap()
            .status,
        204
    );
    assert!(
        cycles::list(&mut c, u, None, None)
            .await
            .unwrap()
            .items
            .is_empty()
    );
    let e = cycles::delete(&mut c, &keys, u, id, 4, None)
        .await
        .unwrap_err();
    assert_eq!(status(e), 404);
    // The deleted period no longer blocks its dates.
    add(&mut c, &keys, u, "2026-03-02", None).await;
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn cycles_list_pages_newest_first() {
    let (mut c, keys) = (connect().await, keys());
    let u = user(&c, &keys).await;
    for m in 1..=5 {
        add(&mut c, &keys, u, &format!("2026-0{m}-10"), None).await;
    }
    let p1 = cycles::list(&mut c, u, None, Some(2)).await.unwrap();
    let p2 = cycles::list(&mut c, u, p1.next.as_deref(), Some(2))
        .await
        .unwrap();
    let p3 = cycles::list(&mut c, u, p2.next.as_deref(), Some(2))
        .await
        .unwrap();
    let starts: Vec<_> = [p1.items, p2.items, p3.items.clone()]
        .concat()
        .iter()
        .map(|c| c.start.to_string())
        .collect();
    assert_eq!(
        starts,
        [
            "2026-05-10",
            "2026-04-10",
            "2026-03-10",
            "2026-02-10",
            "2026-01-10"
        ]
    );
    assert_eq!(p3.next, None);
    let e = cycles::list(&mut c, u, Some("junk"), None)
        .await
        .unwrap_err();
    assert_eq!(status(e), 400);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn idempotency_key_replays_and_rejects_reuse() {
    let (mut c, keys) = (connect().await, keys());
    let u = user(&c, &keys).await;
    let body = CycleCreate {
        start: d("2026-04-01"),
        end: None,
    };
    let bytes = serde_json::to_vec(&body).unwrap();
    let idem = Idempotency::new("retry-1", "POST", "/v1/cycles", &bytes).unwrap();
    let first = cycles::create(&mut c, &keys, u, Some(&idem), &body)
        .await
        .unwrap();
    let again = cycles::create(&mut c, &keys, u, Some(&idem), &body)
        .await
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(
        cycles::list(&mut c, u, None, None)
            .await
            .unwrap()
            .items
            .len(),
        1
    );

    let other = Idempotency::new("retry-1", "POST", "/v1/cycles", b"{}").unwrap();
    let e = cycles::create(&mut c, &keys, u, Some(&other), &body)
        .await
        .unwrap_err();
    assert_eq!(status(e), 422);

    // A failed write stores nothing: the same key works once the request is valid.
    let future = CycleCreate {
        start: d("2099-01-01"),
        end: None,
    };
    let fb = serde_json::to_vec(&future).unwrap();
    let fk = Idempotency::new("retry-2", "POST", "/v1/cycles", &fb).unwrap();
    assert!(
        cycles::create(&mut c, &keys, u, Some(&fk), &future)
            .await
            .is_err()
    );
    assert!(
        cycles::create(&mut c, &keys, u, Some(&fk), &future)
            .await
            .is_err()
    );
}

fn log_reply(r: &Reply) -> DayLog {
    serde_json::from_str(r.body.as_deref().unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn day_logs_round_trip_encrypted_with_conflicts() {
    let (mut c, keys) = (connect().await, keys());
    let u = user(&c, &keys).await;
    let day = d("2026-05-02");
    let put = DayLogPut {
        flow: Some(Flow::Medium),
        data: DayData {
            symptoms: vec!["cramps".into()],
            note: Some("secret-note-marker".into()),
            ..Default::default()
        },
    };
    let r = logs::put(&mut c, &keys, u, day, 0, None, &put)
        .await
        .unwrap();
    assert_eq!((r.status, r.etag), (201, Some(1)));
    assert_eq!(log_reply(&r).data, put.data);

    // The note is sealed at rest.
    let raw = c
        .query_one(
            "select data_enc from day_logs where user_id = $1 and date = $2",
            &[&u, &day],
        )
        .await
        .unwrap();
    let sealed: Vec<u8> = raw.get(0);
    assert!(!String::from_utf8_lossy(&sealed).contains("secret-note-marker"));

    // A second device still thinks there is no log: 409 with the server copy.
    let r = logs::put(&mut c, &keys, u, day, 0, None, &DayLogPut::default())
        .await
        .unwrap();
    assert_eq!(r.status, 409);
    assert!(r.body.as_deref().unwrap().contains("secret-note-marker"));

    let r = logs::put(&mut c, &keys, u, day, 1, None, &DayLogPut::default())
        .await
        .unwrap();
    assert_eq!((r.status, log_reply(&r).version), (200, 2));

    let e = logs::put(&mut c, &keys, u, d("2099-01-01"), 0, None, &put)
        .await
        .unwrap_err();
    assert_eq!(status(e), 422);

    let range = logs::range(&mut c, &keys, u, d("2026-05-01"), d("2026-05-31"))
        .await
        .unwrap();
    assert_eq!(range.len(), 1);
    let e = logs::range(&mut c, &keys, u, d("2026-05-31"), d("2026-05-01"))
        .await
        .unwrap_err();
    assert_eq!(status(e), 400);

    assert_eq!(
        logs::delete(&mut c, &keys, u, day, 2, None)
            .await
            .unwrap()
            .status,
        204
    );
    assert!(
        logs::range(&mut c, &keys, u, day, day)
            .await
            .unwrap()
            .is_empty()
    );
    // Logging the day again starts from "no log" and continues the version.
    let r = logs::put(&mut c, &keys, u, day, 0, None, &put)
        .await
        .unwrap();
    assert_eq!((r.status, log_reply(&r).version), (201, 4));
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn catalog_has_70_plus_entries_and_answers_not_modified() {
    let c = connect().await;
    let cat = catalog::symptoms(&c, None).await.unwrap().unwrap();
    assert!(cat.items.len() >= 70, "{}", cat.items.len());
    assert!(
        catalog::symptoms(&c, Some(cat.version))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        catalog::symptoms(&c, Some(cat.version - 1))
            .await
            .unwrap()
            .is_some()
    );
}

#[derive(Deserialize)]
struct Fixture {
    today: NaiveDate,
    input: Input,
    expected: Prediction,
}

/// Epic 3.4: rows written through the API give the engine the fixture input, so the API's
/// prediction equals a direct engine call (spec §6.7).
#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn predictions_match_the_golden_fixtures() {
    let (mut c, keys) = (connect().await, keys());
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/cycle-engine/fixtures");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let f: Fixture = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let u = user(&c, &keys).await;
        for p in &f.input.periods {
            let cy = add(
                &mut c,
                &keys,
                u,
                &p.start.to_string(),
                p.end.map(|e| e.to_string()).as_deref(),
            )
            .await;
            if p.excluded || p.keep_outlier {
                let patch = CyclePatch {
                    excluded: Some(p.excluded),
                    keep_outlier: Some(p.keep_outlier),
                    ..Default::default()
                };
                let id = Uuid::parse_str(&cy.id).unwrap();
                cycles::patch(&mut c, &keys, u, id, 1, None, &patch)
                    .await
                    .unwrap();
            }
        }
        for b in &f.input.bbt {
            let put = api_types::BbtLogPut {
                celsius: b.celsius,
                time: None,
                disturbed: b.disturbed,
            };
            api::bbt::put(&mut c, &keys, u, b.date, 0, None, &put)
                .await
                .unwrap();
        }
        for &lh_date in &f.input.lh_positive {
            let put = api_types::TestLogPut {
                kind: api_types::TestType::Lh,
                result: api_types::TestResult::Positive,
            };
            api::fertility_tests::put(&mut c, &keys, u, lh_date, 0, None, &put)
                .await
                .unwrap();
        }
        let mut active_preg: Option<api_types::Pregnancy> = None;
        for st in &f.input.stages {
            match &st.mode {
                &cycle_engine::Mode::Pregnancy { lmp, due_override } => {
                    let r = api::pregnancy::create(
                        &mut c,
                        &keys,
                        u,
                        None,
                        &api_types::PregnancyCreate {
                            lmp_date: lmp,
                            due_override,
                            started_on: Some(st.since),
                        },
                    )
                    .await
                    .unwrap();
                    active_preg = Some(serde_json::from_str(r.body.as_deref().unwrap()).unwrap());
                }
                mode => {
                    let api_mode = match mode {
                        cycle_engine::Mode::Period => api_types::LifeStage::Period,
                        cycle_engine::Mode::TryingToConceive => api_types::LifeStage::Ttc,
                        cycle_engine::Mode::Perimenopause => api_types::LifeStage::Perimenopause,
                        cycle_engine::Mode::Pregnancy { .. } => unreachable!(),
                    };
                    if let Some(p) = active_preg.take() {
                        let id = Uuid::parse_str(&p.id).unwrap();
                        api::pregnancy::patch(
                            &mut c,
                            &keys,
                            u,
                            id,
                            p.version,
                            None,
                            &api_types::PregnancyPatch {
                                outcome: Some(api_types::PregnancyOutcome::Birth),
                                ended_on: Some(st.since),
                                next_mode: Some(api_mode),
                                exclude_affected_cycle: Some(false),
                                ..Default::default()
                            },
                        )
                        .await
                        .unwrap();
                    } else {
                        api::life_stages::create(
                            &mut c,
                            &keys,
                            u,
                            None,
                            &api_types::LifeStageCreate {
                                mode: api_mode,
                                started_on: Some(st.since),
                            },
                        )
                        .await
                        .unwrap();
                    }
                }
            }
        }
        let tx = api::db::as_user(&mut c, u).await.unwrap();
        let (dek, _) = api::write::read_context(&tx, &keys, u).await.unwrap();
        let input = predictions::input(&tx, &dek, u).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(input.periods, f.input.periods, "{}", path.display());
        assert_eq!(input.bbt, f.input.bbt, "{}", path.display());
        assert_eq!(input.lh_positive, f.input.lh_positive, "{}", path.display());
        assert_eq!(input.stages, f.input.stages, "{}", path.display());
        assert_eq!(predict(&input, f.today), f.expected, "{}", path.display());
        checked += 1;
    }
    assert!(checked >= 5);
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn bbt_tests_luteal_and_snapshot_round_trip() {
    let (mut c, keys) = (connect().await, keys());
    let u = user(&c, &keys).await;
    let day = d("2026-06-10");

    // BBT put, range, encrypted at rest, update, and snapshot.
    let bbt_put = api_types::BbtLogPut {
        celsius: 36.72,
        time: Some("06:40".into()),
        disturbed: false,
    };
    let r = api::bbt::put(&mut c, &keys, u, day, 0, None, &bbt_put)
        .await
        .unwrap();
    assert_eq!((r.status, r.etag), (201, Some(1)));
    let list = api::bbt::range(&mut c, &keys, u, d("2026-06-01"), d("2026-06-30"))
        .await
        .unwrap();
    assert_eq!(list.len(), 1);
    assert!((list[0].celsius - 36.72).abs() < 1e-9);
    assert_eq!(list[0].time.as_deref(), Some("06:40"));

    // LH and pregnancy tests on the same day do not collide.
    let lh_put = api_types::TestLogPut {
        kind: api_types::TestType::Lh,
        result: api_types::TestResult::Peak,
    };
    let preg_put = api_types::TestLogPut {
        kind: api_types::TestType::Pregnancy,
        result: api_types::TestResult::Negative,
    };
    assert_eq!(
        api::fertility_tests::put(&mut c, &keys, u, day, 0, None, &lh_put)
            .await
            .unwrap()
            .status,
        201
    );
    assert_eq!(
        api::fertility_tests::put(&mut c, &keys, u, day, 0, None, &preg_put)
            .await
            .unwrap()
            .status,
        201
    );
    let tests = api::fertility_tests::range(&mut c, &keys, u, day, day)
        .await
        .unwrap();
    assert_eq!(tests.len(), 2);

    // Luteal override on /me: set to 12, then clear to null.
    let (_, v) = api::me::get(&mut c, &keys, u).await.unwrap();
    let (me, v) = api::me::patch(
        &mut c,
        &keys,
        u,
        v,
        &api_types::MePatch {
            luteal_length: Some(Some(12)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(me.luteal_length, Some(12));
    let (me, _) = api::me::patch(
        &mut c,
        &keys,
        u,
        v,
        &api_types::MePatch {
            luteal_length: Some(None),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(me.luteal_length, None);

    // Full snapshot includes BBT and tests; delta snapshot includes tombstones after delete.
    let snap = api::snapshot::get(&mut c, &keys, u, 0).await.unwrap();
    assert_eq!(snap.bbt.len(), 1);
    assert_eq!(snap.tests.len(), 2);

    assert_eq!(
        api::bbt::delete(&mut c, &keys, u, day, 1, None)
            .await
            .unwrap()
            .status,
        204
    );
    assert_eq!(
        api::fertility_tests::delete(&mut c, &keys, u, day, api_types::TestType::Lh, 1, None)
            .await
            .unwrap()
            .status,
        204
    );
    let delta = api::snapshot::get(&mut c, &keys, u, snap.rev)
        .await
        .unwrap();
    assert_eq!(delta.deleted_bbt, vec![day]);
    assert_eq!(
        delta.deleted_tests,
        vec![api_types::DeletedTest {
            date: day,
            kind: api_types::TestType::Lh,
        }]
    );
}

#[tokio::test]
#[ignore = "needs DATABASE_URL"]
async fn life_stages_and_pregnancy_transitions() {
    let (mut c, keys) = (connect().await, keys());
    let u = user(&c, &keys).await;

    // Seed one cycle so ending a pregnancy has an affected cycle to exclude.
    let cy = add(&mut c, &keys, u, "2026-01-01", Some("2026-01-05")).await;
    assert!(!cy.excluded);

    // Switch to TTC, then start pregnancy.
    let r = api::life_stages::create(
        &mut c,
        &keys,
        u,
        None,
        &api_types::LifeStageCreate {
            mode: api_types::LifeStage::Ttc,
            started_on: Some(d("2026-01-10")),
        },
    )
    .await
    .unwrap();
    assert_eq!(r.status, 201);

    // Cannot enter pregnancy through /life-stages directly.
    let e = api::life_stages::create(
        &mut c,
        &keys,
        u,
        None,
        &api_types::LifeStageCreate {
            mode: api_types::LifeStage::Pregnancy,
            started_on: Some(d("2026-02-01")),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(e), 422);

    let r = api::pregnancy::create(
        &mut c,
        &keys,
        u,
        None,
        &api_types::PregnancyCreate {
            lmp_date: d("2026-01-01"),
            due_override: None,
            started_on: Some(d("2026-02-01")),
        },
    )
    .await
    .unwrap();
    assert_eq!(r.status, 201);
    let preg: api_types::Pregnancy = serde_json::from_str(r.body.as_deref().unwrap()).unwrap();
    assert_eq!(preg.due_date, d("2026-10-08"));

    // Switching life stage while pregnancy is ongoing is blocked (409).
    let e = api::life_stages::create(
        &mut c,
        &keys,
        u,
        None,
        &api_types::LifeStageCreate {
            mode: api_types::LifeStage::Period,
            started_on: Some(d("2026-03-01")),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(e), 409);

    // Predictions are paused during pregnancy.
    let pred = predictions::get(&mut c, &keys, u).await.unwrap();
    assert!(matches!(pred, Prediction::Pregnant { .. }));

    // Ending pregnancy with birth transitions back to period and excludes the affected cycle.
    let preg_id = Uuid::parse_str(&preg.id).unwrap();
    let r = api::pregnancy::patch(
        &mut c,
        &keys,
        u,
        preg_id,
        preg.version,
        None,
        &api_types::PregnancyPatch {
            outcome: Some(api_types::PregnancyOutcome::Birth),
            ended_on: Some(d("2026-10-05")),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(r.status, 200);

    let stages = api::life_stages::list(&mut c, u).await.unwrap();
    assert_eq!(stages.len(), 3);
    assert_eq!(stages[2].mode, api_types::LifeStage::Period);

    let snap = api::snapshot::get(&mut c, &keys, u, 0).await.unwrap();
    assert_eq!(snap.life_stages.len(), 3);
    assert_eq!(snap.pregnancies.len(), 1);
    assert!(snap.cycles[0].excluded);
    assert_eq!(
        snap.cycles[0].exclude_reason,
        Some(api_types::ExcludeReason::Postpartum)
    );
}
