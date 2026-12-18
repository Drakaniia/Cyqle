//! HS256 access tokens (spec §8.2): 15 minutes, signed with the `JWT_KEY` Worker secret.
//!
//! Tokens are stateless: a revoked session's access token works until it expires. The refresh
//! token is what revocation stops.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

pub const ACCESS_TTL_SECS: i64 = 15 * 60;
/// `{"alg":"HS256","typ":"JWT"}`, base64url.
const HEADER: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// User id.
    pub sub: Uuid,
    /// Session id.
    pub sid: Uuid,
    pub iat: i64,
    pub exp: i64,
}

pub struct Jwt(Hmac<Sha256>);

impl Jwt {
    /// `None` when the key is not 32 bytes.
    pub fn new(key: &[u8]) -> Option<Self> {
        (key.len() == 32)
            .then(|| <Hmac<Sha256> as Mac>::new_from_slice(key).ok())
            .flatten()
            .map(Self)
    }

    /// An access token for the session, valid from `now` (unix seconds).
    pub fn issue(&self, user: Uuid, session: Uuid, now: i64) -> String {
        let claims = Claims {
            sub: user,
            sid: session,
            iat: now,
            exp: now + ACCESS_TTL_SECS,
        };
        // Serializing a struct of uuids and integers cannot fail.
        let payload = B64.encode(serde_json::to_vec(&claims).unwrap_or_default());
        let signing_input = format!("{HEADER}.{payload}");
        let sig = B64.encode(self.mac(&signing_input).finalize().into_bytes());
        format!("{signing_input}.{sig}")
    }

    /// The claims of a token this key signed, if it has not expired at `now`.
    pub fn verify(&self, token: &str, now: i64) -> Option<Claims> {
        let (signing_input, sig) = token.rsplit_once('.')?;
        let (header, payload) = signing_input.split_once('.')?;
        if header != HEADER {
            return None;
        }
        self.mac(signing_input)
            .verify_slice(&B64.decode(sig).ok()?)
            .ok()?;
        let claims: Claims = serde_json::from_slice(&B64.decode(payload).ok()?).ok()?;
        (now < claims.exp).then_some(claims)
    }

    fn mac(&self, signing_input: &str) -> Hmac<Sha256> {
        let mut mac = self.0.clone();
        mac.update(signing_input.as_bytes());
        mac
    }
}
