//! Account-only replacement under the same user lock and revision triggers as normal edits.
use crate::crypto::{ServerKeys, random_uuid};
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply, UserTx};
use crate::{bbt, fertility_tests, logs};
use api_types::TrackingBackup;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::HashMap;
use tokio_postgres::{Client, types::Type};
use uuid::Uuid;

pub async fn replace(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    idem: Option<&Idempotency>,
    mut data: TrackingBackup,
) -> ApiResult<Reply> {
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(tx) => tx,
    };
    data.validate(utx.today)
        .map_err(|message| ApiError::client(422, message))?;
    // Never trust foreign primary keys. Preserve pregnancy links within this file only.
    let mut ids = HashMap::new();
    for stage in &mut data.life_stages {
        let id = random_uuid()?.to_string();
        ids.insert(std::mem::replace(&mut stage.id, id.clone()), id);
    }
    for p in &mut data.pregnancies {
        if let Some(id) = &mut p.life_stage_id {
            *id = ids
                .get(id)
                .ok_or_else(|| ApiError::client(422, "Missing Life Stage"))?
                .clone();
        }
    }
    for table in [
        "cycles",
        "day_logs",
        "bbt_logs",
        "test_logs",
        "pregnancies",
        "life_stages",
    ] {
        utx.tx.query_typed(&format!("update {table} set deleted_at=now(), version=version+1 where user_id=$1 and deleted_at is null"), &[(&user,Type::UUID)]).await?;
    }
    utx.tx.query_typed(
        "update users set typical_cycle_length=$2, luteal_length=$3, units=$4::jsonb, version=version+1 where id=$1",
        &[(&user,Type::UUID),(&data.typical_cycle_length,Type::INT4),(&data.luteal_length,Type::INT4),(&json!(data.units).to_string(),Type::TEXT)]
    ).await?;

    insert(&utx, json!(data.cycles), r#"insert into cycles (user_id,start_date,end_date,excluded,exclude_reason,keep_outlier)
        select $1,"start","end",excluded,exclude_reason,keep_outlier from jsonb_to_recordset($2::jsonb)
        as x("start" date,"end" date,excluded bool,exclude_reason text,keep_outlier bool)"#).await?;
    insert(
        &utx,
        json!(data.life_stages),
        "insert into life_stages (user_id,id,mode,started_on,ended_on)
        select $1,id,mode,started_on,ended_on from jsonb_to_recordset($2::jsonb)
        as x(id uuid,mode text,started_on date,ended_on date)",
    )
    .await?;
    insert(&utx, json!(data.pregnancies), "insert into pregnancies (user_id,life_stage_id,lmp_date,due_date,due_override,outcome,ended_on)
        select $1,life_stage_id,lmp_date,due_date,due_override,outcome,ended_on from jsonb_to_recordset($2::jsonb)
        as x(life_stage_id uuid,lmp_date date,due_date date,due_override date,outcome text,ended_on date)").await?;
    insert_logs(&utx, &data).await?;
    write::finish(utx, idem, Reply::no_content()).await
}

async fn insert_logs(utx: &UserTx<'_>, data: &TrackingBackup) -> ApiResult<()> {
    let seal = |column: &str, value: &[u8]| {
        utx.dek
            .encrypt(utx.user, column, value)
            .map(|v| STANDARD.encode(v))
    };
    let mut rows = Vec::new();
    for log in &data.logs {
        let bytes = serde_json::to_vec(&log.data).map_err(|e| ApiError::Internal(e.to_string()))?;
        rows.push(json!({"date":log.date,"flow":log.flow,"payload":seal(logs::COLUMN,&bytes)?}));
    }
    insert(utx,Value::Array(rows),"insert into day_logs (user_id,date,flow,data_enc)
        select $1,date,flow,decode(payload,'base64') from jsonb_to_recordset($2::jsonb) as x(date date,flow text,payload text)
        on conflict (user_id,date) do update set deleted_at=null,version=day_logs.version+1,flow=excluded.flow,data_enc=excluded.data_enc").await?;
    let mut rows = Vec::new();
    for b in &data.bbt {
        let time = b
            .time
            .as_ref()
            .map(|t| seal(bbt::TIME_COL, t.as_bytes()))
            .transpose()?;
        rows.push(
            json!({"date":b.date,"temp":seal(bbt::TEMP_COL,&b.celsius.to_le_bytes())?,
            "clock":time,"disturbed":seal(bbt::DISTURBED_COL,&[u8::from(b.disturbed)])?}),
        );
    }
    insert(
        utx,
        Value::Array(rows),
        "insert into bbt_logs (user_id,date,temp_enc,time_enc,disturbed_enc)
        select $1,date,decode(temp,'base64'),decode(clock,'base64'),decode(disturbed,'base64')
        from jsonb_to_recordset($2::jsonb) as x(date date,temp text,clock text,disturbed text)
        on conflict (user_id,date) do update set deleted_at=null,version=bbt_logs.version+1,
        temp_enc=excluded.temp_enc,time_enc=excluded.time_enc,disturbed_enc=excluded.disturbed_enc",
    )
    .await?;
    let mut rows = Vec::new();
    for t in &data.tests {
        rows.push(json!({"date":t.date,"kind":t.kind,"payload":seal(fertility_tests::RESULT_COL,t.result.as_str().as_bytes())?}));
    }
    insert(utx,Value::Array(rows),"insert into test_logs (user_id,date,test_type,result_enc)
        select $1,date,kind,decode(payload,'base64') from jsonb_to_recordset($2::jsonb) as x(date date,kind text,payload text)
        on conflict (user_id,date,test_type) do update set deleted_at=null,version=test_logs.version+1,result_enc=excluded.result_enc").await
}

async fn insert(utx: &UserTx<'_>, rows: Value, sql: &str) -> ApiResult<()> {
    if rows.as_array().is_some_and(Vec::is_empty) {
        return Ok(());
    }
    utx.tx
        .query_typed(
            sql,
            &[(&utx.user, Type::UUID), (&rows.to_string(), Type::TEXT)],
        )
        .await?;
    Ok(())
}
