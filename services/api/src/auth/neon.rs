//! Neon Auth (Better Auth) JWT verification via JWKS (EdDSA / Ed25519).
//!
//! Neon Auth issues Ed25519-signed JWTs verifiable against `<NEON_AUTH_URL>/.well-known/jwks.json`.
//! Verified tokens map `sub` to `users.neon_auth_user_id`, auto-provisioning a `users` row on
//! first valid request while keeping encrypted email and `cyqle_app` RLS policies intact.

use crate::crypto::{ServerKeys, normalize_email};
use crate::db::create_user_with_neon_auth;
use crate::error::{ApiError, ApiResult};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
pub struct Jwks {
    pub keys: Vec<Jwk>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Jwk {
    pub kty: String,
    #[serde(default)]
    pub crv: Option<String>,
    #[serde(default)]
    pub x: Option<String>,
    #[serde(default)]
    pub kid: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct JwtHeader {
    alg: String,
    #[serde(default)]
    kid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// Neon Auth user id (`neon_auth.user.id`).
    pub sub: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub iat: Option<i64>,
    pub exp: i64,
}

/// Verifies an EdDSA (Ed25519) JWT against `jwks` and checks expiry at `now` (unix seconds).
pub fn verify_jwt(token: &str, jwks: &Jwks, now: i64) -> Option<Claims> {
    let (signing_input, sig_b64) = token.rsplit_once('.')?;
    let (header_b64, payload_b64) = signing_input.split_once('.')?;

    let header: JwtHeader = serde_json::from_slice(&B64.decode(header_b64).ok()?).ok()?;
    if header.alg != "EdDSA" {
        return None;
    }

    let sig_bytes: [u8; 64] = B64.decode(sig_b64).ok()?.try_into().ok()?;
    let signature = Signature::from_bytes(&sig_bytes);

    let verified = jwks.keys.iter().any(|k| {
        if let Some(kid) = header.kid.as_deref()
            && k.kid.as_deref() != Some(kid)
        {
            return false;
        }
        let Some(key) = ed25519_key(k) else {
            return false;
        };
        key.verify(signing_input.as_bytes(), &signature).is_ok()
    });
    if !verified {
        return None;
    }

    let claims: Claims = serde_json::from_slice(&B64.decode(payload_b64).ok()?).ok()?;
    if claims.sub.is_empty() || now >= claims.exp {
        return None;
    }
    Some(claims)
}

fn ed25519_key(jwk: &Jwk) -> Option<VerifyingKey> {
    if jwk.kty != "OKP" || jwk.crv.as_deref() != Some("Ed25519") {
        return None;
    }
    let raw: [u8; 32] = B64.decode(jwk.x.as_deref()?).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&raw).ok()
}

/// Resolves a verified Neon Auth subject to our `users.id`, linking by email or auto-provisioning
/// a fresh user row on first request. Must run as the owner role before `as_user` RLS transactions.
pub async fn resolve_user(client: &Client, keys: &ServerKeys, claims: &Claims) -> ApiResult<Uuid> {
    let linked = client
        .query_typed(
            "select id, deleted_at is not null from users where neon_auth_user_id = $1",
            &[(&claims.sub, Type::TEXT)],
        )
        .await?;
    if let Some(row) = linked.first() {
        let deleted: bool = row.get(1);
        if deleted {
            return Err(ApiError::client(401, "Unauthorized"));
        }
        return Ok(row.get(0));
    }

    if let Some(email) = claims
        .email
        .as_deref()
        .map(normalize_email)
        .filter(|e| !e.is_empty())
    {
        let by_email = client
            .query_typed(
                "select id, neon_auth_user_id, deleted_at is not null from users where email_hash = $1",
                &[(&keys.email_hash(&email), Type::BYTEA)],
            )
            .await?;
        if let Some(row) = by_email.first() {
            let deleted: bool = row.get(2);
            if deleted {
                return Err(ApiError::client(401, "Unauthorized"));
            }
            let existing_link: Option<String> = row.get(1);
            let id: Uuid = row.get(0);
            match existing_link {
                None => {
                    client
                        .execute_typed(
                            "update users set neon_auth_user_id = $2 \
                             where id = $1 and neon_auth_user_id is null",
                            &[(&id, Type::UUID), (&claims.sub, Type::TEXT)],
                        )
                        .await?;
                    return Ok(id);
                }
                Some(ref current) if current == &claims.sub => return Ok(id),
                Some(_) => {
                    return Err(ApiError::client(
                        409,
                        "Account Linked To Another Sign-In Method",
                    ));
                }
            }
        }
        return Ok(create_user_with_neon_auth(client, keys, &claims.sub, Some(&email)).await?);
    }

    Ok(create_user_with_neon_auth(client, keys, &claims.sub, None).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn sign_test_token(signing: &SigningKey, kid: &str, claims: &Claims) -> (String, Jwks) {
        let header = serde_json::json!({ "alg": "EdDSA", "typ": "JWT", "kid": kid });
        let h = B64.encode(serde_json::to_vec(&header).unwrap());
        let p = B64.encode(serde_json::to_vec(claims).unwrap());
        let input = format!("{h}.{p}");
        let sig = signing.sign(input.as_bytes());
        let token = format!("{input}.{}", B64.encode(sig.to_bytes()));
        let jwks = Jwks {
            keys: vec![Jwk {
                kty: "OKP".into(),
                crv: Some("Ed25519".into()),
                x: Some(B64.encode(signing.verifying_key().to_bytes())),
                kid: Some(kid.into()),
            }],
        };
        (token, jwks)
    }

    #[test]
    fn verifies_valid_eddsa_jwt_and_rejects_expired_or_tampered() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let claims = Claims {
            sub: "neon-user-123".into(),
            email: Some("user@example.com".into()),
            iat: Some(100),
            exp: 200,
        };
        let (token, jwks) = sign_test_token(&signing, "k1", &claims);

        assert_eq!(verify_jwt(&token, &jwks, 150), Some(claims.clone()));
        assert_eq!(verify_jwt(&token, &jwks, 200), None);

        let wrong_kid = Jwks {
            keys: vec![Jwk {
                kid: Some("other".into()),
                ..jwks.keys[0].clone()
            }],
        };
        assert_eq!(verify_jwt(&token, &wrong_kid, 150), None);

        let tampered = format!("{token}x");
        assert_eq!(verify_jwt(&tampered, &jwks, 150), None);
    }
}
