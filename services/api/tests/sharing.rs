//! Partner sharing flows against Postgres (roadmap Epic 6.1, spec §3.11).
//! `#[ignore]`d locally; CI runs them with `--include-ignored` after migrations.

mod common;

use api::crypto::random_uuid;
use api::error::ApiError;
use api::{bbt, cycles, db, logs, me, pregnancy, sharing};
use api_types::{
    Avatar, BbtLogPut, CycleCreate, DayData, DayLogPut, Flow, MePatch, PregnancyCreate, Profile,
    ShareAction, ShareGrantPatch, ShareInviteCreate, ShareRedeemRequest, ShareScope,
};
use common::{connect, keys};
use jiff::civil::Date;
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
    let d1 = Date::new(2026, 10, 1).unwrap();
    let d1_end = Date::new(2026, 10, 5).unwrap();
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
        &keys,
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

#[tokio::test]
#[ignore = "needs Postgres"]
async fn edit_permissions_undo_check_ins_pregnancy_and_partner_identity() {
    let (mut client, keys) = (connect().await, keys());
    let owner = db::create_user(&client, &keys, &email("owner2"))
        .await
        .unwrap();
    let partner = db::create_user(&client, &keys, &email("partner2"))
        .await
        .unwrap();

    // Set profiles with private birth dates for both accounts.
    let (_, ov) = me::get(&mut client, &keys, owner).await.unwrap();
    me::patch(
        &mut client,
        &keys,
        owner,
        ov,
        &MePatch {
            profile: Some(Profile {
                display_name: Some("Maya".into()),
                birth_date: Some(Date::new(1995, 4, 12).unwrap()),
                avatar: Avatar::Rose,
                photo: None,
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let (_, pv) = me::get(&mut client, &keys, partner).await.unwrap();
    me::patch(
        &mut client,
        &keys,
        partner,
        pv,
        &MePatch {
            profile: Some(Profile {
                display_name: Some("Sam".into()),
                birth_date: Some(Date::new(1994, 8, 20).unwrap()),
                avatar: Avatar::Sky,
                photo: None,
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    // Reject edit_periods without period_dates.
    let err = sharing::create_invite(
        &mut client,
        &keys,
        owner,
        &ShareInviteCreate {
            scopes: vec![ShareScope::EditPeriods],
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 400);

    // Seed read-only invite first.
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
    let grant = sharing::redeem_invite(
        &mut client,
        &keys,
        partner,
        &ShareRedeemRequest {
            token: invite.token,
        },
    )
    .await
    .unwrap();
    let grant_id = Uuid::parse_str(&grant.id).unwrap();

    // Partner identity exposes display_name/avatar, never birth_date.
    let owner_shares = sharing::list(&mut client, &keys, owner).await.unwrap();
    let partner_info = owner_shares.owned[0].partner.as_ref().unwrap();
    assert_eq!(partner_info.display_name.as_deref(), Some("Sam"));
    assert_eq!(partner_info.avatar, Avatar::Sky);
    let partner_shares = sharing::list(&mut client, &keys, partner).await.unwrap();
    let owner_info = partner_shares.received[0].partner.as_ref().unwrap();
    assert_eq!(owner_info.display_name.as_deref(), Some("Maya"));
    assert_eq!(owner_info.avatar, Avatar::Rose);
    assert!(
        !serde_json::to_string(&owner_shares)
            .unwrap()
            .contains("1994-08-20")
    );
    assert!(
        !serde_json::to_string(&partner_shares)
            .unwrap()
            .contains("1995-04-12")
    );

    // Read-only partner cannot add period dates.
    let err = sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::SavePeriod {
            owner_id: owner.to_string(),
            grant_id: grant.id.clone(),
            target: None,
            start: Date::new(2026, 10, 1).unwrap(),
            end: Some(Date::new(2026, 10, 5).unwrap()),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 404);

    // Owner enables edit_periods.
    sharing::patch_grant(
        &mut client,
        &keys,
        owner,
        grant_id,
        &ShareGrantPatch {
            scopes: vec![
                ShareScope::PeriodDates,
                ShareScope::EditPeriods,
                ShareScope::Predictions,
            ],
        },
    )
    .await
    .unwrap();

    // Partner adds period.
    sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::SavePeriod {
            owner_id: owner.to_string(),
            grant_id: grant.id.clone(),
            target: None,
            start: Date::new(2026, 10, 1).unwrap(),
            end: Some(Date::new(2026, 10, 5).unwrap()),
        },
    )
    .await
    .unwrap();

    let summary = sharing::partner_summary(&mut client, &keys, partner, owner)
        .await
        .unwrap();
    assert_eq!(
        summary
            .owner
            .as_ref()
            .and_then(|o| o.display_name.as_deref()),
        Some("Maya")
    );
    let target = summary.periods.as_ref().unwrap()[0].target.clone().unwrap();

    // Partner updates period dates.
    sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::SavePeriod {
            owner_id: owner.to_string(),
            grant_id: grant.id.clone(),
            target: Some(target.clone()),
            start: Date::new(2026, 10, 2).unwrap(),
            end: Some(Date::new(2026, 10, 6).unwrap()),
        },
    )
    .await
    .unwrap();

    // Stale target version rejected with 409.
    let err = sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::SavePeriod {
            owner_id: owner.to_string(),
            grant_id: grant.id.clone(),
            target: Some(target),
            start: Date::new(2026, 10, 3).unwrap(),
            end: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 409);

    // Owner undoes latest partner update.
    let shares = sharing::list(&mut client, &keys, owner).await.unwrap();
    let latest_edit = &shares.edits[0];
    assert!(latest_edit.can_undo);
    sharing::act(
        &mut client,
        &keys,
        owner,
        &ShareAction::Undo {
            edit_id: latest_edit.id.clone(),
        },
    )
    .await
    .unwrap();

    // Re-undoing same edit fails with 409.
    let err = sharing::act(
        &mut client,
        &keys,
        owner,
        &ShareAction::Undo {
            edit_id: latest_edit.id.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 409);

    // Check-in and acknowledge flow.
    sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::CheckIn {
            grant_id: grant.id.clone(),
        },
    )
    .await
    .unwrap();
    let err = sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::CheckIn {
            grant_id: grant.id.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 409);
    sharing::act(
        &mut client,
        &keys,
        owner,
        &ShareAction::Acknowledge {
            grant_id: grant.id.clone(),
        },
    )
    .await
    .unwrap();

    // Pregnancy scope gates pregnancy summary.
    pregnancy::create(
        &mut client,
        &keys,
        owner,
        None,
        &PregnancyCreate {
            lmp_date: Date::new(2026, 10, 1).unwrap(),
            due_override: None,
            started_on: Some(Date::new(2026, 11, 15).unwrap()),
        },
    )
    .await
    .unwrap();
    let no_preg = sharing::partner_summary(&mut client, &keys, partner, owner)
        .await
        .unwrap();
    assert!(no_preg.pregnancy.is_none());

    sharing::patch_grant(
        &mut client,
        &keys,
        owner,
        grant_id,
        &ShareGrantPatch {
            scopes: vec![ShareScope::PeriodDates, ShareScope::Pregnancy],
        },
    )
    .await
    .unwrap();
    let with_preg = sharing::partner_summary(&mut client, &keys, partner, owner)
        .await
        .unwrap();
    assert!(with_preg.pregnancy.is_some());

    // Revoking blocks partner writes with 404.
    sharing::revoke_grant(&mut client, owner, grant_id)
        .await
        .unwrap();
    let err = sharing::act(
        &mut client,
        &keys,
        partner,
        &ShareAction::SavePeriod {
            owner_id: owner.to_string(),
            grant_id: grant.id,
            target: None,
            start: Date::new(2026, 11, 1).unwrap(),
            end: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(status(err), 404);
}
