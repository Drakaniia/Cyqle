//! Auth and account flows against Postgres (roadmap Epic 2.4). `#[ignore]`d locally; CI runs them
//! with `--include-ignored` after the migrations.

mod common;

use api::auth::{google, otp, session};
use api::crypto::{ServerKeys, random_uuid};
use api::error::ApiError;
use api::me;
use api_types::{MePatch, Platform, Temperature, Units};
use common::{connect, jwt, keys};
use tokio_postgres::Client;
use tokio_postgres::types::Type;

fn email() -> String {
    format!("auth-{}@example.com", random_uuid().unwrap())
}

fn status(e: ApiError) -> u16 {
    match e {
        ApiError::Client(p) => p.status,
        ApiError::Internal(msg) => panic!("internal error: {msg}"),
    }
}

/// Lets the next code request through the 60 s cooldown.
async fn age_code(client: &Client, keys: &ServerKeys, email: &str) {
    client
        .execute_typed(
            "update otp_codes set created_at = now() - interval '61 seconds' where email_hash = $1",
            &[(&keys.email_hash(email), Type::BYTEA)],
        )
        .await
        .unwrap();
}

fn wrong(code: &str) -> String {
    format!("{:06}", (code.parse::<u32>().unwrap() + 1) % 1_000_000)
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn otp_signs_in_once_and_finds_the_same_user_again() {
    let (client, keys) = (connect().await, keys());
    let email = email();

    let code = otp::request(&client, &keys, &email).await.unwrap();
    assert_eq!(code.len(), 6);
    let user = otp::verify(&client, &keys, &email.to_uppercase(), &code)
        .await
        .unwrap();
    // The code is consumed.
    assert_eq!(
        status(
            otp::verify(&client, &keys, &email, &code)
                .await
                .unwrap_err()
        ),
        401
    );

    age_code(&client, &keys, &email).await;
    let code = otp::request(&client, &keys, &email).await.unwrap();
    assert_eq!(
        otp::verify(&client, &keys, &email, &code).await.unwrap(),
        user
    );
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn otp_allows_five_attempts_and_rate_limits_requests() {
    let (client, keys) = (connect().await, keys());
    let email = email();

    let code = otp::request(&client, &keys, &email).await.unwrap();
    assert_eq!(
        status(otp::request(&client, &keys, &email).await.unwrap_err()),
        429
    );
    for _ in 0..5 {
        let e = otp::verify(&client, &keys, &email, &wrong(&code)).await;
        assert_eq!(status(e.unwrap_err()), 401);
    }
    // The right code no longer works after 5 misses.
    assert_eq!(
        status(
            otp::verify(&client, &keys, &email, &code)
                .await
                .unwrap_err()
        ),
        401
    );

    // 10 codes per day.
    for _ in 1..10 {
        age_code(&client, &keys, &email).await;
        otp::request(&client, &keys, &email).await.unwrap();
    }
    age_code(&client, &keys, &email).await;
    assert_eq!(
        status(otp::request(&client, &keys, &email).await.unwrap_err()),
        429
    );
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn otp_rollback_clears_cooldown_and_invalidates_code() {
    let (client, keys) = (connect().await, keys());
    let email = email();

    let code = otp::request(&client, &keys, &email).await.unwrap();
    otp::rollback_request(&client, &keys, &email).await.unwrap();

    // Unsent code is expired immediately.
    assert_eq!(
        status(
            otp::verify(&client, &keys, &email, &code)
                .await
                .unwrap_err()
        ),
        401
    );
    // Cooldown was released so the user can retry right away.
    let retry = otp::request(&client, &keys, &email).await.unwrap();
    otp::verify(&client, &keys, &email, &retry).await.unwrap();
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn otp_rejects_expired_codes_and_bad_emails() {
    let (client, keys) = (connect().await, keys());
    let email = email();
    let code = otp::request(&client, &keys, &email).await.unwrap();
    client
        .execute_typed(
            "update otp_codes set expires_at = now() where email_hash = $1",
            &[(&keys.email_hash(&email), Type::BYTEA)],
        )
        .await
        .unwrap();
    assert_eq!(
        status(
            otp::verify(&client, &keys, &email, &code)
                .await
                .unwrap_err()
        ),
        401
    );

    for bad in [
        "",
        "no-at-sign",
        "@example.com",
        "a@localhost",
        "a b@example.com",
    ] {
        let e = otp::request(&client, &keys, bad).await.unwrap_err();
        assert_eq!(status(e), 400, "{bad:?}");
    }
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn refresh_rotates_and_reuse_revokes_the_session() {
    let (client, keys, jwt) = (connect().await, keys(), jwt());
    let email = email();
    let code = otp::request(&client, &keys, &email).await.unwrap();
    let user = otp::verify(&client, &keys, &email, &code).await.unwrap();

    let first = session::create(&client, &keys, &jwt, user, Platform::Android, 1_000)
        .await
        .unwrap();
    let claims = jwt.verify(&first.access_token, 1_000).unwrap();
    assert_eq!(claims.sub, user);

    let second = session::refresh(&client, &keys, &jwt, &first.refresh_token, 2_000)
        .await
        .unwrap();
    assert_ne!(second.refresh_token, first.refresh_token);
    assert_eq!(
        jwt.verify(&second.access_token, 2_000).unwrap().sid,
        claims.sid
    );

    // Replaying the old token revokes the session, so the new token stops working too.
    let e = session::refresh(&client, &keys, &jwt, &first.refresh_token, 3_000).await;
    assert_eq!(status(e.unwrap_err()), 401);
    let e = session::refresh(&client, &keys, &jwt, &second.refresh_token, 3_000).await;
    assert_eq!(status(e.unwrap_err()), 401);

    for garbage in ["", "nope", "not-a-uuid.abc"] {
        let e = session::refresh(&client, &keys, &jwt, garbage, 3_000).await;
        assert_eq!(status(e.unwrap_err()), 401);
    }
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn sessions_list_and_revoke_per_device() {
    let (mut client, keys, jwt) = (connect().await, keys(), jwt());
    let email = email();
    let code = otp::request(&client, &keys, &email).await.unwrap();
    let user = otp::verify(&client, &keys, &email, &code).await.unwrap();
    let phone = session::create(&client, &keys, &jwt, user, Platform::Android, 1_000)
        .await
        .unwrap();
    let tablet = session::create(&client, &keys, &jwt, user, Platform::Android, 1_000)
        .await
        .unwrap();
    let phone_sid = jwt.verify(&phone.access_token, 1_000).unwrap().sid;
    let tablet_sid = jwt.verify(&tablet.access_token, 1_000).unwrap().sid;

    let list = session::list(&mut client, user, phone_sid).await.unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list.iter().filter(|s| s.current).count(), 1);

    session::revoke(&mut client, user, tablet_sid)
        .await
        .unwrap();
    let e = session::refresh(&client, &keys, &jwt, &tablet.refresh_token, 2_000).await;
    assert_eq!(status(e.unwrap_err()), 401);
    assert_eq!(
        session::list(&mut client, user, phone_sid)
            .await
            .unwrap()
            .len(),
        1
    );

    // Another user cannot revoke this user's session.
    let other_email = self::email();
    let code = otp::request(&client, &keys, &other_email).await.unwrap();
    let other = otp::verify(&client, &keys, &other_email, &code)
        .await
        .unwrap();
    let e = session::revoke(&mut client, other, phone_sid).await;
    assert_eq!(status(e.unwrap_err()), 404);
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn me_patch_needs_the_current_version_and_validates() {
    let (mut client, keys) = (connect().await, keys());
    let email = email();
    let code = otp::request(&client, &keys, &email).await.unwrap();
    let user = otp::verify(&client, &keys, &email, &code).await.unwrap();

    let (me, v1) = me::get(&mut client, &keys, user).await.unwrap();
    assert_eq!((me.locale.as_str(), me.timezone.as_str()), ("en", "UTC"));
    assert_eq!(me.units.temperature, Temperature::C);

    let patch = MePatch {
        timezone: Some("Asia/Manila".into()),
        units: Some(Units {
            temperature: Temperature::F,
        }),
        ..MePatch::default()
    };
    let (me, v2) = me::patch(&mut client, &keys, user, v1, &patch)
        .await
        .unwrap();
    assert_eq!(me.timezone, "Asia/Manila");
    assert_eq!(me.units.temperature, Temperature::F);
    assert_eq!(me.locale, "en");
    assert_eq!(v2, v1 + 1);

    // A stale version loses.
    let e = me::patch(&mut client, &keys, user, v1, &patch)
        .await
        .unwrap_err();
    assert_eq!(status(e), 412);

    let bad_tz = MePatch {
        timezone: Some("Mars/Olympus".into()),
        ..MePatch::default()
    };
    assert_eq!(
        status(
            me::patch(&mut client, &keys, user, v2, &bad_tz)
                .await
                .unwrap_err()
        ),
        400
    );
    let bad_locale = MePatch {
        locale: Some("en_US; drop".into()),
        ..MePatch::default()
    };
    assert_eq!(
        status(
            me::patch(&mut client, &keys, user, v2, &bad_locale)
                .await
                .unwrap_err()
        ),
        400
    );
}

fn token_info(email_verified: &str) -> google::TokenInfo {
    google::TokenInfo {
        aud: "web-client".into(),
        iss: "https://accounts.google.com".into(),
        exp: "2000".into(),
        sub: "1234567890".into(),
        email: Some("g@example.com".into()),
        email_verified: Some(email_verified.into()),
    }
}

#[test]
fn google_claims_need_our_audience_a_live_token_and_a_verified_email() {
    let ok = token_info("true");
    assert_eq!(
        google::check_claims(&ok, "web-client", 1_999).unwrap(),
        ("1234567890".into(), "g@example.com".into())
    );
    let rejected = |info: &google::TokenInfo, now| {
        status(google::check_claims(info, "web-client", now).unwrap_err())
    };
    assert_eq!(rejected(&ok, 2_000), 401);
    assert_eq!(
        status(google::check_claims(&ok, "other-client", 1_000).unwrap_err()),
        401
    );
    let mut bad_iss = token_info("true");
    bad_iss.iss = "evil.example.com".into();
    assert_eq!(rejected(&bad_iss, 1_000), 401);
    assert_eq!(rejected(&token_info("false"), 1_000), 401);

    assert!(!google::looks_like_id_token("a.b.c"));
    assert!(!google::looks_like_id_token(&format!(
        "{}&x=1.b.c",
        "a".repeat(120)
    )));
    assert!(google::looks_like_id_token(&format!(
        "{}.b-_.c",
        "a".repeat(120)
    )));
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn google_links_to_the_email_account_and_never_moves() {
    let (client, keys) = (connect().await, keys());
    let email = email();
    let code = otp::request(&client, &keys, &email).await.unwrap();
    let by_otp = otp::verify(&client, &keys, &email, &code).await.unwrap();

    let sub = random_uuid().unwrap().to_string();
    let linked = google::sign_in(&client, &keys, &sub, &email).await.unwrap();
    assert_eq!(linked, by_otp);
    // Found by the Google id even if the Google email changed.
    assert_eq!(
        google::sign_in(&client, &keys, &sub, &self::email())
            .await
            .unwrap(),
        by_otp
    );
    // A second Google account cannot take over the same email account.
    let e = google::sign_in(&client, &keys, &random_uuid().unwrap().to_string(), &email).await;
    assert_eq!(status(e.unwrap_err()), 409);

    // A new email makes a new account.
    let fresh = google::sign_in(
        &client,
        &keys,
        &random_uuid().unwrap().to_string(),
        &self::email(),
    )
    .await
    .unwrap();
    assert_ne!(fresh, by_otp);
}
