//! Master-key rotation & DEK re-wrap drill against Postgres (roadmap Epic 7.3, spec §8.1).
//! `#[ignore]`d locally; CI runs it with `--include-ignored` after migrations.

mod common;

use api::auth::otp;
use api::crypto::{ServerKeys, random_uuid};
use api::key_rotation::rewrap_stale_deks;
use api::{db, logs};
use api_types::{DayData, DayLogPut, Flow};
use chrono::NaiveDate;
use common::connect;

#[tokio::test]
#[ignore]
async fn rotation_drill_rewraps_user_dek_and_preserves_encrypted_logs() {
    let mut client = connect().await;
    let email = format!("rotate-{}@example.com", random_uuid().unwrap());

    let hmac = [0x44u8; 32];
    let v1_master = [0x11u8; 32];
    let v2_master = [0x22u8; 32];
    let keys_v1 = ServerKeys::new(&v1_master, 1, &hmac).unwrap();
    let keys_rot = ServerKeys::with_previous(&v2_master, 2, Some((&v1_master, 1)), &hmac).unwrap();
    let keys_v2 = ServerKeys::new(&v2_master, 2, &hmac).unwrap();

    // 1. Create user and write an encrypted day log under master key v1.
    let code = otp::request(&client, &keys_v1, &email).await.unwrap();
    let user_id = otp::verify(&client, &keys_v1, &email, &code).await.unwrap();
    let day = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
    let put = DayLogPut {
        flow: Some(Flow::Medium),
        data: DayData {
            symptoms: vec!["cramps".into()],
            tags: vec!["drill".into()],
            note: Some("before rotation".into()),
            sex: None,
            mucus: None,
        },
    };
    logs::put(&mut client, &keys_v1, user_id, day, 0, None, &put)
        .await
        .unwrap();

    // 2. Run background re-wrap sweep with v2 current and v1 previous.
    // The shared DB also holds users wrapped by other test keys; those must be skipped, not abort.
    let report = rewrap_stale_deks(&client, &keys_rot, 500).await.unwrap();
    assert!(report.rotated >= 1);

    // 3. Retire v1 completely and verify the user's encrypted log still decrypts under v2 only.
    let range = logs::range(&mut client, &keys_v2, user_id, day, day)
        .await
        .unwrap();
    assert_eq!(range.len(), 1);
    assert_eq!(range[0].data.note.as_deref(), Some("before rotation"));
    assert_eq!(range[0].data.symptoms, vec!["cramps"]);

    // Cleanup test user.
    let tx = db::as_user(&mut client, user_id).await.unwrap();
    tx.commit().await.unwrap();
    client
        .execute("delete from users where id = $1", &[&user_id])
        .await
        .unwrap();
}
