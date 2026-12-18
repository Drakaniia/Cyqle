//! Background DEK re-wrapping for master-key rotation (spec §8.1, roadmap Epic 7.3).

use crate::crypto::ServerKeys;
use crate::error::ApiResult;
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Re-wraps up to `batch_size` users whose `key_version` differs from `keys.version()`.
/// Runs as the DB owner role from the notifier cron while `MASTER_KEY_PREV` is configured.
pub async fn rewrap_stale_deks(
    client: &Client,
    keys: &ServerKeys,
    batch_size: i64,
) -> ApiResult<usize> {
    let target_version = keys.version();
    let rows = client
        .query_typed(
            "select id, dek_wrapped, key_version from users \
             where key_version != $1 \
             order by id \
             limit $2",
            &[(&target_version, Type::INT4), (&batch_size, Type::INT8)],
        )
        .await?;

    let mut rotated = 0usize;
    for row in rows {
        let user_id: Uuid = row.get(0);
        let wrapped: Vec<u8> = row.get(1);
        let old_version: i32 = row.get(2);
        let Some(new_wrapped) = keys.rewrap_dek(user_id, &wrapped, old_version)? else {
            continue;
        };
        let updated = client
            .execute_typed(
                "update users set dek_wrapped = $2, key_version = $3 \
                 where id = $1 and key_version = $4",
                &[
                    (&user_id, Type::UUID),
                    (&new_wrapped, Type::BYTEA),
                    (&target_version, Type::INT4),
                    (&old_version, Type::INT4),
                ],
            )
            .await?;
        if updated > 0 {
            rotated += 1;
        }
    }
    Ok(rotated)
}
