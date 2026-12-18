//! `/v1/life-stages`: dated life-stage history (roadmap Epic 5.1, spec §3.6, §5).

use crate::crypto::ServerKeys;
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply};
use api_types::{LifeStage, LifeStageCreate, LifeStageEntry};
use chrono::NaiveDate;
use cycle_engine::{Mode, Stage};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

pub(crate) const COLS: &str = "id, mode, started_on, ended_on, version";

/// Dated life-stage history, oldest first.
pub async fn list(client: &mut Client, user: Uuid) -> ApiResult<Vec<LifeStageEntry>> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            &format!(
                "select {COLS} from life_stages where user_id = $1 and deleted_at is null \
                 order by started_on asc, id asc"
            ),
            &[(&user, Type::UUID)],
        )
        .await?;
    tx.commit().await?;
    rows.iter().map(entry).collect()
}

/// Switches the user's life stage starting on `body.started_on` (default: user's local today).
pub async fn create(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    idem: Option<&Idempotency>,
    body: &LifeStageCreate,
) -> ApiResult<Reply> {
    if body.mode == LifeStage::Pregnancy {
        return Err(ApiError::client(
            422,
            "Use POST /v1/pregnancy To Start Pregnancy Mode",
        ));
    }
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    let started_on = body.started_on.unwrap_or(utx.today);
    if started_on > utx.today {
        return Err(ApiError::client(422, "Date In Future"));
    }
    let active_preg = utx
        .tx
        .query_typed(
            "select 1 from pregnancies where user_id = $1 and outcome = 'ongoing' \
             and deleted_at is null limit 1",
            &[(&user, Type::UUID)],
        )
        .await?;
    if !active_preg.is_empty() {
        return Err(ApiError::client(
            409,
            "Active Pregnancy Must Be Ended First",
        ));
    }
    let created = transition(&utx.tx, user, body.mode, started_on, false).await?;
    let reply = Reply::json(201, &created, Some(created.version))?;
    write::finish(utx, idem, reply).await
}

/// Closes any open life stage and starts `mode` on `started_on`.
/// When `preserve_previous` is false and the latest open stage started on the exact same date,
/// updates it in place so same-day mode switches do not leave zero-day rows.
pub(crate) async fn transition(
    tx: &Transaction<'_>,
    user: Uuid,
    mode: LifeStage,
    started_on: NaiveDate,
    preserve_previous: bool,
) -> ApiResult<LifeStageEntry> {
    let latest = tx
        .query_typed(
            &format!(
                "select {COLS} from life_stages where user_id = $1 and deleted_at is null \
                 order by started_on desc, id desc limit 1"
            ),
            &[(&user, Type::UUID)],
        )
        .await?;
    if let Some(row) = latest.first() {
        let prev = entry(row)?;
        if started_on < prev.started_on {
            return Err(ApiError::client(422, "Start Before Current Stage"));
        }
        let prev_id = Uuid::parse_str(&prev.id)
            .map_err(|e| ApiError::Internal(format!("life_stages.id: {e}")))?;
        if !preserve_previous && prev.ended_on.is_none() && prev.started_on == started_on {
            let rows = tx
                .query_typed(
                    &format!(
                        "update life_stages set mode = $2, version = version + 1, \
                         updated_at = now() where id = $1 returning {COLS}"
                    ),
                    &[(&prev_id, Type::UUID), (&mode.as_str(), Type::TEXT)],
                )
                .await?;
            return entry(first(&rows)?);
        }
        if prev.ended_on.is_none() {
            tx.execute_typed(
                "update life_stages set ended_on = $2, version = version + 1, updated_at = now() \
                 where id = $1",
                &[(&prev_id, Type::UUID), (&started_on, Type::DATE)],
            )
            .await?;
        }
    }
    let rows = tx
        .query_typed(
            &format!(
                "insert into life_stages (user_id, mode, started_on) values ($1, $2, $3) \
                 returning {COLS}"
            ),
            &[
                (&user, Type::UUID),
                (&mode.as_str(), Type::TEXT),
                (&started_on, Type::DATE),
            ],
        )
        .await?;
    entry(first(&rows)?)
}

/// Dated stages for `cycle-engine`, oldest first.
pub async fn engine_stages(tx: &Transaction<'_>, user: Uuid) -> ApiResult<Vec<Stage>> {
    let rows = tx
        .query_typed(
            "select ls.mode, ls.started_on, p.lmp_date, p.due_override \
             from life_stages ls \
             left join pregnancies p on p.life_stage_id = ls.id and p.deleted_at is null \
             where ls.user_id = $1 and ls.deleted_at is null \
             order by ls.started_on asc, ls.id asc",
            &[(&user, Type::UUID)],
        )
        .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let mode_str: String = row.get(0);
        let since: NaiveDate = row.get(1);
        let lmp: Option<NaiveDate> = row.get(2);
        let due_override: Option<NaiveDate> = row.get(3);
        let mode = match LifeStage::parse(&mode_str) {
            Some(LifeStage::Period) => Mode::Period,
            Some(LifeStage::Ttc) => Mode::TryingToConceive,
            Some(LifeStage::Perimenopause) => Mode::Perimenopause,
            Some(LifeStage::Pregnancy) => match lmp {
                Some(lmp) => Mode::Pregnancy { lmp, due_override },
                None => Mode::Period,
            },
            None => return Err(ApiError::Internal(format!("life_stages.mode: {mode_str}"))),
        };
        out.push(Stage { since, mode });
    }
    Ok(out)
}

pub(crate) fn entry(row: &Row) -> ApiResult<LifeStageEntry> {
    let mode_str: String = row.get(1);
    let mode = LifeStage::parse(&mode_str)
        .ok_or_else(|| ApiError::Internal(format!("life_stages.mode: {mode_str}")))?;
    Ok(LifeStageEntry {
        id: row.get::<_, Uuid>(0).to_string(),
        mode,
        started_on: row.get(2),
        ended_on: row.get(3),
        version: row.get(4),
    })
}

fn first(rows: &[Row]) -> ApiResult<&Row> {
    rows.first()
        .ok_or_else(|| ApiError::Internal("no row returned".into()))
}
