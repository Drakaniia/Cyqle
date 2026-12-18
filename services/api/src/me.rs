//! `GET/PATCH /v1/me`: account settings (locale, timezone, units, typical cycle length). The row version is the ETag.

use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use api_types::{Me, MePatch, Units};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Bounds of `users.typical_cycle_length` and `users.luteal_length`, as in the migrations.
const MIN_CYCLE: i32 = 18;
const MAX_CYCLE: i32 = 60;
const MIN_LUTEAL: i32 = 10;
const MAX_LUTEAL: i32 = 16;

/// The user's settings and their version.
pub async fn get(client: &mut Client, user: Uuid) -> ApiResult<(Me, i32)> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            "select locale, timezone, units::text, version, typical_cycle_length, luteal_length \
             from users where id = $1 and deleted_at is null",
            &[(&user, Type::UUID)],
        )
        .await?;
    tx.commit().await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::client(404, "Account Not Found"))?;
    let units: Units = serde_json::from_str(row.get(2))
        .map_err(|e| ApiError::Internal(format!("users.units: {e}")))?;
    Ok((
        Me {
            id: user.to_string(),
            locale: row.get(0),
            timezone: row.get(1),
            units,
            typical_cycle_length: row.get(4),
            luteal_length: row.get(5),
        },
        row.get(3),
    ))
}

/// Applies `patch` if the row is still at `if_match`. 412 when it moved on. Returns the new state.
pub async fn patch(
    client: &mut Client,
    user: Uuid,
    if_match: i32,
    patch: &MePatch,
) -> ApiResult<(Me, i32)> {
    if let Some(locale) = &patch.locale {
        let ok = (2..=35).contains(&locale.len())
            && locale
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok {
            return Err(ApiError::client(400, "Invalid Locale"));
        }
    }
    if patch
        .typical_cycle_length
        .is_some_and(|l| !(MIN_CYCLE..=MAX_CYCLE).contains(&l))
    {
        return Err(ApiError::client(400, "Invalid Cycle Length"));
    }
    if patch
        .luteal_length
        .flatten()
        .is_some_and(|l| !(MIN_LUTEAL..=MAX_LUTEAL).contains(&l))
    {
        return Err(ApiError::client(400, "Invalid Luteal Length"));
    }
    let set_luteal = patch.luteal_length.is_some();
    let luteal_val = patch.luteal_length.flatten();
    let units = patch
        .units
        .map(|u| serde_json::to_string(&u))
        .transpose()
        .map_err(|e| ApiError::Internal(format!("units: {e}")))?;

    let tx = as_user(client, user).await?;
    if let Some(tz) = &patch.timezone {
        let known = tx
            .query_typed(
                "select exists (select from pg_timezone_names where name = $1)",
                &[(tz, Type::TEXT)],
            )
            .await?;
        if !known.first().is_some_and(|row| row.get::<_, bool>(0)) {
            return Err(ApiError::client(400, "Invalid Timezone"));
        }
    }
    let updated = tx
        .execute_typed(
            "update users set locale = coalesce($3, locale), timezone = coalesce($4, timezone), \
               units = coalesce($5::text::jsonb, units), \
               typical_cycle_length = coalesce($6, typical_cycle_length), \
               luteal_length = case when $7 then $8 else luteal_length end, \
               version = version + 1 \
             where id = $1 and version = $2 and deleted_at is null",
            &[
                (&user, Type::UUID),
                (&if_match, Type::INT4),
                (&patch.locale, Type::TEXT),
                (&patch.timezone, Type::TEXT),
                (&units, Type::TEXT),
                (&patch.typical_cycle_length, Type::INT4),
                (&set_luteal, Type::BOOL),
                (&luteal_val, Type::INT4),
            ],
        )
        .await?;
    if updated == 0 {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    tx.commit().await?;
    get(client, user).await
}
