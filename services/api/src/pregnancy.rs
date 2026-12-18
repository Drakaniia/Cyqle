//! `/v1/pregnancy` and `/v1/pregnancies` (roadmap Epic 5.2, spec §3.5, §5).
//!
//! Starting a pregnancy opens a `pregnancy` life stage so `cycle-engine` pauses cycle predictions.
//! Ending a pregnancy (birth, loss, or ended) closes the stage, transitions to `next_mode`
//! (default `period`), and excludes the affected cycle by default.

use crate::crypto::ServerKeys;
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::life_stages;
use crate::write::{self, Begin, Idempotency, Reply};
use api_types::{
    ExcludeReason, LifeStage, Pregnancy, PregnancyCreate, PregnancyOutcome, PregnancyPatch,
};
use chrono::{Days, NaiveDate};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

pub(crate) const COLS: &str =
    "id, life_stage_id, lmp_date, due_date, due_override, outcome, ended_on, version";
const GESTATION_DAYS: u64 = 280;

/// Pregnancy records, newest first.
pub async fn list(client: &mut Client, user: Uuid) -> ApiResult<Vec<Pregnancy>> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            &format!(
                "select {COLS} from pregnancies where user_id = $1 and deleted_at is null \
                 order by lmp_date desc, id desc"
            ),
            &[(&user, Type::UUID)],
        )
        .await?;
    tx.commit().await?;
    rows.iter().map(pregnancy).collect()
}

/// Starts pregnancy mode and creates the ongoing pregnancy record.
pub async fn create(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    idem: Option<&Idempotency>,
    body: &PregnancyCreate,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    let started_on = body.started_on.unwrap_or(utx.today);
    if started_on > utx.today || body.lmp_date > utx.today {
        return Err(ApiError::client(422, "Date In Future"));
    }
    if body.lmp_date > started_on {
        return Err(ApiError::client(422, "LMP After Start Date"));
    }
    let due_date = effective_due(body.lmp_date, body.due_override)?;

    let existing = utx
        .tx
        .query_typed(
            "select 1 from pregnancies where user_id = $1 and outcome = 'ongoing' \
             and deleted_at is null limit 1",
            &[(&user, Type::UUID)],
        )
        .await?;
    if !existing.is_empty() {
        return Err(ApiError::client(409, "Pregnancy Already Active"));
    }

    let stage =
        life_stages::transition(&utx.tx, user, LifeStage::Pregnancy, started_on, false).await?;
    let stage_id = Uuid::parse_str(&stage.id)
        .map_err(|e| ApiError::Internal(format!("life_stages.id: {e}")))?;
    let rows = utx
        .tx
        .query_typed(
            &format!(
                "insert into pregnancies \
                 (user_id, life_stage_id, lmp_date, due_date, due_override, outcome) \
                 values ($1, $2, $3, $4, $5, 'ongoing') returning {COLS}"
            ),
            &[
                (&user, Type::UUID),
                (&stage_id, Type::UUID),
                (&body.lmp_date, Type::DATE),
                (&due_date, Type::DATE),
                (&body.due_override, Type::DATE),
            ],
        )
        .await?;
    let created = pregnancy(first(&rows)?)?;
    let reply = Reply::json(201, &created, Some(created.version))?;
    write::finish(utx, idem, reply).await
}

/// Updates LMP / due date, or ends an ongoing pregnancy (postpartum / ended transition).
pub async fn patch(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    id: Uuid,
    if_match: i32,
    idem: Option<&Idempotency>,
    patch: &PregnancyPatch,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };
    let current = current(&utx.tx, id, if_match).await?;
    let lmp_date = patch.lmp_date.unwrap_or(current.lmp_date);
    if lmp_date > utx.today {
        return Err(ApiError::client(422, "Date In Future"));
    }
    let due_override = patch.due_override.unwrap_or(current.due_override);
    let due_date = effective_due(lmp_date, due_override)?;

    let outcome = patch.outcome.unwrap_or(current.outcome);
    if current.outcome != PregnancyOutcome::Ongoing && outcome == PregnancyOutcome::Ongoing {
        return Err(ApiError::client(422, "Pregnancy Already Ended"));
    }

    let ending =
        current.outcome == PregnancyOutcome::Ongoing && outcome != PregnancyOutcome::Ongoing;
    let ended_on = if ending {
        let end = patch.ended_on.unwrap_or(utx.today);
        if end < lmp_date || end > utx.today {
            return Err(ApiError::client(422, "Invalid End Date"));
        }
        Some(end)
    } else if let Some(end) = patch.ended_on {
        if outcome == PregnancyOutcome::Ongoing {
            return Err(ApiError::client(
                422,
                "Ongoing Pregnancy Cannot Have End Date",
            ));
        }
        if end < lmp_date || end > utx.today {
            return Err(ApiError::client(422, "Invalid End Date"));
        }
        Some(end)
    } else {
        current.ended_on
    };

    if ending {
        let next_mode = patch.next_mode.unwrap_or(LifeStage::Period);
        if next_mode == LifeStage::Pregnancy {
            return Err(ApiError::client(422, "Invalid Next Mode"));
        }
        let end = ended_on.ok_or_else(|| ApiError::Internal("missing ended_on".into()))?;
        life_stages::transition(&utx.tx, user, next_mode, end, true).await?;

        if patch.exclude_affected_cycle.unwrap_or(true) {
            let reason = if outcome == PregnancyOutcome::Birth {
                ExcludeReason::Postpartum
            } else {
                ExcludeReason::Pregnancy
            };
            exclude_affected_cycle(&utx.tx, user, end, reason).await?;
        }
    }

    let rows = utx
        .tx
        .query_typed(
            &format!(
                "update pregnancies set lmp_date = $2, due_date = $3, due_override = $4, \
                 outcome = $5, ended_on = $6, version = version + 1, updated_at = now() \
                 where id = $1 returning {COLS}"
            ),
            &[
                (&id, Type::UUID),
                (&lmp_date, Type::DATE),
                (&due_date, Type::DATE),
                (&due_override, Type::DATE),
                (&outcome.as_str(), Type::TEXT),
                (&ended_on, Type::DATE),
            ],
        )
        .await?;
    let updated = pregnancy(first(&rows)?)?;
    let reply = Reply::json(200, &updated, Some(updated.version))?;
    write::finish(utx, idem, reply).await
}

/// Excludes the latest non-excluded cycle starting on or before `ended_on` (the cycle spanning
/// the pregnancy), unless the user opted out.
async fn exclude_affected_cycle(
    tx: &Transaction<'_>,
    user: Uuid,
    ended_on: NaiveDate,
    reason: ExcludeReason,
) -> ApiResult<()> {
    let rows = tx
        .query_typed(
            "select id, excluded from cycles where user_id = $1 and deleted_at is null \
             and start_date <= $2 order by start_date desc limit 1",
            &[(&user, Type::UUID), (&ended_on, Type::DATE)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(());
    };
    let excluded: bool = row.get(1);
    if excluded {
        return Ok(());
    }
    let cycle_id: Uuid = row.get(0);
    tx.execute_typed(
        "update cycles set excluded = true, exclude_reason = $2, version = version + 1 \
         where id = $1",
        &[(&cycle_id, Type::UUID), (&reason.as_str(), Type::TEXT)],
    )
    .await?;
    Ok(())
}

fn effective_due(lmp: NaiveDate, due_override: Option<NaiveDate>) -> ApiResult<NaiveDate> {
    let due = match due_override {
        Some(d) => d,
        None => lmp
            .checked_add_days(Days::new(GESTATION_DAYS))
            .ok_or_else(|| ApiError::client(422, "Invalid LMP Date"))?,
    };
    if due <= lmp {
        return Err(ApiError::client(422, "Due Date Must Follow LMP"));
    }
    Ok(due)
}

async fn current(tx: &Transaction<'_>, id: Uuid, if_match: i32) -> ApiResult<Pregnancy> {
    let rows = tx
        .query_typed(
            &format!("select {COLS} from pregnancies where id = $1 and deleted_at is null"),
            &[(&id, Type::UUID)],
        )
        .await?;
    let current = pregnancy(
        rows.first()
            .ok_or_else(|| ApiError::client(404, "Pregnancy Not Found"))?,
    )?;
    if current.version != if_match {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    Ok(current)
}

pub(crate) fn pregnancy(row: &Row) -> ApiResult<Pregnancy> {
    let outcome_str: String = row.get(5);
    let outcome = PregnancyOutcome::parse(&outcome_str)
        .ok_or_else(|| ApiError::Internal(format!("pregnancies.outcome: {outcome_str}")))?;
    Ok(Pregnancy {
        id: row.get::<_, Uuid>(0).to_string(),
        life_stage_id: row.get::<_, Option<Uuid>>(1).map(|u| u.to_string()),
        lmp_date: row.get(2),
        due_date: row.get(3),
        due_override: row.get(4),
        outcome,
        ended_on: row.get(6),
        version: row.get(7),
    })
}

fn first(rows: &[Row]) -> ApiResult<&Row> {
    rows.first()
        .ok_or_else(|| ApiError::Internal("no row returned".into()))
}
