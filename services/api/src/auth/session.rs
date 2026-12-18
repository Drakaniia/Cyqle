//! Sessions and rotating refresh tokens (spec §8.2).
//!
//! A refresh token is `<session id>.<32 random bytes, base64url>`. Only a keyed hash of the whole
//! token is stored. Each refresh replaces it. Presenting a replaced token means it leaked or was
//! replayed: the session is revoked (reuse detection). The app must therefore never send two
//! refreshes for one session at once.

use super::jwt::{ACCESS_TTL_SECS, Jwt};
use crate::crypto::{ServerKeys, random_bytes, random_uuid};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use api_types::{Platform, SessionInfo, TokenPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Starts a session for a user who just signed in. `now` is unix seconds.
pub async fn create(
    client: &Client,
    keys: &ServerKeys,
    jwt: &Jwt,
    user: Uuid,
    platform: Platform,
    now: i64,
) -> ApiResult<TokenPair> {
    let session = random_uuid()?;
    let refresh_token = new_refresh_token(session)?;
    client
        .execute_typed(
            "insert into sessions (id, user_id, platform, refresh_hash, expires_at) \
             values ($1, $2, $3, $4, now() + interval '60 days')",
            &[
                (&session, Type::UUID),
                (&user, Type::UUID),
                (&platform.as_str(), Type::TEXT),
                (&refresh_hash(keys, &refresh_token), Type::BYTEA),
            ],
        )
        .await?;
    audit(client, user, "sign_in").await?;
    Ok(TokenPair {
        access_token: jwt.issue(user, session, now),
        expires_in: ACCESS_TTL_SECS,
        refresh_token,
    })
}

/// Swaps a refresh token for a new pair. 401 when the token is unknown, expired, revoked or reused.
pub async fn refresh(
    client: &Client,
    keys: &ServerKeys,
    jwt: &Jwt,
    token: &str,
    now: i64,
) -> ApiResult<TokenPair> {
    let unauthorized = || ApiError::client(401, "Invalid Refresh Token");
    let session = token
        .split_once('.')
        .and_then(|(id, _)| Uuid::try_parse(id).ok())
        .ok_or_else(unauthorized)?;
    let presented = refresh_hash(keys, token);
    let next = new_refresh_token(session)?;

    let rotated = client
        .query_typed(
            "update sessions s set refresh_hash = $3, last_seen = now(), \
               expires_at = now() + interval '60 days' \
             from users u \
             where s.id = $1 and s.refresh_hash = $2 and s.revoked_at is null \
               and s.expires_at > now() and u.id = s.user_id and u.deleted_at is null \
             returning s.user_id",
            &[
                (&session, Type::UUID),
                (&presented, Type::BYTEA),
                (&refresh_hash(keys, &next), Type::BYTEA),
            ],
        )
        .await?;
    if let Some(row) = rotated.first() {
        let user: Uuid = row.get(0);
        return Ok(TokenPair {
            access_token: jwt.issue(user, session, now),
            expires_in: ACCESS_TTL_SECS,
            refresh_token: next,
        });
    }

    let reused = client
        .query_typed(
            "update sessions set revoked_at = now() \
             where id = $1 and revoked_at is null and refresh_hash <> $2 \
             returning user_id",
            &[(&session, Type::UUID), (&presented, Type::BYTEA)],
        )
        .await?;
    if let Some(row) = reused.first() {
        audit(client, row.get(0), "refresh_reuse").await?;
    }
    Err(unauthorized())
}

/// Active sessions of `user`, most recently used first.
pub async fn list(client: &mut Client, user: Uuid, current: Uuid) -> ApiResult<Vec<SessionInfo>> {
    let tx = as_user(client, user).await?;
    let rows = tx
        .query_typed(
            "select id, platform, extract(epoch from created_at)::bigint, \
               extract(epoch from last_seen)::bigint \
             from sessions where revoked_at is null and expires_at > now() \
             order by last_seen desc",
            &[],
        )
        .await?;
    tx.commit().await?;
    rows.iter()
        .map(|row| {
            let id: Uuid = row.get(0);
            Ok(SessionInfo {
                id: id.to_string(),
                platform: parse_platform(row.get(1))?,
                created_at: row.get(2),
                last_seen: row.get(3),
                current: id == current,
            })
        })
        .collect()
}

/// Revokes one of `user`'s sessions (sign out a device, or `logout` with the current one).
/// 404 when it is not theirs or already revoked.
pub async fn revoke(client: &mut Client, user: Uuid, session: Uuid) -> ApiResult<()> {
    let tx = as_user(client, user).await?;
    let revoked = tx
        .execute_typed(
            "update sessions set revoked_at = now() where id = $1 and revoked_at is null",
            &[(&session, Type::UUID)],
        )
        .await?;
    if revoked == 0 {
        return Err(ApiError::client(404, "Session Not Found"));
    }
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'session_revoked')",
        &[(&user, Type::UUID)],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn new_refresh_token(session: Uuid) -> ApiResult<String> {
    Ok(format!(
        "{}.{}",
        session.simple(),
        B64.encode(random_bytes::<32>()?)
    ))
}

fn refresh_hash(keys: &ServerKeys, token: &str) -> Vec<u8> {
    keys.secret_hash("refresh", token.as_bytes())
}

fn parse_platform(s: &str) -> ApiResult<Platform> {
    match s {
        "android" => Ok(Platform::Android),
        "ios" => Ok(Platform::Ios),
        other => Err(ApiError::Internal(format!("unknown platform {other:?}"))),
    }
}

async fn audit(client: &Client, user: Uuid, event: &str) -> ApiResult<()> {
    client
        .execute_typed(
            "insert into audit_log (user_id, event) values ($1, $2)",
            &[(&user, Type::UUID), (&event, Type::TEXT)],
        )
        .await?;
    Ok(())
}
