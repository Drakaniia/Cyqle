//! `GET /v1/predictions` (roadmap Epic 3.4, 4.1–4.3, 5.1–5.2, spec §6). Maps the user's rows
//! to the engine `Input` and runs the same `predict` the app runs, for the user's local today.

use crate::crypto::{Dek, ServerKeys};
use crate::db::as_user;
use crate::error::ApiResult;
use crate::write::read_context;
use crate::{bbt, cycles, fertility_tests, life_stages};
use api_types::Prediction;
use cycle_engine::{Input, predict};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

pub async fn get(client: &mut Client, keys: &ServerKeys, user: Uuid) -> ApiResult<Prediction> {
    let tx = as_user(client, user).await?;
    let (dek, today) = read_context(&tx, keys, user).await?;
    let input = input(&tx, &dek, user).await?;
    tx.commit().await?;
    Ok(predict(&input, today))
}

/// The engine input built from the user's rows.
pub async fn input(tx: &Transaction<'_>, dek: &Dek, user: Uuid) -> ApiResult<Input> {
    let user_row = tx
        .query_typed(
            "select typical_cycle_length, luteal_length from users where id = $1",
            &[(&user, Type::UUID)],
        )
        .await?;
    let typical_length = user_row
        .first()
        .and_then(|r| r.get::<_, Option<i32>>(0))
        .map(i64::from);
    let luteal_override = user_row
        .first()
        .and_then(|r| r.get::<_, Option<i32>>(1))
        .map(i64::from);
    let periods = cycles::periods(tx, user).await?;
    let last_start = periods.iter().map(|p| p.start).max();
    Ok(Input {
        periods,
        bbt: bbt::readings(tx, dek, user).await?,
        lh_positive: fertility_tests::lh_positives(tx, dek, user).await?,
        fertile_mucus: crate::logs::fertile_mucus(tx, dek, user, last_start).await?,
        stages: life_stages::engine_stages(tx, user).await?,
        luteal_override,
        typical_length,
    })
}
