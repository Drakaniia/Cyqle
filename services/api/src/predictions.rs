//! `GET /v1/predictions` (roadmap Epic 3.4, spec §6). Maps the user's rows to the engine `Input`
//! and runs the same `predict` the app runs, for the user's local today.
//!
//! BBT, LH tests, life stages and the luteal setting land in Phases 4 and 5; until then they are
//! empty and the engine falls back to calendar estimates.

use crate::crypto::ServerKeys;
use crate::cycles;
use crate::db::as_user;
use crate::error::ApiResult;
use crate::write::read_context;
use api_types::Prediction;
use cycle_engine::{Input, predict};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

pub async fn get(client: &mut Client, keys: &ServerKeys, user: Uuid) -> ApiResult<Prediction> {
    let tx = as_user(client, user).await?;
    let (_, today) = read_context(&tx, keys, user).await?;
    let input = input(&tx, user).await?;
    tx.commit().await?;
    Ok(predict(&input, today))
}

/// The engine input built from the user's rows.
pub async fn input(tx: &Transaction<'_>, user: Uuid) -> ApiResult<Input> {
    let typical = tx
        .query_typed(
            "select typical_cycle_length from users where id = $1",
            &[(&user, Type::UUID)],
        )
        .await?;
    Ok(Input {
        periods: cycles::periods(tx, user).await?,
        bbt: Vec::new(),
        lh_positive: Vec::new(),
        stages: Vec::new(),
        luteal_override: None,
        typical_length: typical
            .first()
            .and_then(|r| r.get::<_, Option<i32>>(0))
            .map(i64::from),
    })
}
