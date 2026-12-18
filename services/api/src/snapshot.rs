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
use crate::{bbt, cycles, fertility_tests, life_stages, logs, pregnancy, reminders};
use api_types::{DeletedTest, Snapshot, TestType};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Rows per page, across all synced tables. Sized from the spike's decrypt cost per field.
pub const PAGE: usize = 100;

enum ChangeKind {
    Cycle,
    Log,
    Bbt,
    Test,
    LifeStage,
    Pregnancy,
    Reminder,
}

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
    let bbt_rows = tx
        .query_typed(
            "select date, temp_enc, time_enc, disturbed_enc, version, rev, deleted_at is not null \
             from bbt_logs \
             where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
             order by rev limit $4",
            &params,
        )
        .await?;
    let test_rows = tx
        .query_typed(
            "select date, test_type, result_enc, version, rev, deleted_at is not null \
             from test_logs \
             where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
             order by rev limit $4",
            &params,
        )
        .await?;
    let stage_rows = tx
        .query_typed(
            &format!(
                "select {}, rev, deleted_at is not null from life_stages \
                 where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
                 order by rev limit $4",
                life_stages::COLS
            ),
            &params,
        )
        .await?;
    let preg_rows = tx
        .query_typed(
            &format!(
                "select {}, rev, deleted_at is not null from pregnancies \
                 where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
                 order by rev limit $4",
                pregnancy::COLS
            ),
            &params,
        )
        .await?;
    let rem_rows = tx
        .query_typed(
            &format!(
                "select {}, rev, deleted_at is not null from reminders \
                 where user_id = $1 and rev > $2 and not ($3 and deleted_at is not null) \
                 order by rev limit $4",
                reminders::COLS
            ),
            &params,
        )
        .await?;
    tx.commit().await?;

    // Merge all rev-ordered streams and keep the oldest PAGE changes.
    let mut changes: Vec<(i64, ChangeKind, &tokio_postgres::Row)> = cycle_rows
        .iter()
        .map(|r| (r.get(7), ChangeKind::Cycle, r))
        .chain(log_rows.iter().map(|r| (r.get(4), ChangeKind::Log, r)))
        .chain(bbt_rows.iter().map(|r| (r.get(5), ChangeKind::Bbt, r)))
        .chain(test_rows.iter().map(|r| (r.get(4), ChangeKind::Test, r)))
        .chain(
            stage_rows
                .iter()
                .map(|r| (r.get(5), ChangeKind::LifeStage, r)),
        )
        .chain(
            preg_rows
                .iter()
                .map(|r| (r.get(8), ChangeKind::Pregnancy, r)),
        )
        .chain(rem_rows.iter().map(|r| (r.get(7), ChangeKind::Reminder, r)))
        .collect();
    changes.sort_unstable_by_key(|c| c.0);
    let more = changes.len() > PAGE;
    changes.truncate(PAGE);

    let mut snap = Snapshot {
        rev: changes.last().map_or(since, |c| c.0),
        more,
        ..Snapshot::default()
    };
    for (_, kind, row) in changes {
        match kind {
            ChangeKind::Cycle => {
                if row.get::<_, bool>(8) {
                    snap.deleted_cycles.push(row.get::<_, Uuid>(0).to_string());
                } else {
                    snap.cycles.push(cycles::cycle(row)?);
                }
            }
            ChangeKind::Log => {
                if row.get::<_, bool>(5) {
                    snap.deleted_logs.push(row.get(0));
                } else {
                    snap.logs.push(logs::day_log(row, &dek, user)?);
                }
            }
            ChangeKind::Bbt => {
                if row.get::<_, bool>(6) {
                    snap.deleted_bbt.push(row.get(0));
                } else {
                    snap.bbt.push(bbt::bbt_log(row, &dek, user)?);
                }
            }
            ChangeKind::Test => {
                if row.get::<_, bool>(5) {
                    let kind_str: String = row.get(1);
                    let kind = TestType::parse(&kind_str).ok_or_else(|| {
                        ApiError::Internal(format!("test_logs.test_type: {kind_str}"))
                    })?;
                    snap.deleted_tests.push(DeletedTest {
                        date: row.get(0),
                        kind,
                    });
                } else {
                    snap.tests.push(fertility_tests::test_log(row, &dek, user)?);
                }
            }
            ChangeKind::LifeStage => {
                if row.get::<_, bool>(6) {
                    snap.deleted_life_stages
                        .push(row.get::<_, Uuid>(0).to_string());
                } else {
                    snap.life_stages.push(life_stages::entry(row)?);
                }
            }
            ChangeKind::Pregnancy => {
                if row.get::<_, bool>(9) {
                    snap.deleted_pregnancies
                        .push(row.get::<_, Uuid>(0).to_string());
                } else {
                    snap.pregnancies.push(pregnancy::pregnancy(row)?);
                }
            }
            ChangeKind::Reminder => {
                if row.get::<_, bool>(8) {
                    snap.deleted_reminders
                        .push(row.get::<_, Uuid>(0).to_string());
                } else {
                    snap.reminders.push(reminders::reminder(row, &dek, user)?);
                }
            }
        }
    }
    Ok(snap)
}
