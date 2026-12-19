//! Background DEK re-wrapping for master-key rotation (spec §8.1, roadmap Epic 7.3).

use crate::crypto::{CryptoError, ServerKeys};
use crate::error::ApiResult;
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Outcome of one re-wrap sweep.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RewrapReport {
    /// Users moved onto the current master key.
    pub rotated: usize,
    /// Users whose DEK could not be unwrapped by any loaded key (corrupt row or unknown version).
    pub skipped: usize,
}

/// Re-wraps up to `batch_size` users whose `key_version` differs from `keys.version()`.
/// Runs as the DB owner role from the notifier cron while `MASTER_KEY_PREV` is configured.
///
/// Rows that no loaded key can unwrap are counted in `skipped` and passed over, so one bad row
/// cannot block rotation for everyone else. Pages by id so skipped rows never fill the batch.
pub async fn rewrap_stale_deks(
    client: &Client,
    keys: &ServerKeys,
    batch_size: i64,
) -> ApiResult<RewrapReport> {
    let target_version = keys.version();
    let mut report = RewrapReport::default();
    let mut after = Uuid::nil();

    loop {
        let remaining = batch_size - i64::try_from(report.rotated).unwrap_or(i64::MAX);
        if remaining <= 0 {
            break;
        }
        let rows = client
            .query_typed(
                "select id, dek_wrapped, key_version from users \
                 where key_version != $1 and id > $2 \
                 order by id \
                 limit $3",
                &[
                    (&target_version, Type::INT4),
                    (&after, Type::UUID),
                    (&remaining, Type::INT8),
                ],
            )
            .await?;
        let Some(last) = rows.last() else {
            break;
        };
        after = last.get(0);

        for row in rows {
            let user_id: Uuid = row.get(0);
            let wrapped: Vec<u8> = row.get(1);
            let old_version: i32 = row.get(2);
            let new_wrapped = match keys.rewrap_dek(user_id, &wrapped, old_version) {
                Ok(Some(w)) => w,
                Ok(None) => continue,
                Err(CryptoError::Decrypt | CryptoError::UnknownKeyVersion(_)) => {
                    report.skipped += 1;
                    continue;
                }
                Err(e) => return Err(e.into()),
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
                report.rotated += 1;
            }
        }
    }
    Ok(report)
}
