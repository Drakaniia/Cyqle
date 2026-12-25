//! Database access. Queries use the `*_typed` calls: named statements break on Hyperdrive
//! (spec §1.3, spike results).
//!
//! Row-level security (migration `0001`) applies to the `cyqle_app` role. Requests for a signed-in
//! user run in [`as_user`], which switches to that role and sets `app.user_id` for one
//! transaction. Paths that work across users (sign-in lookup, notifier) run as the owner role.

use crate::crypto::{CryptoError, ServerKeys, normalize_email, random_uuid};
use std::fmt;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

#[derive(Debug)]
pub enum DbError {
    Crypto(CryptoError),
    Postgres(tokio_postgres::Error),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crypto(e) => write!(f, "crypto: {e}"),
            Self::Postgres(e) => write!(f, "postgres: {e}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<CryptoError> for DbError {
    fn from(e: CryptoError) -> Self {
        Self::Crypto(e)
    }
}

impl From<tokio_postgres::Error> for DbError {
    fn from(e: tokio_postgres::Error) -> Self {
        Self::Postgres(e)
    }
}

/// A transaction scoped to `user_id` by row-level security. Commit it to keep writes.
pub async fn as_user(client: &mut Client, user_id: Uuid) -> Result<Transaction<'_>, DbError> {
    let tx = client.transaction().await?;
    tx.batch_execute("set local role cyqle_app").await?;
    tx.query_typed(
        "select set_config('app.user_id', $1, true)",
        &[(&user_id.to_string(), Type::TEXT)],
    )
    .await?;
    Ok(tx)
}

/// Inserts a user with a fresh wrapped DEK and the encrypted, hashed email. Returns the user id.
pub async fn create_user(client: &Client, keys: &ServerKeys, email: &str) -> Result<Uuid, DbError> {
    let id = random_uuid()?;
    let (dek, dek_wrapped) = keys.new_dek(id)?;
    let email_enc = dek.encrypt(id, "email_enc", normalize_email(email).as_bytes())?;
    client
        .execute_typed(
            "insert into users (id, email_hash, email_enc, dek_wrapped, key_version) \
             values ($1, $2, $3, $4, $5)",
            &[
                (&id, Type::UUID),
                (&keys.email_hash(email), Type::BYTEA),
                (&email_enc, Type::BYTEA),
                (&dek_wrapped, Type::BYTEA),
                (&keys.version(), Type::INT4),
            ],
        )
        .await?;
    Ok(id)
}

/// Inserts a user linked to a Neon Auth subject id. Email is optional because some tokens omit it.
pub async fn create_user_with_neon_auth(
    client: &Client,
    keys: &ServerKeys,
    neon_auth_user_id: &str,
    email: Option<&str>,
) -> Result<Uuid, DbError> {
    let id = random_uuid()?;
    let (dek, dek_wrapped) = keys.new_dek(id)?;
    let (email_hash, email_enc) = match email.map(normalize_email).filter(|e| !e.is_empty()) {
        Some(normalized) => (
            Some(keys.email_hash(&normalized)),
            Some(dek.encrypt(id, "email_enc", normalized.as_bytes())?),
        ),
        None => (None, None),
    };
    let row = client
        .query_typed(
            "insert into users (id, neon_auth_user_id, email_hash, email_enc, dek_wrapped, key_version) \
             values ($1, $2, $3, $4, $5, $6) \
             on conflict (neon_auth_user_id) do update set neon_auth_user_id = excluded.neon_auth_user_id \
             returning id",
            &[
                (&id, Type::UUID),
                (&neon_auth_user_id, Type::TEXT),
                (&email_hash, Type::BYTEA),
                (&email_enc, Type::BYTEA),
                (&dek_wrapped, Type::BYTEA),
                (&keys.version(), Type::INT4),
            ],
        )
        .await?;
    Ok(row[0].get(0))
}
