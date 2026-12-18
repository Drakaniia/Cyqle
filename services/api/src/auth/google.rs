//! Sign in with Google (spec §8.2). The app gets a Google ID token from Credential Manager; the
//! Worker asks Google's `tokeninfo` endpoint to check its signature, then [`check_claims`] checks
//! the audience, issuer, expiry and verified email.
//!
//! shortcut: `tokeninfo` costs one subrequest per sign-in and Google calls it a debugging aid.
//! Fine at sign-in rates; switch to local RS256 checks against Google's JWKS if it is throttled.

use crate::crypto::ServerKeys;
use crate::db::create_user;
use crate::error::{ApiError, ApiResult};
use serde::Deserialize;
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

pub const TOKENINFO_URL: &str = "https://oauth2.googleapis.com/tokeninfo";

/// The `tokeninfo` answer. Google returns every value as a string.
#[derive(Debug, Deserialize)]
pub struct TokenInfo {
    pub aud: String,
    pub iss: String,
    pub exp: String,
    pub sub: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub email_verified: Option<String>,
}

/// A Google ID token is three base64url parts; anything else never reaches Google.
pub fn looks_like_id_token(token: &str) -> bool {
    (100..=4096).contains(&token.len())
        && token.split('.').count() == 3
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// The Google account id and its verified email, if the token is for our client and still valid.
pub fn check_claims(info: &TokenInfo, client_id: &str, now: i64) -> ApiResult<(String, String)> {
    let reject = || ApiError::client(401, "Invalid Google Token");
    let issuer_ok = matches!(
        info.iss.as_str(),
        "accounts.google.com" | "https://accounts.google.com"
    );
    let exp: i64 = info.exp.parse().map_err(|_| reject())?;
    if info.aud != client_id || !issuer_ok || exp <= now || info.sub.is_empty() {
        return Err(reject());
    }
    match (&info.email, info.email_verified.as_deref()) {
        (Some(email), Some("true")) => Ok((info.sub.clone(), email.clone())),
        _ => Err(ApiError::client(401, "Google Email Not Verified")),
    }
}

/// The user for this Google account: already linked, else the account with the same verified
/// email (now linked), else a new account.
pub async fn sign_in(
    client: &Client,
    keys: &ServerKeys,
    google_sub: &str,
    email: &str,
) -> ApiResult<Uuid> {
    let linked = client
        .query_typed(
            "select id from users where google_sub = $1 and deleted_at is null",
            &[(&google_sub, Type::TEXT)],
        )
        .await?;
    if let Some(row) = linked.first() {
        return Ok(row.get(0));
    }

    let by_email = client
        .query_typed(
            "select id from users where email_hash = $1 and deleted_at is null",
            &[(&keys.email_hash(email), Type::BYTEA)],
        )
        .await?;
    let user = match by_email.first() {
        Some(row) => row.get(0),
        None => create_user(client, keys, email).await?,
    };
    // Never move a Google account between users, nor replace another Google link.
    let linked = client
        .execute_typed(
            "update users set google_sub = $2 where id = $1 and google_sub is null",
            &[(&user, Type::UUID), (&google_sub, Type::TEXT)],
        )
        .await?;
    if linked == 0 {
        return Err(ApiError::client(
            409,
            "Account Linked To Another Google Account",
        ));
    }
    Ok(user)
}
