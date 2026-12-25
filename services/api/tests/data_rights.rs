//! Data rights flows against Postgres (roadmap Epic 6.5, spec §3.12, §8.4):
//! JSON export (R2 encrypted store + inline), immediate soft-lock on delete, and 30-day hard purge.
//! `#[ignore]`d locally; CI runs them with `--include-ignored` after migrations.

mod common;

use api::auth::session;
use api::crypto::random_uuid;
use api::data_rights::{self, ExportObjectStore};
use api::error::{ApiError, ApiResult};
use api::{cycles, db, me};
use api_types::{CycleCreate, ExportStorage, Platform};
use chrono::NaiveDate;
use common::{connect, jwt, keys};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio_postgres::types::Type;
use uuid::Uuid;

struct MemoryStore(Mutex<HashMap<String, Vec<u8>>>);

impl ExportObjectStore for MemoryStore {
    async fn put_encrypted(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.0.lock().unwrap().insert(key.to_string(), bytes);
        Ok(())
    }

    async fn get_encrypted(&self, key: &str) -> ApiResult<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(key).cloned())
    }
}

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
async fn export_soft_delete_and_30_day_purge_work_end_to_end() {
    let (mut client, keys, jwt) = (connect().await, keys(), jwt());
    let user = db::create_user(&client, &keys, &email("rights"))
        .await
        .unwrap();
    let pair = session::create(&client, &keys, &jwt, user, Platform::Android, 1_700_000_000)
        .await
        .unwrap();

    cycles::create(
        &mut client,
        &keys,
        user,
        None,
        &CycleCreate {
            start: NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
            end: Some(NaiveDate::from_ymd_opt(2026, 10, 5).unwrap()),
        },
    )
    .await
    .unwrap();

    let (_, version) = me::get(&mut client, &keys, user).await.unwrap();
    let profile = api_types::Profile {
        display_name: Some("Sample name".into()),
        birth_date: Some("2000-02-29".parse().unwrap()),
        avatar: api_types::Avatar::Mint,
        photo: None,
    };
    let patch = api_types::MePatch {
        profile: Some(profile.clone()),
        ..Default::default()
    };
    let (saved, version) = me::patch(&mut client, &keys, user, version, &patch)
        .await
        .unwrap();
    assert_eq!(saved.profile, profile);
    let row = client
        .query_one("select profile_enc from users where id = $1", &[&user])
        .await
        .unwrap();
    let stored: Vec<u8> = row.get(0);
    assert!(!String::from_utf8_lossy(&stored).contains("Sample name"));
    let region = api_types::MePatch {
        locale: Some("en-PH".into()),
        ..Default::default()
    };
    let (_, version) = me::patch(&mut client, &keys, user, version, &region)
        .await
        .unwrap();

    // Encrypted R2-style store round-trips ciphertext and decrypts back to JSON.
    let store = MemoryStore(Mutex::new(HashMap::new()));
    let resp = data_rights::create_stored_export(&mut client, &keys, user, 1_700_000_100, &store)
        .await
        .unwrap();
    assert_eq!(resp.storage, ExportStorage::R2);
    assert!(resp.download_path.is_some());
    assert!(resp.bundle.is_none());

    // Stored object must be encrypted (never plaintext JSON).
    let stored_bytes = store.0.lock().unwrap().values().next().unwrap().clone();
    assert!(!String::from_utf8_lossy(&stored_bytes).contains("2026-10-01"));

    let export_id = Uuid::parse_str(&resp.export_id).unwrap();
    let decrypted =
        data_rights::download_stored_export(&mut client, &keys, user, export_id, &store)
            .await
            .unwrap();
    let bundle: api_types::AccountExportBundle = serde_json::from_slice(&decrypted).unwrap();
    assert_eq!(bundle.cycles.len(), 1);
    assert_eq!(bundle.me.id, user.to_string());

    assert_eq!(bundle.me.profile, profile);
    assert_eq!(bundle.me.locale, "en-PH");
    let reset = api_types::MePatch {
        profile: Some(Default::default()),
        ..Default::default()
    };
    let (reset, _) = me::patch(&mut client, &keys, user, version, &reset)
        .await
        .unwrap();
    assert_eq!(reset.profile, api_types::Profile::default());
    assert_eq!(reset.locale, "en-PH");

    // Delete account: soft-locks immediately and revokes refresh token.
    let del = data_rights::delete_account(&mut client, user)
        .await
        .unwrap();
    assert_eq!(del.purge_after - del.deleted_at, 30 * 24 * 3600);

    let err = me::get(&mut client, &keys, user).await.unwrap_err();
    assert_eq!(status(err), 404);

    let err = session::refresh(&client, &keys, &jwt, &pair.refresh_token, 1_700_000_200)
        .await
        .unwrap_err();
    assert_eq!(status(err), 401);

    // Purge before 30 days does not hard-delete this user.
    let purged_early = data_rights::purge_deleted_accounts(&client, 30)
        .await
        .unwrap();
    let still_exists = client
        .query_typed(
            "select count(*)::bigint from users where id = $1",
            &[(&user, Type::UUID)],
        )
        .await
        .unwrap()[0]
        .get::<_, i64>(0);
    assert_eq!(still_exists, 1, "purged_early={purged_early}");

    // Backdate deleted_at by 31 days -> purge removes the user and cascades child rows.
    client
        .execute_typed(
            "update users set deleted_at = now() - interval '31 days' where id = $1",
            &[(&user, Type::UUID)],
        )
        .await
        .unwrap();
    let purged = data_rights::purge_deleted_accounts(&client, 30)
        .await
        .unwrap();
    assert!(purged >= 1);

    let remaining = client
        .query_typed(
            "select count(*)::bigint from users where id = $1",
            &[(&user, Type::UUID)],
        )
        .await
        .unwrap()[0]
        .get::<_, i64>(0);
    assert_eq!(remaining, 0);
}
