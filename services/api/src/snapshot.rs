//! `GET /v1/snapshot?since=`: the sync read behind the app's offline cache (roadmap Epic 3.5,
//! spec §9).
//!
//! Every write to `cycles` and `day_logs` takes the next `change_seq` value into `rev`, deletes
//! included (they are soft). A snapshot returns the rows with `rev > since`, oldest first, up to
//! [`PAGE`] of them, so a first sync with a long history stays inside the Worker CPU budget
//! (spec §1.3: a full year of decrypts is over 10 ms). The app calls again with the returned
//! `rev` while `more` is true. `since = 0` is a full read, so deleted rows are left out.

use crate::crypto::ServerKeys;
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::sync_context;
use crate::{cycles, logs};
use api_types::Snapshot;
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Rows per page, cycles and logs together. Sized from the spike's decrypt cost per field.
pub const PAGE: usize = 100;

pub async fn get(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    since: i64,
) -> ApiResult<Snapshot> {
    if since < 0 {
        return Err(ApiError::client(400, "Invalid Since"));
    }
    let full = since == 0;
    let fetch = i64::try_from(PAGE + 1).map_err(|e| ApiError::Internal(e.to_string()))?;
    let tx = as_user(client, user).await?;
    let (dek, _) = sync_context(&tx, keys, user).await?;
    let params = [
        (
            &user as &(dyn tokio_postgres::types::ToSql + Sync),
            Type::UUID,
        ),
        (&since, Type::INT8),
        (&full, Type::BOOL),
        (&fetch, Type::INT8),
    ];
    let cycle_rows = tx
        .query_typed(
            &format!(
                "select {}, rev, deleted_at is not null from cycles \
                 where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
                 order by rev limit $4",
                cycles::COLS
            ),
            &params,
        )
        .await?;
    let log_rows = tx
        .query_typed(
            "select date, flow, data_enc, version, rev, deleted_at is not null from day_logs \
             where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
             order by rev limit $4",
            &params,
        )
        .await?;
    tx.commit().await?;

    // Merge both rev-ordered lists and keep the oldest PAGE changes.
    let mut changes: Vec<(i64, bool, &tokio_postgres::Row)> = cycle_rows
        .iter()
        .map(|r| (r.get(7), true, r))
        .chain(log_rows.iter().map(|r| (r.get(4), false, r)))
        .collect();
    changes.sort_unstable_by_key(|c| c.0);
    let more = changes.len() > PAGE;
    changes.truncate(PAGE);

    let mut snap = Snapshot {
        rev: changes.last().map_or(since, |c| c.0),
        more,
        ..Snapshot::default()
    };
    for (_, is_cycle, row) in changes {
        match (is_cycle, row.get::<_, bool>(if is_cycle { 8 } else { 5 })) {
            (true, true) => snap.deleted_cycles.push(row.get::<_, Uuid>(0).to_string()),
            (true, false) => snap.cycles.push(cycles::cycle(row)?),
            (false, true) => snap.deleted_logs.push(row.get(0)),
            (false, false) => snap.logs.push(logs::day_log(row, &dek, user)?),
        }
    }
    Ok(snap)
}
