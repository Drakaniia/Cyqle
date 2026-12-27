//! `/v1/logs`: day logs (roadmap Epic 3.2, spec §3.1, §3.2, §5).
//!
//! `flow` is a plain column; the rest (`DayData`) is sealed with the user's DEK. Writes check
//! `If-Match` against the row version. A mismatch is a 409 carrying the server's copy, so the app
//! can ask "keep mine or theirs" (spec §5). `If-Match: "0"` means "I think there is no log yet".

use crate::crypto::{Dek, ServerKeys};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply, read_context};
use api_types::{DayData, DayLog, DayLogConflict, DayLogPut, Flow};
use jiff::civil::Date;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

pub(crate) const COLUMN: &str = "day_logs.data_enc";
/// The widest range one `GET` serves: about 13 months of logs.
const MAX_RANGE_DAYS: i64 = 400;
const MAX_SYMPTOMS: usize = 100;
const MAX_TAGS: usize = 30;
const MAX_TAG_CHARS: usize = 40;
const MAX_NOTE_CHARS: usize = 2000;

/// Live logs with `from <= date <= to`, oldest first.
pub async fn range(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    from: Date,
    to: Date,
) -> ApiResult<Vec<DayLog>> {
    if to < from || i64::from((to - from).get_days()) >= MAX_RANGE_DAYS {
        return Err(ApiError::client(400, "Invalid Date Range"));
    }
    let tx = as_user(client, user).await?;
    let (dek, _) = read_context(&tx, keys, user).await?;
    let rows = tx
        .query_typed(
            "select date, flow, data_enc, version from day_logs \
             where user_id = $1 and deleted_at is null and date between $2 and $3 order by date",
            &[(&user, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    tx.commit().await?;
    rows.iter().map(|r| day_log(r, &dek, user)).collect()
}

/// Replaces the log of `date`. Creates it when `if_match` is 0 and none exists.
pub async fn put(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    date: Date,
    if_match: i32,
    idem: Option<&Idempotency>,
    body: &DayLogPut,
) -> ApiResult<Reply> {
    validate(&body.data)?;
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    if date > utx.today {
        return Err(ApiError::client(422, "Date In Future"));
    }
    let existing = load(&utx.tx, &utx.dek, user, date).await?;
    if let Some(conflict) = conflict(&existing, if_match)? {
        return Ok(conflict);
    }
    let data_enc = if body.data.is_empty() {
        None
    } else {
        let json = serde_json::to_vec(&body.data).map_err(|e| ApiError::Internal(e.to_string()))?;
        Some(utx.dek.encrypt(user, COLUMN, &json)?)
    };
    let flow = body.flow.map(Flow::as_str);
    // A tombstoned row comes back to life with a version above the one the client last saw.
    let rows = utx
        .tx
        .query_typed(
            "insert into day_logs (user_id, date, flow, data_enc) values ($1, $2, $3, $4) \
             on conflict (user_id, date) do update set flow = excluded.flow, \
             data_enc = excluded.data_enc, deleted_at = null, version = day_logs.version + 1 \
             returning date, flow, data_enc, version",
            &[
                (&user, Type::UUID),
                (&date, Type::DATE),
                (&flow, Type::TEXT),
                (&data_enc, Type::BYTEA),
            ],
        )
        .await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::Internal("no row returned".into()))?;
    let log = day_log(row, &utx.dek, user)?;
    crate::cycles::sync_from_flow(&utx.tx, user, date, body.flow).await?;
    let status = if existing.is_some() { 200 } else { 201 };
    let reply = Reply::json(status, &log, Some(log.version))?;
    write::finish(utx, idem, reply).await
}

/// Soft delete, so `/snapshot` can send the tombstone (Epic 3.5).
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
    let existing = load(&utx.tx, &utx.dek, user, date).await?;
    if existing.is_none() {
        return Err(ApiError::client(404, "Log Not Found"));
    }
    if let Some(conflict) = conflict(&existing, if_match)? {
        return Ok(conflict);
    }
    utx.tx
        .execute_typed(
            "update day_logs set deleted_at = now(), flow = null, data_enc = null, \
             version = version + 1 where user_id = $1 and date = $2",
            &[(&user, Type::UUID), (&date, Type::DATE)],
        )
        .await?;
    write::finish(utx, idem, Reply::no_content()).await
}

/// The live log of `date`, if any.
async fn load(
    tx: &Transaction<'_>,
    dek: &Dek,
    user: Uuid,
    date: Date,
) -> ApiResult<Option<DayLog>> {
    let rows = tx
        .query_typed(
            "select date, flow, data_enc, version from day_logs \
             where user_id = $1 and date = $2 and deleted_at is null",
            &[(&user, Type::UUID), (&date, Type::DATE)],
        )
        .await?;
    rows.first().map(|r| day_log(r, dek, user)).transpose()
}

/// The 409 reply when the client's version is not the server's (0 stands for "no log").
fn conflict(existing: &Option<DayLog>, if_match: i32) -> ApiResult<Option<Reply>> {
    let version = existing.as_ref().map_or(0, |l| l.version);
    if version == if_match {
        return Ok(None);
    }
    let body = DayLogConflict {
        kind: "about:blank".into(),
        title: "Edit Conflict".into(),
        status: 409,
        current: existing.clone(),
    };
    Reply::json(409, &body, None).map(Some)
}

fn validate(data: &DayData) -> ApiResult<()> {
    let bad = data.symptoms.len() > MAX_SYMPTOMS
        || !data.symptoms.iter().all(|k| is_catalog_key(k))
        || data.tags.len() > MAX_TAGS
        || data
            .tags
            .iter()
            .any(|t| t.trim().is_empty() || t.chars().count() > MAX_TAG_CHARS)
        || data
            .note
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NOTE_CHARS);
    if bad {
        Err(ApiError::client(422, "Invalid Day Log"))
    } else {
        Ok(())
    }
}

/// Same shape as the `symptom_catalog.key` check. Unknown but well-formed keys are kept, so an
/// app with a newer catalog can still write.
fn is_catalog_key(k: &str) -> bool {
    let mut chars = k.chars();
    k.len() <= 64
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Dates with fertile cervical mucus (`watery` or `egg_white`) on or after `since`.
pub(crate) async fn fertile_mucus(
    tx: &Transaction<'_>,
    dek: &Dek,
    user: Uuid,
    since: Option<Date>,
) -> ApiResult<Vec<Date>> {
    let Some(since) = since else {
        return Ok(Vec::new());
    };
    let rows = tx
        .query_typed(
            "select date, flow, data_enc, version from day_logs \
             where user_id = $1 and deleted_at is null and data_enc is not null and date >= $2 \
             order by date",
            &[(&user, Type::UUID), (&since, Type::DATE)],
        )
        .await?;
    let mut dates = Vec::new();
    for row in &rows {
        let log = day_log(row, dek, user)?;
        if log.data.mucus.is_some_and(api_types::Mucus::is_fertile) {
            dates.push(log.date);
        }
    }
    Ok(dates)
}

pub(crate) fn day_log(row: &Row, dek: &Dek, user: Uuid) -> ApiResult<DayLog> {
    let flow: Option<String> = row.get(1);
    let data_enc: Option<Vec<u8>> = row.get(2);
    let data = match data_enc {
        Some(sealed) => serde_json::from_slice(&dek.decrypt(user, COLUMN, &sealed)?)
            .map_err(|e| ApiError::Internal(format!("day_logs.data_enc: {e}")))?,
        None => DayData::default(),
    };
    Ok(DayLog {
        date: row.get(0),
        flow: flow
            .map(|f| {
                Flow::parse(&f).ok_or_else(|| ApiError::Internal(format!("day_logs.flow: {f}")))
            })
            .transpose()?,
        data,
        version: row.get(3),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_limits_keys_tags_and_note() {
        let ok = DayData {
            symptoms: vec!["cramps".into(), "mood_swings".into()],
            tags: vec!["travel".into()],
            note: Some("x".repeat(MAX_NOTE_CHARS)),
            ..Default::default()
        };
        assert!(validate(&ok).is_ok());
        for bad in [
            DayData {
                symptoms: vec!["Cramps".into()],
                ..Default::default()
            },
            DayData {
                symptoms: vec!["".into()],
                ..Default::default()
            },
            DayData {
                tags: vec!["  ".into()],
                ..Default::default()
            },
            DayData {
                tags: vec!["t".repeat(MAX_TAG_CHARS + 1)],
                ..Default::default()
            },
            DayData {
                note: Some("x".repeat(MAX_NOTE_CHARS + 1)),
                ..Default::default()
            },
        ] {
            assert!(validate(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn conflict_compares_versions_with_zero_for_absent() {
        assert!(conflict(&None, 0).unwrap().is_none());
        assert_eq!(conflict(&None, 3).unwrap().unwrap().status, 409);
        let log = DayLog {
            date: Date::new(2026, 1, 1).unwrap(),
            flow: None,
            data: DayData::default(),
            version: 2,
        };
        assert!(conflict(&Some(log.clone()), 2).unwrap().is_none());
        let reply = conflict(&Some(log), 1).unwrap().unwrap();
        assert!(reply.body.unwrap().contains("\"version\":2"));
    }
}
