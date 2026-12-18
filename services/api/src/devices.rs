//! `/v1/devices`: push token registration and discreet-notification preference (Epic 5.3, spec §3.8).
//!
//! Push tokens are encrypted at rest with the user's DEK (`user_id + "devices.push_token"` AAD).

use crate::crypto::ServerKeys;
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::read_context;
use api_types::{DeviceInfo, DeviceRegister};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

const TOKEN_COLUMN: &str = "devices.push_token";
const MAX_TOKEN_LEN: usize = 512;

/// Registers a new device or updates an existing device's push token and discreet flag.
pub async fn register(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    body: &DeviceRegister,
) -> ApiResult<DeviceInfo> {
    let token = body
        .push_token
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    if let Some(t) = token
        && t.len() > MAX_TOKEN_LEN
    {
        return Err(ApiError::client(422, "Invalid Push Token"));
    }

    let device_id = body
        .device_id
        .as_deref()
        .map(|raw| Uuid::try_parse(raw).map_err(|_| ApiError::client(422, "Invalid Device Id")))
        .transpose()?;

    let tx = as_user(client, user).await?;
    let (dek, _) = read_context(&tx, keys, user).await?;
    let token_enc = match token {
        Some(t) => Some(dek.encrypt(user, TOKEN_COLUMN, t.as_bytes())?),
        None => None,
    };

    let row = if let Some(id) = device_id {
        let updated = tx
            .query_typed(
                "update devices set platform = $2, \
                 push_token_enc = coalesce($3, push_token_enc), \
                 discreet_notifications = $4, \
                 invalidated_at = case when $3 is not null then null else invalidated_at end, \
                 updated_at = now() \
                 where id = $1 and user_id = $5 \
                 returning id, discreet_notifications, push_token_enc is not null",
                &[
                    (&id, Type::UUID),
                    (&body.platform.as_str(), Type::TEXT),
                    (&token_enc, Type::BYTEA),
                    (&body.discreet_notifications, Type::BOOL),
                    (&user, Type::UUID),
                ],
            )
            .await?;
        if let Some(r) = updated.into_iter().next() {
            r
        } else {
            insert_device(&tx, user, body, &token_enc).await?
        }
    } else {
        insert_device(&tx, user, body, &token_enc).await?
    };

    tx.commit().await?;
    Ok(DeviceInfo {
        id: row.get::<_, Uuid>(0).to_string(),
        platform: body.platform,
        discreet_notifications: row.get(1),
        has_push_token: row.get(2),
    })
}

async fn insert_device(
    tx: &tokio_postgres::Transaction<'_>,
    user: Uuid,
    body: &DeviceRegister,
    token_enc: &Option<Vec<u8>>,
) -> ApiResult<tokio_postgres::Row> {
    let rows = tx
        .query_typed(
            "insert into devices (user_id, platform, push_token_enc, discreet_notifications) \
             values ($1, $2, $3, $4) \
             returning id, discreet_notifications, push_token_enc is not null",
            &[
                (&user, Type::UUID),
                (&body.platform.as_str(), Type::TEXT),
                (token_enc, Type::BYTEA),
                (&body.discreet_notifications, Type::BOOL),
            ],
        )
        .await?;
    rows.into_iter()
        .next()
        .ok_or_else(|| ApiError::Internal("no device row returned".into()))
}
