//! `GET/PATCH /v1/me`: account settings (locale, timezone, units, typical cycle length). The row version is the ETag.

use crate::crypto::ServerKeys;
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use api_types::{Me, MePatch, PartnerIdentity, Profile, Units};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

const PROFILE_COLUMN: &str = "users.profile_enc";

fn decode_profile(
    keys: &ServerKeys,
    user: Uuid,
    profile_enc: Option<&[u8]>,
    dek_wrapped: &[u8],
    key_version: i32,
) -> ApiResult<Profile> {
    match profile_enc {
        Some(ciphertext) => {
            let dek = keys.unwrap_dek(user, dek_wrapped, key_version)?;
            let bytes = dek.decrypt(user, PROFILE_COLUMN, ciphertext)?;
            serde_json::from_slice(&bytes)
                .map_err(|_| ApiError::Internal("Invalid stored profile".into()))
        }
        None => Ok(Profile::default()),
    }
}

/// Projects only partner-visible fields (`display_name`, `avatar`, `photo`). Never `birth_date`.
fn to_partner_identity(profile: Profile) -> PartnerIdentity {
    PartnerIdentity {
        display_name: profile.display_name,
        avatar: profile.avatar,
        photo: profile.photo,
    }
}

/// Reads partner-visible identity inside an RLS transaction already scoped to `user`.
pub(crate) async fn identity(
    tx: &Transaction<'_>,
    keys: &ServerKeys,
    user: Uuid,
) -> ApiResult<Option<PartnerIdentity>> {
    let rows = tx
        .query_typed(
            "select profile_enc, dek_wrapped, key_version \
             from users where id = $1 and deleted_at is null",
            &[(&user, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let profile = decode_profile(keys, user, row.get(0), row.get(1), row.get(2))?;
    Ok(Some(to_partner_identity(profile)))
}

/// Reads partner-visible identity for a peer already authorized by an active share grant.
pub(crate) async fn peer_identity(
    client: &mut Client,
    keys: &ServerKeys,
    peer: Uuid,
) -> ApiResult<Option<PartnerIdentity>> {
    let tx = as_user(client, peer).await?;
    let id = identity(&tx, keys, peer).await?;
    tx.commit().await?;
    Ok(id)
}

/// The user's settings and their version.
pub async fn get(client: &mut Client, keys: &ServerKeys, user: Uuid) -> ApiResult<(Me, i32)> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            "select locale, timezone, units::text, version, typical_cycle_length, luteal_length, \
             profile_enc, dek_wrapped, key_version \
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
    let profile = decode_profile(keys, user, row.get(6), row.get(7), row.get(8))?;
    Ok((
        Me {
            profile,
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
    keys: &ServerKeys,
    user: Uuid,
    if_match: i32,
    patch: &MePatch,
) -> ApiResult<(Me, i32)> {
    let tx = as_user(client, user).await?;
    let (dek, today) = crate::write::read_context(&tx, keys, user).await?;
    patch
        .validate(today)
        .map_err(|title| ApiError::client(400, title))?;
    let profile_enc = match &patch.profile {
        Some(profile) if *profile != Profile::default() => {
            let bytes =
                serde_json::to_vec(profile).map_err(|e| ApiError::Internal(e.to_string()))?;
            Some(dek.encrypt(user, PROFILE_COLUMN, &bytes)?)
        }
        _ => None,
    };
    let set_luteal = patch.luteal_length.is_some();
    let luteal_val = patch.luteal_length.flatten();
    let units = patch
        .units
        .map(|u| serde_json::to_string(&u))
        .transpose()
        .map_err(|e| ApiError::Internal(format!("units: {e}")))?;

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
               typical_cycle_length = case when $9 then $6 else typical_cycle_length end, \
               luteal_length = case when $7 then $8 else luteal_length end, \
               profile_enc = case when $10 then $11 else profile_enc end, \
               version = version + 1 \
             where id = $1 and version = $2 and deleted_at is null",
            &[
                (&user, Type::UUID),
                (&if_match, Type::INT4),
                (&patch.locale, Type::TEXT),
                (&patch.timezone, Type::TEXT),
                (&units, Type::TEXT),
                (&patch.typical_cycle_length.flatten(), Type::INT4),
                (&set_luteal, Type::BOOL),
                (&luteal_val, Type::INT4),
                (&patch.typical_cycle_length.is_some(), Type::BOOL),
                (&patch.profile.is_some(), Type::BOOL),
                (&profile_enc, Type::BYTEA),
            ],
        )
        .await?;
    if updated == 0 {
        return Err(ApiError::client(412, "Precondition Failed"));
    }
    tx.commit().await?;
    get(client, keys, user).await
}
