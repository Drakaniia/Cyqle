//! `/v1/tests`: ovulation (LH) and pregnancy test logs (roadmap Epic 4.2, spec §3.4, §5, §8.1).
//!
//! One row per `(user_id, date, test_type)`. `result_enc` is sealed with the user's DEK.

use crate::crypto::{Dek, ServerKeys};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply, read_context};
use api_types::{TestLog, TestLogPut, TestResult, TestType};
use chrono::NaiveDate;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

const RESULT_COL: &str = "test_logs.result_enc";
const MAX_RANGE_DAYS: i64 = 400;

/// Live test logs with `from <= date <= to`, oldest first.
pub async fn range(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> ApiResult<Vec<TestLog>> {
    if to < from || (to - from).num_days() >= MAX_RANGE_DAYS {
        return Err(ApiError::client(400, "Invalid Date Range"));
    }
    let tx = as_user(client, user).await?;
    let (dek, _) = read_context(&tx, keys, user).await?;
    let rows = tx
        .query_typed(
            "select date, test_type, result_enc, version from test_logs \
             where user_id = $1 and deleted_at is null and date between $2 and $3 \
             order by date, test_type",
            &[(&user, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    tx.commit().await?;
    rows.iter().map(|r| test_log(r, &dek, user)).collect()
}

/// Replaces the test log of `(date, body.kind)`. `if_match` is `"0"` when creating.
pub async fn put(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    date: NaiveDate,
    if_match: i32,
    idem: Option<&Idempotency>,
    body: &TestLogPut,
) -> ApiResult<Reply> {
    if !body.result.valid_for(body.kind) {
        return Err(ApiError::client(422, "Invalid Test Result"));
    }
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    if date > utx.today {
        return Err(ApiError::client(422, "Date In Future"));
    }
    let kind_str = body.kind.as_str();
    let existing = existing_version(&utx.tx, user, date, kind_str).await?;
    if existing.unwrap_or(0) != if_match {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    let result_enc = utx
        .dek
        .encrypt(user, RESULT_COL, body.result.as_str().as_bytes())?;
    let rows = utx
        .tx
        .query_typed(
            "insert into test_logs (user_id, date, test_type, result_enc) \
             values ($1, $2, $3, $4) \
             on conflict (user_id, date, test_type) do update set result_enc = excluded.result_enc, \
             deleted_at = null, version = test_logs.version + 1 \
             returning date, test_type, result_enc, version",
            &[
                (&user, Type::UUID),
                (&date, Type::DATE),
                (&kind_str, Type::TEXT),
                (&result_enc, Type::BYTEA),
            ],
        )
        .await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::Internal("no row returned".into()))?;
    let log = test_log(row, &utx.dek, user)?;
    let status = if existing.is_some() { 200 } else { 201 };
    let reply = Reply::json(status, &log, Some(log.version))?;
    write::finish(utx, idem, reply).await
}

/// Soft delete, so `/snapshot` can send the tombstone.
pub async fn delete(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    date: NaiveDate,
    kind: TestType,
    if_match: i32,
    idem: Option<&Idempotency>,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    let kind_str = kind.as_str();
    let existing = existing_version(&utx.tx, user, date, kind_str).await?;
    let Some(version) = existing else {
        return Err(ApiError::client(404, "Test Log Not Found"));
    };
    if version != if_match {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    utx.tx
        .execute_typed(
            "update test_logs set deleted_at = now(), result_enc = null, version = version + 1 \
             where user_id = $1 and date = $2 and test_type = $3",
            &[
                (&user, Type::UUID),
                (&date, Type::DATE),
                (&kind_str, Type::TEXT),
            ],
        )
        .await?;
    write::finish(utx, idem, Reply::no_content()).await
}

/// Dates of positive or peak LH tests for `user`, oldest first, shaped for `cycle-engine`.
pub(crate) async fn lh_positives(
    tx: &Transaction<'_>,
    dek: &Dek,
    user: Uuid,
) -> ApiResult<Vec<NaiveDate>> {
    let rows = tx
        .query_typed(
            "select date, test_type, result_enc, version from test_logs \
             where user_id = $1 and test_type = 'lh' and deleted_at is null order by date",
            &[(&user, Type::UUID)],
        )
        .await?;
    let mut dates = Vec::new();
    for r in &rows {
        let log = test_log(r, dek, user)?;
        if matches!(log.result, TestResult::Positive | TestResult::Peak) {
            dates.push(log.date);
        }
    }
    Ok(dates)
}

async fn existing_version(
    tx: &Transaction<'_>,
    user: Uuid,
    date: NaiveDate,
    kind_str: &str,
) -> ApiResult<Option<i32>> {
    let rows = tx
        .query_typed(
            "select version from test_logs \
             where user_id = $1 and date = $2 and test_type = $3 and deleted_at is null",
            &[
                (&user, Type::UUID),
                (&date, Type::DATE),
                (&kind_str, Type::TEXT),
            ],
        )
        .await?;
    Ok(rows.first().map(|r| r.get(0)))
}

pub(crate) fn test_log(row: &Row, dek: &Dek, user: Uuid) -> ApiResult<TestLog> {
    let kind_str: String = row.get(1);
    let kind = TestType::parse(&kind_str)
        .ok_or_else(|| ApiError::Internal(format!("test_logs.test_type: {kind_str}")))?;
    let result_enc: Vec<u8> = row.get(2);
    let result_bytes = dek.decrypt(user, RESULT_COL, &result_enc)?;
    let result_str = std::str::from_utf8(&result_bytes)
        .map_err(|e| ApiError::Internal(format!("test_logs.result_enc: {e}")))?;
    let result = TestResult::parse(result_str)
        .ok_or_else(|| ApiError::Internal(format!("test_logs.result_enc: {result_str}")))?;
    Ok(TestLog {
        date: row.get(0),
        kind,
        result,
        version: row.get(3),
    })
}
