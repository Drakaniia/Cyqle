//! Data rights: JSON export and account deletion + 30-day purge (roadmap Epic 6.5, spec §3.12, §8.4).
//!
//! `POST /v1/me/export` collects all of a user's decrypted data into a portable JSON bundle.
//! When an R2 bucket (`EXPORTS`) is bound, the bundle is encrypted with the user's DEK and stored
//! in R2 with a 1-hour TTL; otherwise it falls back to returning the bundle inline.
//!
//! `DELETE /v1/me` soft-locks the account immediately, revokes all sessions, devices, and partner
//! shares, and schedules hard deletion after 30 days via [`purge_deleted_accounts`].

use crate::crypto::{Dek, ServerKeys, random_uuid};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::{bbt, cycles, fertility_tests, life_stages, logs, me, pregnancy, reminders, sharing};
use api_types::{
    AccountDeleteResponse, AccountExportBundle, BbtLog, DayLog, ExportResponse, ExportStorage,
    TestLog,
};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

pub const EXPORT_COLUMN: &str = "export_bundle";
pub const EXPORT_TTL_SECS: i64 = 3600;
pub const PURGE_RETENTION_DAYS: i32 = 30;
const PURGE_WINDOW_SECS: i64 = 30 * 24 * 3600;

/// Storage backend for encrypted export bundles (R2 in production, inline fallback otherwise).
pub trait ExportObjectStore {
    fn put_encrypted(
        &self,
        key: &str,
        bytes: Vec<u8>,
    ) -> impl std::future::Future<Output = ApiResult<()>>;
    fn get_encrypted(
        &self,
        key: &str,
    ) -> impl std::future::Future<Output = ApiResult<Option<Vec<u8>>>>;
}

/// Builds the full decrypted JSON export bundle for `user`.
pub async fn build_bundle(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    now_secs: i64,
) -> ApiResult<AccountExportBundle> {
    let (me_info, _) = me::get(client, keys, user).await?;
    let mut all_cycles = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let page = cycles::list(client, user, cursor.as_deref(), Some(100)).await?;
        all_cycles.extend(page.items);
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }

    let (day_logs, bbt_logs, test_logs) = export_all_logs(client, keys, user).await?;
    let life_stages = life_stages::list(client, user).await?;
    let pregnancies = pregnancy::list(client, user).await?;
    let reminders = reminders::list(client, keys, user).await?;
    let shares = sharing::list(client, keys, user).await?;

    let tx = as_user(client, user).await?;
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'data_exported')",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.commit().await?;

    Ok(AccountExportBundle {
        exported_at: now_secs,
        me: me_info,
        cycles: all_cycles,
        day_logs,
        bbt_logs,
        test_logs,
        life_stages,
        pregnancies,
        reminders,
        shares,
    })
}

/// Encrypts `bundle` with the user's DEK, persists metadata in `export_bundles`, and writes
/// ciphertext to `store`.
pub async fn create_stored_export<S: ExportObjectStore>(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    now_secs: i64,
    store: &S,
) -> ApiResult<ExportResponse> {
    let bundle = build_bundle(client, keys, user, now_secs).await?;
    let plaintext =
        serde_json::to_vec(&bundle).map_err(|e| ApiError::Internal(format!("export json: {e}")))?;

    let tx = as_user(client, user).await?;
    let dek = load_dek(&tx, keys, user).await?;
    let ciphertext = dek.encrypt(user, EXPORT_COLUMN, &plaintext)?;
    let export_id = random_uuid()?;
    let r2_key = format!("exports/{user}/{export_id}.enc");

    store.put_encrypted(&r2_key, ciphertext).await?;

    let rows = tx
        .query_typed(
            "insert into export_bundles (id, user_id, r2_key, expires_at) \
             values ($1, $2, $3, now() + interval '1 hour') \
             returning extract(epoch from expires_at)::bigint",
            &[
                (&export_id, Type::UUID),
                (&user, Type::UUID),
                (&r2_key, Type::TEXT),
            ],
        )
        .await?;
    tx.commit().await?;
    let expires_at: i64 = rows
        .first()
        .map_or(now_secs + EXPORT_TTL_SECS, |r| r.get(0));

    Ok(ExportResponse {
        export_id: export_id.to_string(),
        expires_at,
        storage: ExportStorage::R2,
        download_path: Some(format!("/v1/me/export/{export_id}")),
        bundle: None,
    })
}

/// Inline fallback when R2 is not configured.
pub async fn create_inline_export(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    now_secs: i64,
) -> ApiResult<ExportResponse> {
    let bundle = build_bundle(client, keys, user, now_secs).await?;
    Ok(ExportResponse {
        export_id: random_uuid()?.to_string(),
        expires_at: now_secs + EXPORT_TTL_SECS,
        storage: ExportStorage::Inline,
        download_path: None,
        bundle: Some(bundle),
    })
}

/// Verifies ownership & expiry, fetches ciphertext from `store`, and decrypts the JSON bundle.
pub async fn download_stored_export<S: ExportObjectStore>(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    export_id: Uuid,
    store: &S,
) -> ApiResult<Vec<u8>> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            "select r2_key from export_bundles \
             where id = $1 and user_id = $2 and expires_at > now()",
            &[(&export_id, Type::UUID), (&user, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(ApiError::client(404, "Export Not Found Or Expired"));
    };
    let r2_key: String = row.get(0);
    let dek = load_dek(&tx, keys, user).await?;
    tx.commit().await?;

    let ciphertext = store
        .get_encrypted(&r2_key)
        .await?
        .ok_or_else(|| ApiError::client(404, "Export Not Found Or Expired"))?;
    let plaintext = dek.decrypt(user, EXPORT_COLUMN, &ciphertext)?;
    Ok(plaintext)
}

/// Immediate soft-lock (`DELETE /v1/me`): marks `users.deleted_at = now()`, revokes all sessions,
/// invalidates push devices, revokes all partner shares, and removes pending invites.
pub async fn delete_account(client: &mut Client, user: Uuid) -> ApiResult<AccountDeleteResponse> {
    let tx = client.transaction().await?;
    let rows = tx
        .query_typed(
            "update users set deleted_at = now(), version = version + 1 \
             where id = $1 and deleted_at is null \
             returning extract(epoch from deleted_at)::bigint",
            &[(&user, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(ApiError::client(404, "Account Not Found"));
    };
    let deleted_at: i64 = row.get(0);

    tx.execute_typed(
        "update sessions set revoked_at = now() where user_id = $1 and revoked_at is null",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.execute_typed(
        "update devices set invalidated_at = now() where user_id = $1 and invalidated_at is null",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.execute_typed(
        "update share_grants set revoked_at = now(), updated_at = now() \
         where (owner_id = $1 or partner_id = $1) and revoked_at is null",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.execute_typed(
        "delete from share_invites where owner_id = $1 and redeemed_at is null",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.execute_typed(
        "delete from export_bundles where user_id = $1",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'account_deleted')",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.commit().await?;

    Ok(AccountDeleteResponse {
        deleted_at,
        purge_after: deleted_at + PURGE_WINDOW_SECS,
    })
}

/// Hard-deletes accounts soft-deleted more than `retention_days` ago and cleans up expired
/// export metadata. Intended to run daily from `services/notifier`'s cron trigger as owner role.
pub async fn purge_deleted_accounts(client: &Client, retention_days: i32) -> ApiResult<u64> {
    let days = retention_days.max(0);
    client
        .execute_typed("delete from export_bundles where expires_at < now()", &[])
        .await?;
    let purged = client
        .execute_typed(
            "delete from users \
             where deleted_at is not null \
               and deleted_at <= now() - make_interval(days => $1)",
            &[(&days, Type::INT4)],
        )
        .await?;
    Ok(purged)
}

async fn export_all_logs(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
) -> ApiResult<(Vec<DayLog>, Vec<BbtLog>, Vec<TestLog>)> {
    let tx = as_user(client, user).await?;
    let dek = load_dek(&tx, keys, user).await?;
    let day_rows = tx
        .query_typed(
            "select date, flow, data_enc, version from day_logs \
             where deleted_at is null order by date asc",
            &[],
        )
        .await?;
    let bbt_rows = tx
        .query_typed(
            "select date, temp_enc, time_enc, disturbed_enc, version from bbt_logs \
             where deleted_at is null order by date asc",
            &[],
        )
        .await?;
    let test_rows = tx
        .query_typed(
            "select date, test_type, result_enc, version from test_logs \
             where deleted_at is null order by date asc, test_type asc",
            &[],
        )
        .await?;
    tx.commit().await?;

    let day_logs = day_rows
        .iter()
        .map(|row| logs::day_log(row, &dek, user))
        .collect::<ApiResult<Vec<_>>>()?;
    let bbt_logs = bbt_rows
        .iter()
        .map(|row| bbt::bbt_log(row, &dek, user))
        .collect::<ApiResult<Vec<_>>>()?;
    let test_logs = test_rows
        .iter()
        .map(|row| fertility_tests::test_log(row, &dek, user))
        .collect::<ApiResult<Vec<_>>>()?;
    Ok((day_logs, bbt_logs, test_logs))
}

async fn load_dek(
    tx: &tokio_postgres::Transaction<'_>,
    keys: &ServerKeys,
    user: Uuid,
) -> ApiResult<Dek> {
    let rows = tx
        .query_typed(
            "select dek_wrapped, key_version from users where id = $1 and deleted_at is null",
            &[(&user, Type::UUID)],
        )
        .await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::client(404, "Account Not Found"))?;
    let wrapped: Vec<u8> = row.get(0);
    let version: i32 = row.get(1);
    Ok(keys.unwrap_dek(user, &wrapped, version)?)
}
