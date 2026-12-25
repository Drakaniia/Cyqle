//! Email one-time codes (spec §8.2): 6 digits, 10-minute expiry, 5 attempts, keyed hashes at rest.
//! Limits per email live in the `otp_codes` upsert (migration `0002`).

use crate::crypto::{ServerKeys, normalize_email, random_bytes};
use crate::db::create_user;
use crate::error::{ApiError, ApiResult};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

const MAX_ATTEMPTS: i32 = 5;

/// Stores a new code for `email` and returns it for sending. 429 while the email is rate limited.
pub async fn request(client: &Client, keys: &ServerKeys, email: &str) -> ApiResult<String> {
    let email = valid_email(email)?;
    let email_hash = keys.email_hash(&email);
    let code = new_code()?;
    let stored = client
        .execute_typed(
            "insert into otp_codes as o (email_hash, code_hash, expires_at) \
             values ($1, $2, now() + interval '10 minutes') \
             on conflict (email_hash) do update set \
               code_hash = excluded.code_hash, expires_at = excluded.expires_at, attempts = 0, \
               created_at = now(), \
               sends = case when o.window_start < now() - interval '1 day' then 1 \
                            else o.sends + 1 end, \
               window_start = case when o.window_start < now() - interval '1 day' then now() \
                                   else o.window_start end \
             where o.created_at < now() - interval '60 seconds' \
               and (o.window_start < now() - interval '1 day' or o.sends < 10)",
            &[
                (&email_hash, Type::BYTEA),
                (&code_hash(keys, &email_hash, &code), Type::BYTEA),
            ],
        )
        .await?;
    if stored == 0 {
        return Err(ApiError::client(429, "Too Many Codes Requested"));
    }
    Ok(code)
}

/// Releases the cooldown, daily send count, and unsent code when email delivery fails.
pub async fn rollback_request(client: &Client, keys: &ServerKeys, email: &str) -> ApiResult<()> {
    let email = valid_email(email)?;
    let email_hash = keys.email_hash(&email);
    client
        .execute_typed(
            "update otp_codes set \
               expires_at = now(), \
               created_at = now() - interval '61 seconds', \
               sends = greatest(sends - 1, 0) \
             where email_hash = $1",
            &[(&email_hash, Type::BYTEA)],
        )
        .await?;
    Ok(())
}

/// Checks a code and consumes it. Returns the user id, creating the user on first sign-in.
pub async fn verify(
    client: &Client,
    keys: &ServerKeys,
    email: &str,
    code: &str,
) -> ApiResult<Uuid> {
    let email = valid_email(email)?;
    let email_hash = keys.email_hash(&email);
    // One statement counts the attempt and consumes a matching code, so parallel guesses stay at
    // 5 and only one request can sign in with a code.
    let rows = client
        .query_typed(
            "update otp_codes set attempts = attempts + 1, \
               expires_at = case when code_hash = $3 then now() else expires_at end \
             where email_hash = $1 and expires_at > now() and attempts < $2 \
             returning code_hash = $3",
            &[
                (&email_hash, Type::BYTEA),
                (&MAX_ATTEMPTS, Type::INT4),
                (&code_hash(keys, &email_hash, code.trim()), Type::BYTEA),
            ],
        )
        .await?;
    if !rows.first().is_some_and(|row| row.get::<_, bool>(0)) {
        return Err(ApiError::client(401, "Invalid Or Expired Code"));
    }

    let existing = client
        .query_typed(
            "select id from users where email_hash = $1 and deleted_at is null",
            &[(&email_hash, Type::BYTEA)],
        )
        .await?;
    match existing.first() {
        Some(row) => Ok(row.get(0)),
        None => Ok(create_user(client, keys, &email).await?),
    }
}

/// Normalized email, or 400. Only a shape check: the code proves the address.
fn valid_email(email: &str) -> ApiResult<String> {
    let email = normalize_email(email);
    let ok = email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if ok {
        Ok(email)
    } else {
        Err(ApiError::client(400, "Invalid Email"))
    }
}

fn new_code() -> ApiResult<String> {
    // The modulo bias over a u64 is below 1e-13.
    let n = u64::from_le_bytes(random_bytes()?) % 1_000_000;
    Ok(format!("{n:06}"))
}

fn code_hash(keys: &ServerKeys, email_hash: &[u8], code: &str) -> Vec<u8> {
    keys.secret_hash("otp", &[email_hash, code.as_bytes()].concat())
}
