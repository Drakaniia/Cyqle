//! `/v1/cycles`: logged periods (roadmap Epic 3.1, spec §3.1, §3.7).
//!
//! Rules, checked under the user-row lock of [`write::begin`]: `end >= start`, nothing in the
//! future (the user's local today), and no two periods share a day. A period with no end
//! occupies only its start day for the overlap check: old periods often have no logged end.

use crate::crypto::ServerKeys;
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply};
use api_types::{Cycle, CycleCreate, CyclePatch, ExcludeReason, Page};
use jiff::civil::Date;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

pub(crate) const COLS: &str =
    "id, start_date, end_date, excluded, exclude_reason, keep_outlier, version";
const MAX_PAGE: i64 = 200;

/// Newest first. `cursor` is the `next` of the previous page.
pub async fn list(
    client: &mut Client,
    user: Uuid,
    cursor: Option<&str>,
    limit: Option<i64>,
) -> ApiResult<Page<Cycle>> {
    let limit = limit.unwrap_or(MAX_PAGE).clamp(1, MAX_PAGE);
    let (after_start, after_id) = match cursor {
        Some(c) => parse_cursor(c).ok_or_else(|| ApiError::client(400, "Invalid Cursor"))?,
        None => (Date::MAX, Uuid::max()),
    };
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            &format!(
                "select {COLS} from cycles where user_id = $1 and deleted_at is null \
                 and (start_date, id) < ($2, $3) order by start_date desc, id desc limit $4"
            ),
            &[
                (&user, Type::UUID),
                (&after_start, Type::DATE),
                (&after_id, Type::UUID),
                (&(limit + 1), Type::INT8),
            ],
        )
        .await?;
    tx.commit().await?;
    let mut items = rows.iter().map(cycle).collect::<ApiResult<Vec<_>>>()?;
    let next = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|c| format!("{}.{}", c.start, c.id))
    } else {
        None
    };
    Ok(Page { items, next })
}

pub async fn create(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    idem: Option<&Idempotency>,
    body: &CycleCreate,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    check(&utx.tx, user, None, body.start, body.end, utx.today).await?;
    let rows = utx
        .tx
        .query_typed(
            &format!(
                "insert into cycles (user_id, start_date, end_date) values ($1, $2, $3) \
                 returning {COLS}"
            ),
            &[
                (&user, Type::UUID),
                (&body.start, Type::DATE),
                (&body.end, Type::DATE),
            ],
        )
        .await?;
    let created = cycle(first(&rows)?)?;
    let reply = Reply::json(201, &created, Some(created.version))?;
    write::finish(utx, idem, reply).await
}

/// Applies `patch` if the cycle is still at `if_match`.
pub async fn patch(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    id: Uuid,
    if_match: i32,
    idem: Option<&Idempotency>,
    patch: &CyclePatch,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    let current = current(&utx.tx, id, if_match).await?;
    let start = patch.start.unwrap_or(current.start);
    let end = patch.end.unwrap_or(current.end);
    let excluded = patch.excluded.unwrap_or(current.excluded);
    // A reason only makes sense on an excluded cycle; including it again clears the reason.
    let reason = excluded
        .then(|| patch.exclude_reason.unwrap_or(current.exclude_reason))
        .flatten()
        .map(ExcludeReason::as_str);
    let keep_outlier = patch.keep_outlier.unwrap_or(current.keep_outlier);
    if (start, end) != (current.start, current.end) {
        check(&utx.tx, user, Some(id), start, end, utx.today).await?;
    }
    let rows = utx
        .tx
        .query_typed(
            &format!(
                "update cycles set start_date = $2, end_date = $3, excluded = $4, \
                 exclude_reason = $5, keep_outlier = $6, version = version + 1 \
                 where id = $1 returning {COLS}"
            ),
            &[
                (&id, Type::UUID),
                (&start, Type::DATE),
                (&end, Type::DATE),
                (&excluded, Type::BOOL),
                (&reason, Type::TEXT),
                (&keep_outlier, Type::BOOL),
            ],
        )
        .await?;
    let updated = cycle(first(&rows)?)?;
    let reply = Reply::json(200, &updated, Some(updated.version))?;
    write::finish(utx, idem, reply).await
}

/// Soft delete, so `/snapshot` can send the tombstone (Epic 3.5).
pub async fn delete(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    id: Uuid,
    if_match: i32,
    idem: Option<&Idempotency>,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    current(&utx.tx, id, if_match).await?;
    utx.tx
        .execute_typed(
            "update cycles set deleted_at = now(), version = version + 1 where id = $1",
            &[(&id, Type::UUID)],
        )
        .await?;
    write::finish(utx, idem, Reply::no_content()).await
}

/// Creates or extends a period when a daily log records bleeding flow (light/medium/heavy).
pub(crate) async fn sync_from_flow(
    tx: &Transaction<'_>,
    user: Uuid,
    date: Date,
    flow: Option<api_types::Flow>,
) -> ApiResult<()> {
    if !flow.is_some_and(api_types::Flow::is_bleeding) {
        return Ok(());
    }
    let rows = tx
        .query_typed(
            &format!(
                "select {COLS} from cycles where user_id = $1 and deleted_at is null \
                 order by start_date"
            ),
            &[(&user, Type::UUID)],
        )
        .await?;
    let existing = rows.iter().map(cycle).collect::<ApiResult<Vec<_>>>()?;
    match api_types::flow_cycle_action(&existing, date, flow) {
        api_types::FlowCycleAction::None => Ok(()),
        api_types::FlowCycleAction::Create { start, end } => {
            tx.execute_typed(
                "insert into cycles (user_id, start_date, end_date) values ($1, $2, $3)",
                &[
                    (&user, Type::UUID),
                    (&start, Type::DATE),
                    (&Some(end), Type::DATE),
                ],
            )
            .await?;
            Ok(())
        }
        api_types::FlowCycleAction::Update { id, start, end } => {
            let cid = Uuid::try_parse(&id)
                .map_err(|e| ApiError::Internal(format!("cycles.id: {e}")))?;
            tx.execute_typed(
                "update cycles set start_date = $2, end_date = $3, version = version + 1 \
                 where id = $1 and user_id = $4 and deleted_at is null",
                &[
                    (&cid, Type::UUID),
                    (&start, Type::DATE),
                    (&end, Type::DATE),
                    (&user, Type::UUID),
                ],
            )
            .await?;
            Ok(())
        }
    }
}

/// Every live period of the user, oldest first, as the engine reads them.
pub async fn periods(tx: &Transaction<'_>, user: Uuid) -> ApiResult<Vec<cycle_engine::Period>> {
    let rows = tx
        .query_typed(
            "select start_date, end_date, excluded, keep_outlier from cycles \
             where user_id = $1 and deleted_at is null order by start_date",
            &[(&user, Type::UUID)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| cycle_engine::Period {
            start: r.get(0),
            end: r.get(1),
            excluded: r.get(2),
            keep_outlier: r.get(3),
        })
        .collect())
}

/// The live cycle `id` at version `if_match`. RLS hides other users' rows, so theirs are 404.
async fn current(tx: &Transaction<'_>, id: Uuid, if_match: i32) -> ApiResult<Cycle> {
    let rows = tx
        .query_typed(
            &format!("select {COLS} from cycles where id = $1 and deleted_at is null"),
            &[(&id, Type::UUID)],
        )
        .await?;
    let current = cycle(
        rows.first()
            .ok_or_else(|| ApiError::client(404, "Cycle Not Found"))?,
    )?;
    if current.version != if_match {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    Ok(current)
}

/// Date rules for a period `[start, end]`, ignoring the cycle `except` (the one being edited).
pub(crate) async fn check(
    tx: &Transaction<'_>,
    user: Uuid,
    except: Option<Uuid>,
    start: Date,
    end: Option<Date>,
    today: Date,
) -> ApiResult<()> {
    if end.is_some_and(|e| e < start) {
        return Err(ApiError::client(422, "End Before Start"));
    }
    if start > today || end.is_some_and(|e| e > today) {
        return Err(ApiError::client(422, "Date In Future"));
    }
    let last = end.unwrap_or(start);
    let clash = tx
        .query_typed(
            "select 1 from cycles where user_id = $1 and deleted_at is null \
             and id is distinct from $2 \
             and start_date <= $4 and coalesce(end_date, start_date) >= $3 limit 1",
            &[
                (&user, Type::UUID),
                (&except, Type::UUID),
                (&start, Type::DATE),
                (&last, Type::DATE),
            ],
        )
        .await?;
    if clash.is_empty() {
        Ok(())
    } else {
        Err(ApiError::client(409, "Overlapping Period"))
    }
}

pub(crate) fn cycle(row: &Row) -> ApiResult<Cycle> {
    let reason: Option<String> = row.get(4);
    Ok(Cycle {
        id: row.get::<_, Uuid>(0).to_string(),
        start: row.get(1),
        end: row.get(2),
        excluded: row.get(3),
        exclude_reason: reason
            .map(|r| {
                ExcludeReason::parse(&r)
                    .ok_or_else(|| ApiError::Internal(format!("cycles.exclude_reason: {r}")))
            })
            .transpose()?,
        keep_outlier: row.get(5),
        version: row.get(6),
    })
}

fn first(rows: &[Row]) -> ApiResult<&Row> {
    rows.first()
        .ok_or_else(|| ApiError::Internal("no row returned".into()))
}

fn parse_cursor(c: &str) -> Option<(Date, Uuid)> {
    let (date, id) = c.split_once('.')?;
    Some((date.parse().ok()?, Uuid::try_parse(id).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trips_and_rejects_junk() {
        let id = Uuid::nil();
        let c = format!("2026-01-05.{id}");
        assert_eq!(parse_cursor(&c), Some((Date::new(2026, 1, 5).unwrap(), id)));
        assert_eq!(parse_cursor("2026-01-05"), None);
        assert_eq!(parse_cursor("x.y"), None);
    }
}
