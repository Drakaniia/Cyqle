//! `/v1/bbt`: basal body temperature logs (roadmap Epic 4.1, spec §3.4, §5, §8.1).
//!
//! Always stored in °C inside `temp_enc`; °C/°F is a display preference in `users.units`.
//! Each sensitive column (`temp_enc`, `time_enc`, `disturbed_enc`) is sealed with its own AAD.

use crate::crypto::{Dek, ServerKeys};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply, read_context};
use api_types::{BbtLog, BbtLogPut};
use cycle_engine::BbtReading;
use jiff::civil::Date;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

pub(crate) const TEMP_COL: &str = "bbt_logs.temp_enc";
pub(crate) const TIME_COL: &str = "bbt_logs.time_enc";
pub(crate) const DISTURBED_COL: &str = "bbt_logs.disturbed_enc";
const MAX_RANGE_DAYS: i64 = 400;
const MIN_CELSIUS: f64 = 34.0;
const MAX_CELSIUS: f64 = 42.0;

/// Live BBT logs with `from <= date <= to`, oldest first.
pub async fn range(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    from: Date,
    to: Date,
) -> ApiResult<Vec<BbtLog>> {
    if to < from || i64::from((to - from).get_days()) >= MAX_RANGE_DAYS {
        return Err(ApiError::client(400, "Invalid Date Range"));
    }
    let tx = as_user(client, user).await?;
    let (dek, _) = read_context(&tx, keys, user).await?;
    let rows = tx
        .query_typed(
            "select date, temp_enc, time_enc, disturbed_enc, version from bbt_logs \
             where user_id = $1 and deleted_at is null and date between $2 and $3 order by date",
            &[(&user, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    tx.commit().await?;
    rows.iter().map(|r| bbt_log(r, &dek, user)).collect()
}

/// Replaces the BBT reading of `date`. `if_match` is `"0"` when creating a new day.
pub async fn put(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    date: Date,
    if_match: i32,
    idem: Option<&Idempotency>,
    body: &BbtLogPut,
) -> ApiResult<Reply> {
    validate(body)?;
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    if date > utx.today {
        return Err(ApiError::client(422, "Date In Future"));
    }
    let existing = existing_version(&utx.tx, user, date).await?;
    if existing.unwrap_or(0) != if_match {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    let temp_enc = utx
        .dek
        .encrypt(user, TEMP_COL, &body.celsius.to_le_bytes())?;
    let time_enc = body
        .time
        .as_deref()
        .map(|t| utx.dek.encrypt(user, TIME_COL, t.as_bytes()))
        .transpose()?;
    let disturbed_enc = utx
        .dek
        .encrypt(user, DISTURBED_COL, &[u8::from(body.disturbed)])?;
    let rows = utx
        .tx
        .query_typed(
            "insert into bbt_logs (user_id, date, temp_enc, time_enc, disturbed_enc) \
             values ($1, $2, $3, $4, $5) \
             on conflict (user_id, date) do update set temp_enc = excluded.temp_enc, \
             time_enc = excluded.time_enc, disturbed_enc = excluded.disturbed_enc, \
             deleted_at = null, version = bbt_logs.version + 1 \
             returning date, temp_enc, time_enc, disturbed_enc, version",
            &[
                (&user, Type::UUID),
                (&date, Type::DATE),
                (&temp_enc, Type::BYTEA),
                (&time_enc, Type::BYTEA),
                (&disturbed_enc, Type::BYTEA),
            ],
        )
        .await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::Internal("no row returned".into()))?;
    let log = bbt_log(row, &utx.dek, user)?;
    let status = if existing.is_some() { 200 } else { 201 };
    let reply = Reply::json(status, &log, Some(log.version))?;
    write::finish(utx, idem, reply).await
}

/// Soft delete, so `/snapshot` can send the tombstone.
pub async fn delete(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    date: Date,
    if_match: i32,
    idem: Option<&Idempotency>,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    let existing = existing_version(&utx.tx, user, date).await?;
    let Some(version) = existing else {
        return Err(ApiError::client(404, "BBT Log Not Found"));
    };
    if version != if_match {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    utx.tx
        .execute_typed(
            "update bbt_logs set deleted_at = now(), temp_enc = null, time_enc = null, \
             disturbed_enc = null, version = version + 1 where user_id = $1 and date = $2",
            &[(&user, Type::UUID), (&date, Type::DATE)],
        )
        .await?;
    write::finish(utx, idem, Reply::no_content()).await
}

/// All live BBT readings for `user`, oldest first, shaped for `cycle-engine`.
pub(crate) async fn readings(
    tx: &Transaction<'_>,
    dek: &Dek,
    user: Uuid,
) -> ApiResult<Vec<BbtReading>> {
    let rows = tx
        .query_typed(
            "select date, temp_enc, time_enc, disturbed_enc, version from bbt_logs \
             where user_id = $1 and deleted_at is null order by date",
            &[(&user, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let log = bbt_log(r, dek, user)?;
            Ok(BbtReading {
                date: log.date,
                celsius: log.celsius,
                disturbed: log.disturbed,
            })
        })
        .collect()
}

async fn existing_version(tx: &Transaction<'_>, user: Uuid, date: Date) -> ApiResult<Option<i32>> {
    let rows = tx
        .query_typed(
            "select version from bbt_logs where user_id = $1 and date = $2 and deleted_at is null",
            &[(&user, Type::UUID), (&date, Type::DATE)],
        )
        .await?;
    Ok(rows.first().map(|r| r.get(0)))
}

fn validate(body: &BbtLogPut) -> ApiResult<()> {
    if !body.celsius.is_finite() || !(MIN_CELSIUS..=MAX_CELSIUS).contains(&body.celsius) {
        return Err(ApiError::client(422, "Invalid Temperature"));
    }
    if let Some(time) = &body.time
        && !is_hhmm(time)
    {
        return Err(ApiError::client(422, "Invalid Time"));
    }
    Ok(())
}

fn is_hhmm(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return false;
    }
    let Ok(h) = s[0..2].parse::<u8>() else {
        return false;
    };
    let Ok(m) = s[3..5].parse::<u8>() else {
        return false;
    };
    h < 24 && m < 60
}

pub(crate) fn bbt_log(row: &Row, dek: &Dek, user: Uuid) -> ApiResult<BbtLog> {
    let temp_enc: Vec<u8> = row.get(1);
    let temp_bytes = dek.decrypt(user, TEMP_COL, &temp_enc)?;
    let arr: [u8; 8] = temp_bytes
        .try_into()
        .map_err(|_| ApiError::Internal("bbt_logs.temp_enc: bad length".into()))?;
    let celsius = f64::from_le_bytes(arr);

    let time_enc: Option<Vec<u8>> = row.get(2);
    let time = time_enc
        .map(|sealed| {
            String::from_utf8(dek.decrypt(user, TIME_COL, &sealed)?)
                .map_err(|e| ApiError::Internal(format!("bbt_logs.time_enc: {e}")))
        })
        .transpose()?;

    let disturbed_enc: Vec<u8> = row.get(3);
    let dist_bytes = dek.decrypt(user, DISTURBED_COL, &disturbed_enc)?;
    let disturbed = match dist_bytes.as_slice() {
        [0] => false,
        [1] => true,
        _ => {
            return Err(ApiError::Internal(
                "bbt_logs.disturbed_enc: bad flag".into(),
            ));
        }
    };

    Ok(BbtLog {
        date: row.get(0),
        celsius,
        time,
        disturbed,
        version: row.get(4),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_checks_temp_bounds_and_time() {
        assert!(
            validate(&BbtLogPut {
                celsius: 36.45,
                time: Some("06:30".into()),
                disturbed: false,
            })
            .is_ok()
        );
        for bad in [
            BbtLogPut {
                celsius: 33.9,
                time: None,
                disturbed: false,
            },
            BbtLogPut {
                celsius: 42.1,
                time: None,
                disturbed: false,
            },
            BbtLogPut {
                celsius: f64::NAN,
                time: None,
                disturbed: false,
            },
            BbtLogPut {
                celsius: 36.5,
                time: Some("24:00".into()),
                disturbed: false,
            },
            BbtLogPut {
                celsius: 36.5,
                time: Some("6:30".into()),
                disturbed: false,
            },
        ] {
            assert!(validate(&bad).is_err(), "{bad:?}");
        }
    }
}
