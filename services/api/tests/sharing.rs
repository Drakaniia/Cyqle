//! Partner sharing flows against Postgres (roadmap Epic 6.1, spec §3.11).
//! `#[ignore]`d locally; CI runs them with `--include-ignored` after migrations.

mod common;

use api::crypto::random_uuid;
use api::error::ApiError;
use api::{bbt, cycles, db, logs, sharing};
use api_types::{
    BbtLogPut, CycleCreate, DayData, DayLogPut, Flow, ShareGrantPatch, ShareInviteCreate,
    ShareRedeemRequest, ShareScope,
};
use chrono::NaiveDate;
use common::{connect, keys};
use uuid::Uuid;

fn email(prefix: &str) -> String {
    format!("{prefix}-{}@example.com", random_uuid().unwrap())
}

fn status(e: ApiError) -> u16 {
    match e {
        ApiError::Client(p) => p.status,
        ApiError::Internal(msg) => panic!("internal error: {msg}"),
    }
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn invite_redeem_scope_enforcement_and_instant_revoke() {
    let (mut client, keys) = (connect().await, keys());
    let owner = db::create_user(&client, &keys, &email("owner"))
        .await
        .unwrap();
    let partner = db::create_user(&client, &keys, &email("partner"))
        .await
        .unwrap();

    // Seed owner with a period, sensitive day log, and BBT reading.
    let d1 = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    let d1_end = NaiveDate::from_ymd_opt(2026, 10, 5).unwrap();
    cycles::create(
        &mut client,
        &keys,
        owner,
        None,
        &CycleCreate {
            start: d1,
            end: Some(d1_end),
        },
    )
    .await
    .unwrap();
    logs::put(
        &mut client,
        &keys,
        owner,
        d1,
        0,
        None,
        &DayLogPut {
            flow: Some(Flow::Heavy),
            data: DayData {
                symptoms: vec!["cramps".into(), "anxious".into()],
                tags: vec!["private_tag".into()],
                note: Some("private secret note".into()),
                ..Default::default()
            },
        },
    )
    .await
    .unwrap();
    bbt::put(
        &mut client,
        &keys,
        owner,
        d1,
        0,
        None,
        &BbtLogPut {
            celsius: 36.75,
            time: Some("07:00".into()),
            disturbed: false,
        },
    )
    .await
    .unwrap();

    // Owner creates invite without fertile_window.
    let invite = sharing::create_invite(
        &mut client,
        &keys,
        owner,
        &ShareInviteCreate {
            scopes: vec![ShareScope::PeriodDates, ShareScope::Predictions],
        },
    )
    .await
    .unwrap();
    assert!(invite.invite_url.starts_with("cyqle://invite/"));

    // Owner cannot redeem own invite.
    let err = sharing::redeem_invite(
        &mut client,
        &keys,
        owner,
        &ShareRedeemRequest {
            token: invite.token.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 400);

    // Partner redeems invite using deep link URL.
    let grant = sharing::redeem_invite(
        &mut client,
        &keys,
        partner,
        &ShareRedeemRequest {
            token: invite.invite_url.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(grant.owner_id, owner.to_string());
    assert_eq!(grant.partner_id, partner.to_string());

    // Single-use: second redeem fails with 404.
    let err = sharing::redeem_invite(
        &mut client,
        &keys,
        partner,
        &ShareRedeemRequest {
            token: invite.token.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 404);

    // Summary respects scopes and never leaks private fields.
    let summary = sharing::partner_summary(&mut client, &keys, partner, owner)
        .await
        .unwrap();
    assert!(summary.periods.is_some());
    assert!(summary.next_period.is_some());
    assert!(summary.fertile_window.is_none());
    let serialized = serde_json::to_string(&summary).unwrap();
    for secret in ["cramps", "anxious", "private secret note", "36.75", "heavy"] {
        assert!(!serialized.contains(secret), "leaked {secret}");
    }

    // Owner enables fertile_window.
    let grant_id = Uuid::parse_str(&grant.id).unwrap();
    let updated = sharing::patch_grant(
        &mut client,
        owner,
        grant_id,
        &ShareGrantPatch {
            scopes: vec![
                ShareScope::PeriodDates,
                ShareScope::Predictions,
                ShareScope::FertileWindow,
            ],
        },
    )
    .await
    .unwrap();
    assert!(updated.scopes.contains(&ShareScope::FertileWindow));

    let summary_with_fertile = sharing::partner_summary(&mut client, &keys, partner, owner)
        .await
        .unwrap();
    assert!(summary_with_fertile.fertile_window.is_some());

    // Owner revokes -> instant 404 on next partner request.
    sharing::revoke_grant(&mut client, owner, grant_id)
        .await
        .unwrap();
    let err = sharing::partner_summary(&mut client, &keys, partner, owner)
        .await
        .unwrap_err();
    assert_eq!(status(err), 404);
}
