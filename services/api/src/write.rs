//! Write transactions (spec §7). Each write locks the user's row first, so one user's writes run
//! one at a time. That keeps the period overlap check and `Idempotency-Key` replay race-free.
//!
//! With an `Idempotency-Key`, a 2xx reply is stored (body sealed with the user's DEK) in the same
//! transaction as the write. A retry within 24 hours gets the stored reply back; the same key with
//! a different request is a 422.

use crate::crypto::{Dek, ServerKeys};
use crate::error::{ApiError, ApiResult};
use chrono::NaiveDate;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

/// An HTTP answer the entry point turns into a response. `body` is JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub etag: Option<i32>,
    pub body: Option<String>,
}

impl Reply {
    pub fn json<T: Serialize>(status: u16, value: &T, etag: Option<i32>) -> ApiResult<Self> {
        let body = serde_json::to_string(value).map_err(|e| ApiError::Internal(e.to_string()))?;
        Ok(Self {
            status,
            etag,
            body: Some(body),
        })
    }

    pub fn no_content() -> Self {
        Self {
            status: 204,
            etag: None,
            body: None,
        }
    }
}

/// A checked `Idempotency-Key` and the hash of the request it was sent with.
pub struct Idempotency {
    key: String,
    request_hash: Vec<u8>,
}

impl Idempotency {
    /// 400 unless the key is 1 to 128 visible ASCII characters.
    pub fn new(key: &str, method: &str, path: &str, body: &[u8]) -> ApiResult<Self> {
        if key.is_empty() || key.len() > 128 || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(ApiError::client(400, "Invalid Idempotency Key"));
        }
        let mut h = Sha256::new();
        for part in [method.as_bytes(), path.as_bytes(), body] {
            h.update((part.len() as u64).to_be_bytes());
            h.update(part);
        }
        Ok(Self {
            key: key.to_owned(),
            request_hash: h.finalize().to_vec(),
        })
    }

    fn column(&self) -> String {
        format!("idempotency_keys.body_enc:{}", self.key)
    }
}

/// A user's write transaction, with the row lock held until commit.
pub struct UserTx<'a> {
    pub tx: Transaction<'a>,
    pub user: Uuid,
    pub dek: Dek,
    /// The user's local date, from `users.timezone`.
    pub today: NaiveDate,
}

pub enum Begin<'a> {
    /// The key was used before for this same request: answer with the stored reply.
    Replay(Reply),
    Write(Box<UserTx<'a>>),
}

/// Starts a write for `user`. Replays a stored reply when `idem` names a finished request.
pub async fn begin<'a>(
    client: &'a mut Client,
    keys: &ServerKeys,
    user: Uuid,
    idem: Option<&Idempotency>,
) -> ApiResult<Begin<'a>> {
    let tx = crate::db::as_user(client, user).await?;
    let (dek, today) = user_context(&tx, keys, user, LOCK_USER).await?;
    if let Some(idem) = idem {
        let stored = tx
            .query_typed(
                "select request_hash, status, etag, body_enc from idempotency_keys \
                 where user_id = $1 and key = $2 and created_at > now() - interval '24 hours'",
                &[(&user, Type::UUID), (&idem.key, Type::TEXT)],
            )
            .await?;
        if let Some(row) = stored.first() {
            if row.get::<_, Vec<u8>>(0) != idem.request_hash {
                return Err(ApiError::client(422, "Idempotency Key Reused"));
            }
            let body = dek.decrypt(user, &idem.column(), row.get(3))?;
            let status: i32 = row.get(1);
            return Ok(Begin::Replay(Reply {
                status: u16::try_from(status).map_err(|e| ApiError::Internal(e.to_string()))?,
                etag: row.get(2),
                body: (!body.is_empty())
                    .then(|| String::from_utf8(body))
                    .transpose()
                    .map_err(|e| ApiError::Internal(e.to_string()))?,
            }));
        }
    }
    Ok(Begin::Write(Box::new(UserTx {
        tx,
        user,
        dek,
        today,
    })))
}

/// Commits a successful write, storing its reply under `idem`. Anything but 2xx rolls back.
pub async fn finish(
    utx: Box<UserTx<'_>>,
    idem: Option<&Idempotency>,
    reply: Reply,
) -> ApiResult<Reply> {
    if !(200..300).contains(&reply.status) {
        return Ok(reply);
    }
    if let Some(idem) = idem {
        let body = reply.body.as_deref().unwrap_or("").as_bytes();
        let body_enc = utx.dek.encrypt(utx.user, &idem.column(), body)?;
        utx.tx
            .execute_typed(
                "delete from idempotency_keys \
                 where user_id = $1 and created_at <= now() - interval '24 hours'",
                &[(&utx.user, Type::UUID)],
            )
            .await?;
        utx.tx
            .execute_typed(
                "insert into idempotency_keys (user_id, key, request_hash, status, etag, body_enc) \
                 values ($1, $2, $3, $4, $5, $6)",
                &[
                    (&utx.user, Type::UUID),
                    (&idem.key, Type::TEXT),
                    (&idem.request_hash, Type::BYTEA),
                    (&i32::from(reply.status), Type::INT4),
                    (&reply.etag, Type::INT4),
                    (&body_enc, Type::BYTEA),
                ],
            )
            .await?;
    }
    utx.tx.commit().await?;
    Ok(reply)
}

const LOCK_USER: &str = "select dek_wrapped, key_version, (now() at time zone timezone)::date \
     from users where id = $1 and deleted_at is null for update";
const READ_USER: &str = "select dek_wrapped, key_version, (now() at time zone timezone)::date \
     from users where id = $1 and deleted_at is null";
const SHARE_USER: &str = "select dek_wrapped, key_version, (now() at time zone timezone)::date \
     from users where id = $1 and deleted_at is null for share";

/// The user's DEK and local date, for a read (no lock).
pub async fn read_context(
    tx: &Transaction<'_>,
    keys: &ServerKeys,
    user: Uuid,
) -> ApiResult<(Dek, NaiveDate)> {
    user_context(tx, keys, user, READ_USER).await
}

/// Like [`read_context`], but holds off this user's writes until the transaction ends. Writes take
/// their `rev` under the row lock of [`begin`], so a sync read that waits here never misses one
/// that commits a lower `rev` after it.
pub async fn sync_context(
    tx: &Transaction<'_>,
    keys: &ServerKeys,
    user: Uuid,
) -> ApiResult<(Dek, NaiveDate)> {
    user_context(tx, keys, user, SHARE_USER).await
}

async fn user_context(
    tx: &Transaction<'_>,
    keys: &ServerKeys,
    user: Uuid,
    sql: &str,
) -> ApiResult<(Dek, NaiveDate)> {
    let rows = tx.query_typed(sql, &[(&user, Type::UUID)]).await?;
    let row = rows
        .first()
        .ok_or_else(|| ApiError::client(404, "Account Not Found"))?;
    let dek = keys.unwrap_dek(user, row.get(0), row.get(1))?;
    Ok((dek, row.get(2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idempotency_key_is_checked_and_bound_to_the_request() {
        assert!(Idempotency::new("", "POST", "/v1/cycles", b"{}").is_err());
        assert!(Idempotency::new("has space", "POST", "/v1/cycles", b"{}").is_err());
        assert!(Idempotency::new(&"k".repeat(129), "POST", "/v1/cycles", b"{}").is_err());
        let a = Idempotency::new("k1", "POST", "/v1/cycles", b"{}").unwrap();
        let b = Idempotency::new("k1", "POST", "/v1/cycles", b"{ }").unwrap();
        // Length prefixes keep ("ab", "c") apart from ("a", "bc").
        let c = Idempotency::new("k1", "POST", "/v1/cyclesx", b"").unwrap();
        let d = Idempotency::new("k1", "POST", "/v1/cycles", b"x").unwrap();
        assert_ne!(a.request_hash, b.request_hash);
        assert_ne!(c.request_hash, d.request_hash);
    }
}
