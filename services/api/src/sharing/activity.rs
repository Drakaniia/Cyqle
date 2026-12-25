//! Partner writes use the same owner lock and date rules as personal cycle writes.
use crate::{
    crypto::ServerKeys,
    cycles,
    db::as_user,
    error::{ApiError, ApiResult},
    write,
};
use api_types::{CheckIn, PartnerEdit, PartnerPeriod, PeriodTarget, ShareAction};
use jiff::civil::Date;
use tokio_postgres::{Client, Row, Transaction, types::Type};
use uuid::Uuid;

fn missing() -> ApiError {
    ApiError::client(404, "Share Not Found")
}
fn stale() -> ApiError {
    ApiError::client(409, "Period Changed")
}
fn uuid(raw: &str) -> ApiResult<Uuid> {
    Uuid::try_parse(raw).map_err(|_| missing())
}

pub async fn act(
    client: &mut Client,
    keys: &ServerKeys,
    actor: Uuid,
    action: &ShareAction,
) -> ApiResult<()> {
    match action {
        ShareAction::CheckIn { grant_id } | ShareAction::Acknowledge { grant_id } => {
            let tx = as_user(client, actor).await?;
            let sql = if matches!(action, ShareAction::CheckIn { .. }) {
                "update share_grants set check_in_at=now(), acknowledged_at=null
                 where id=$1 and partner_id=$2 and revoked_at is null
                 and (check_in_at is null or (acknowledged_at is not null and check_in_at < now()-interval '1 day'))"
            } else {
                "update share_grants set acknowledged_at=now() where id=$1 and owner_id=$2
                 and revoked_at is null and check_in_at is not null and acknowledged_at is null"
            };
            if tx
                .execute_typed(sql, &[(&uuid(grant_id)?, Type::UUID), (&actor, Type::UUID)])
                .await?
                == 0
            {
                return Err(ApiError::client(409, "Check In Unavailable"));
            }
            tx.commit().await?;
        }
        ShareAction::SavePeriod {
            owner_id,
            grant_id,
            target,
            start,
            end,
        } => {
            let owner = uuid(owner_id)?;
            let grant = uuid(grant_id)?;
            // Verify before locking an owner's account, then hold the grant through commit.
            let tx = as_user(client, actor).await?;
            authorize(&tx, actor, owner, grant).await?;
            tx.commit().await?;
            let write::Begin::Write(utx) = write::begin(client, keys, owner, None).await? else {
                return Err(ApiError::Internal("unexpected replay".into()));
            };
            authorize(&utx.tx, actor, owner, grant).await?;
            save(&utx, grant, target.as_ref(), *start, *end).await?;
            utx.tx.commit().await?;
        }
        ShareAction::Undo { edit_id } => {
            let write::Begin::Write(utx) = write::begin(client, keys, actor, None).await? else {
                return Err(ApiError::Internal("unexpected replay".into()));
            };
            undo(&utx, uuid(edit_id)?).await?;
            utx.tx.commit().await?;
        }
    }
    Ok(())
}

async fn authorize(tx: &Transaction<'_>, actor: Uuid, owner: Uuid, grant: Uuid) -> ApiResult<()> {
    let rows = tx
        .query_typed(
            "select 1 from share_grants where id=$1 and partner_id=$2 and owner_id=$3
        and revoked_at is null and scopes @> array['period_dates','edit_periods'] for share",
            &[
                (&grant, Type::UUID),
                (&actor, Type::UUID),
                (&owner, Type::UUID),
            ],
        )
        .await?;
    if rows.is_empty() {
        return Err(missing());
    }
    Ok(())
}

pub(super) async fn editable(tx: &Transaction<'_>, owner: Uuid) -> ApiResult<Vec<Row>> {
    Ok(tx
        .query_typed(
            &format!(
                "select {} from cycles where user_id=$1 and deleted_at is null
        and not excluded order by start_date desc limit {}",
                cycles::COLS,
                super::MAX_PARTNER_PERIODS
            ),
            &[(&owner, Type::UUID)],
        )
        .await?)
}

async fn save(
    utx: &write::UserTx<'_>,
    grant: Uuid,
    target: Option<&PeriodTarget>,
    start: Date,
    end: Option<Date>,
) -> ApiResult<()> {
    let tx = &utx.tx;
    let owner = utx.user;
    let (id, old_start, old_end) = if let Some(target) = target {
        let id = uuid(&target.id)?;
        let rows = editable(tx, owner).await?;
        let row = rows
            .iter()
            .find(|r| r.get::<_, Uuid>(0) == id && r.get::<_, i32>(6) == target.version)
            .ok_or_else(stale)?;
        let prior: Date = row.get(1);
        let last: Option<Date> = row.get(2);
        if (prior, last) == (start, end) {
            return Ok(());
        }
        (Some(id), Some(prior), last)
    } else {
        (None, None, None)
    };
    cycles::check(tx, owner, id, start, end, utx.today).await?;
    let (sql, key) = match id {
        Some(id) => (
            "update cycles set start_date=$2,end_date=$3,version=version+1 where id=$1 returning id,version",
            id,
        ),
        None => (
            "insert into cycles(user_id,start_date,end_date) values($1,$2,$3) returning id,version",
            owner,
        ),
    };
    let rows = tx
        .query_typed(
            sql,
            &[(&key, Type::UUID), (&start, Type::DATE), (&end, Type::DATE)],
        )
        .await?;
    let row = rows.first().ok_or_else(stale)?;
    tx.execute_typed("insert into partner_edits(owner_id,grant_id,cycle_id,previous_start,previous_end,start_date,end_date,applied_version)
        values($1,$2,$3,$4,$5,$6,$7,$8)",&[(&owner,Type::UUID),(&grant,Type::UUID),
        (&row.get::<_,Uuid>(0),Type::UUID),(&old_start,Type::DATE),(&old_end,Type::DATE),
        (&start,Type::DATE),(&end,Type::DATE),(&row.get::<_,i32>(1),Type::INT4)]).await?;
    Ok(())
}

async fn undo(utx: &write::UserTx<'_>, edit: Uuid) -> ApiResult<()> {
    let tx = &utx.tx;
    let rows=tx.query_typed("select cycle_id,previous_start,previous_end from partner_edits e
        join cycles c on c.id=e.cycle_id and c.user_id=e.owner_id
        where e.id=$1 and e.owner_id=$2 and undone_at is null and c.deleted_at is null and c.version=e.applied_version",
        &[(&edit,Type::UUID),(&utx.user,Type::UUID)]).await?;
    let row = rows.first().ok_or_else(stale)?;
    let id: Uuid = row.get(0);
    if let Some(start) = row.get::<_, Option<Date>>(1) {
        let end: Option<Date> = row.get(2);
        cycles::check(tx, utx.user, Some(id), start, end, utx.today).await?;
        tx.execute_typed(
            "update cycles set start_date=$2,end_date=$3,version=version+1 where id=$1",
            &[(&id, Type::UUID), (&start, Type::DATE), (&end, Type::DATE)],
        )
        .await?;
    } else {
        tx.execute_typed(
            "update cycles set deleted_at=now(),version=version+1 where id=$1",
            &[(&id, Type::UUID)],
        )
        .await?;
    }
    tx.execute_typed(
        "update partner_edits set undone_at=now() where id=$1",
        &[(&edit, Type::UUID)],
    )
    .await?;
    Ok(())
}

pub(super) async fn history(
    tx: &Transaction<'_>,
    owner: Uuid,
    grant: Option<Uuid>,
) -> ApiResult<Vec<PartnerEdit>> {
    let rows = tx
        .query_typed(
            "select e.id,grant_id,previous_start,previous_end,e.start_date,e.end_date,
        extract(epoch from e.created_at)::bigint,undone_at is not null,
        undone_at is null and c.deleted_at is null and c.version=applied_version
        from partner_edits e join cycles c on c.id=cycle_id
        where e.owner_id=$1 and ($2 is null or (grant_id=$2 and not c.excluded))
        order by e.created_at desc limit 50",
            &[(&owner, Type::UUID), (&grant, Type::UUID)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| PartnerEdit {
            id: r.get::<_, Uuid>(0).to_string(),
            grant_id: r.get::<_, Option<Uuid>>(1).map(|id| id.to_string()),
            previous: r.get::<_, Option<Date>>(2).map(|start| PartnerPeriod {
                target: None,
                start,
                end: r.get(3),
            }),
            period: PartnerPeriod {
                target: None,
                start: r.get(4),
                end: r.get(5),
            },
            created_at: r.get(6),
            undone: r.get(7),
            can_undo: grant.is_none() && r.get(8),
        })
        .collect())
}

pub(super) async fn check_ins(
    tx: &Transaction<'_>,
    owner: Uuid,
    grant: Option<Uuid>,
) -> ApiResult<Vec<CheckIn>> {
    let rows=tx.query_typed("select id, extract(epoch from check_in_at)::bigint, acknowledged_at is not null
        from share_grants where owner_id=$1 and ($2 is null or id=$2) and revoked_at is null and check_in_at is not null",
        &[(&owner,Type::UUID),(&grant,Type::UUID)]).await?;
    Ok(rows
        .iter()
        .map(|r| CheckIn {
            grant_id: r.get::<_, Uuid>(0).to_string(),
            sent_at: r.get(1),
            acknowledged: r.get(2),
        })
        .collect())
}
