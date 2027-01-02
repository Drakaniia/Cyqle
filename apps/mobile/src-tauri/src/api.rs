//! HTTP client for the API (spec §4.2: the Rust core owns all network access).

mod data_rights;
mod sharing;
mod tracking;

#[cfg(test)]
mod auth_tests;

use crate::error::{Error, Result};
use api_types::{Me, Platform, Problem, TokenPair};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Build with `CYQLE_API_URL` set to point at another environment.
const BASE_URL: &str = match option_env!("CYQLE_API_URL") {
    Some(url) => url,
    None => "https://cyqle-api-staging.ovpcasss.workers.dev",
};

/// Build with `CYQLE_NEON_AUTH_URL` set to the branch's Neon Auth base URL.
const NEON_AUTH_URL: &str = match option_env!("CYQLE_NEON_AUTH_URL") {
    Some(url) => url,
    None => {
        "https://ep-wandering-tooth-bist22mn.neonauth.c-5.ap-southeast-1.aws.neon.tech/neondb/auth"
    }
};

/// Origin sent to Neon Auth (must be in Neon Auth's trusted domains list).
const NEON_AUTH_ORIGIN: &str = match option_env!("CYQLE_NEON_AUTH_ORIGIN") {
    Some(origin) => origin,
    None => "http://localhost:3000",
};

const DEFAULT_JWT_TTL_SECS: i64 = 15 * 60;

const API_REFRESH_PREFIX: &str = "api:";

#[derive(Deserialize)]
struct NeonTokenResponse {
    token: String,
}

#[derive(Deserialize)]
struct NeonAuthResponse {
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    redirect: Option<bool>,
}

#[cfg(target_os = "ios")]
pub const PLATFORM: Platform = Platform::Ios;
#[cfg(not(target_os = "ios"))]
pub const PLATFORM: Platform = Platform::Android;

pub struct Api(reqwest::Client, reqwest::Client, Option<String>);

impl Api {
    pub fn for_partner(&self, owner: Option<&str>) -> Self {
        Self(self.0.clone(), self.1.clone(), owner.map(str::to_owned))
    }

    fn scoped_url(&self, path: &str) -> String {
        match (&self.2, path.strip_prefix("/v1/")) {
            (Some(owner), Some(rest)) => url(&format!("/v1/partner/{owner}/{rest}")),
            _ => url(path),
        }
    }
    pub fn tls_config() -> Result<rustls::ClientConfig> {
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        #[allow(
            deprecated,
            reason = "ring lacks post-quantum key exchange; aws-lc-rs needs CMake in the NDK build"
        )]
        let provider = rustls::crypto::ring::default_provider();
        Ok(
            rustls::ClientConfig::builder_with_provider(Arc::new(provider))
                .with_safe_default_protocol_versions()
                .map_err(Error::internal)?
                .with_root_certificates(roots)
                .with_no_client_auth(),
        )
    }

    pub fn new() -> Result<Self> {
        let tls = Self::tls_config()?;
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls.clone())
            .https_only(true)
            .timeout(Duration::from_secs(20))
            .build()?;
        let image_http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5
                    || !crate::commands::google_photo::trusted(attempt.url())
                {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self(http, image_http, None))
    }

    pub async fn request_code(&self, email: &str) -> Result<()> {
        let body = serde_json::json!({ "email": email, "type": "sign-in" });
        let resp = self
            .neon_post("/email-otp/send-verification-otp", &body, None)
            .await?;
        neon_ok(resp).await
    }

    pub async fn verify_code(&self, email: &str, code: &str) -> Result<TokenPair> {
        let body = serde_json::json!({ "email": email, "otp": code });
        let resp = self.neon_post("/sign-in/email-otp", &body, None).await?;
        self.finish_neon_sign_in(resp).await
    }

    pub async fn sign_in_password(&self, email: &str, password: &str) -> Result<TokenPair> {
        let body = serde_json::json!({ "email": email, "password": password });
        let resp = self.neon_post("/sign-in/email", &body, None).await?;
        self.finish_neon_sign_in(resp).await
    }

    pub async fn sign_up_password(
        &self,
        email: &str,
        password: &str,
        name: &str,
    ) -> Result<TokenPair> {
        let body = serde_json::json!({ "email": email, "password": password, "name": name });
        let resp = self.neon_post("/sign-up/email", &body, None).await?;
        self.finish_neon_sign_in(resp).await
    }

    /// Downloads a trusted Google profile picture (at most 2 MB, JPEG, PNG or WebP).
    pub async fn image(&self, url: &str) -> Result<(String, Vec<u8>)> {
        const MAX_BYTES: usize = 2_000_000;
        let unavailable = || Error::Api("Google Photo Unavailable".into());
        let url = reqwest::Url::parse(url).map_err(Error::internal)?;
        if !crate::commands::google_photo::trusted(&url) {
            return Err(unavailable());
        }
        let resp = self.1.get(url).send().await?;
        let mime = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(';').next().unwrap_or_default().trim().to_owned())
            .unwrap_or_default();
        if !resp.status().is_success()
            || !crate::commands::google_photo::trusted(resp.url())
            || !matches!(mime.as_str(), "image/jpeg" | "image/png" | "image/webp")
            || resp.content_length().is_some_and(|n| n > MAX_BYTES as u64)
        {
            return Err(unavailable());
        }
        let bytes = resp.bytes().await?;
        if bytes.len() > MAX_BYTES {
            return Err(unavailable());
        }
        Ok((mime, bytes.to_vec()))
    }

    pub async fn google(&self, id_token: &str) -> Result<TokenPair> {
        let body = api_types::GoogleSignIn {
            id_token: id_token.into(),
            platform: PLATFORM,
        };
        let mut pair: TokenPair = read(self.post("/v1/auth/google", &body, None).await?).await?;
        pair.refresh_token = format!("{API_REFRESH_PREFIX}{}", pair.refresh_token);
        Ok(pair)
    }

    /// Exchanges a stored refresh token for a fresh access JWT. Prefixed `api:` tokens belong
    /// to `/v1/auth/google` sessions; others belong to Neon Auth. A 401 means the session ended.
    pub async fn refresh(&self, session_token: &str) -> Result<TokenPair> {
        if let Some(raw) = session_token.strip_prefix(API_REFRESH_PREFIX) {
            let body = api_types::RefreshRequest {
                refresh_token: raw.to_string(),
            };
            let resp = self.post("/v1/auth/refresh", &body, None).await?;
            if resp.status() == StatusCode::UNAUTHORIZED {
                return Err(Error::SignedOut);
            }
            let mut pair: TokenPair = read(resp).await?;
            pair.refresh_token = format!("{API_REFRESH_PREFIX}{}", pair.refresh_token);
            return Ok(pair);
        }
        let mut req = self
            .0
            .get(neon_url("/token"))
            .header("origin", NEON_AUTH_ORIGIN);
        req = apply_neon_auth(req, session_token);
        let resp = req.send().await?;
        if resp.status() == StatusCode::UNAUTHORIZED {
            return Err(Error::SignedOut);
        }
        let body: NeonTokenResponse = neon_read(resp).await?;
        let expires_in = jwt_ttl_secs(&body.token).unwrap_or(DEFAULT_JWT_TTL_SECS);
        Ok(TokenPair {
            access_token: body.token,
            expires_in,
            refresh_token: session_token.to_string(),
        })
    }

    pub async fn logout(&self, session_token: &str) -> Result<()> {
        if let Some(raw) = session_token.strip_prefix(API_REFRESH_PREFIX) {
            let body = api_types::RefreshRequest {
                refresh_token: raw.to_string(),
            };
            let resp = self.post("/v1/auth/refresh", &body, None).await?;
            if resp.status() == StatusCode::UNAUTHORIZED {
                return Ok(());
            }
            let pair: TokenPair = read(resp).await?;
            let resp = self
                .post("/v1/auth/logout", &(), Some(&pair.access_token))
                .await?;
            return ok(resp).await;
        }
        let resp = self
            .neon_post("/sign-out", &serde_json::json!({}), Some(session_token))
            .await?;
        neon_ok(resp).await
    }

    async fn finish_neon_sign_in(&self, resp: Response) -> Result<TokenPair> {
        let session_token = Self::neon_session(resp).await?;
        self.refresh(&session_token).await
    }

    async fn neon_session(resp: Response) -> Result<String> {
        if !resp.status().is_success() {
            return Err(neon_problem(resp).await);
        }
        // The JSON token can be unsigned. Preserve Neon's signed cookie verbatim
        // for the initial /token exchange, subsequent refreshes and sign-out.
        if let Some(cookie) = neon_session_cookie(&resp) {
            return Ok(cookie);
        }
        let header_token = resp
            .headers()
            .get("set-auth-token")
            .and_then(|v| v.to_str().ok())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let body: NeonAuthResponse = resp.json().await.unwrap_or(NeonAuthResponse {
            token: None,
            url: None,
            redirect: None,
        });
        if body.token.is_none()
            && header_token.is_none()
            && (body.redirect == Some(true) || body.url.is_some())
        {
            return Err(Error::Api("Google Sign-In Redirect Unsupported".into()));
        }
        body.token
            .filter(|s| !s.is_empty())
            .or(header_token)
            .ok_or_else(|| Error::internal("Neon Auth did not return a session token"))
    }

    /// The account settings and their version (the `ETag`, for `PATCH /v1/me`).
    pub async fn me(&self, token: &str) -> Result<Option<(Me, i32)>> {
        let Some(resp) = self
            .send(self.0.get(self.scoped_url("/v1/me")), token)
            .await?
        else {
            return Ok(None);
        };
        let version = etag(&resp);
        let me = read(resp).await?;
        Ok(Some((
            me,
            version.ok_or_else(|| Error::internal("no ETag"))?,
        )))
    }

    /// Sends with the bearer token. `None` when the token was refused, so the caller refreshes
    /// and retries once (see `State::authed`).
    async fn send(&self, req: RequestBuilder, token: &str) -> Result<Option<Response>> {
        let resp = req.bearer_auth(token).send().await?;
        Ok((resp.status() != StatusCode::UNAUTHORIZED).then_some(resp))
    }

    async fn post<B: Serialize>(
        &self,
        path: &str,
        body: &B,
        bearer: Option<&str>,
    ) -> Result<Response> {
        let mut req = self.0.post(url(path)).json(body);
        if let Some(token) = bearer {
            req = req.bearer_auth(token);
        }
        Ok(req.send().await?)
    }

    async fn neon_post<B: Serialize>(
        &self,
        path: &str,
        body: &B,
        session: Option<&str>,
    ) -> Result<Response> {
        let mut req = self
            .0
            .post(neon_url(path))
            .header("origin", NEON_AUTH_ORIGIN)
            .json(body);
        if let Some(token) = session {
            req = apply_neon_auth(req, token);
        }
        Ok(req.send().await?)
    }
}

fn apply_neon_auth(req: RequestBuilder, session: &str) -> RequestBuilder {
    if session.contains('=') {
        req.header("cookie", session)
    } else {
        req.bearer_auth(session)
    }
}

fn url(path: &str) -> String {
    format!("{BASE_URL}{path}")
}

fn neon_url(path: &str) -> String {
    format!("{}{path}", NEON_AUTH_URL.trim_end_matches('/'))
}

fn neon_session_cookie(resp: &Response) -> Option<String> {
    for value in resp.headers().get_all("set-cookie") {
        let Ok(cookie) = value.to_str() else {
            continue;
        };
        if let Some(rest) = cookie.split(';').next()
            && let Some((name, val)) = rest.split_once('=')
            && (name == "session_token" || name.ends_with(".session_token"))
            && !val.is_empty()
        {
            return Some(rest.to_string());
        }
    }
    None
}

fn jwt_ttl_secs(token: &str) -> Option<i64> {
    let payload_b64 = token.split('.').nth(1)?;
    let bytes = B64.decode(payload_b64).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let exp = value.get("exp")?.as_i64()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some((exp - now).max(60))
}

async fn neon_read<T: DeserializeOwned>(resp: Response) -> Result<T> {
    if resp.status().is_success() {
        Ok(resp.json().await?)
    } else {
        Err(neon_problem(resp).await)
    }
}

async fn neon_ok(resp: Response) -> Result<()> {
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(neon_problem(resp).await)
    }
}

async fn neon_problem(resp: Response) -> Error {
    let status = resp.status();
    match resp.json::<serde_json::Value>().await {
        Ok(v) => {
            let msg = v
                .get("message")
                .or_else(|| v.get("error"))
                .and_then(|m| m.as_str())
                .unwrap_or("Authentication failed");
            Error::Api(msg.to_string())
        }
        Err(_) => Error::internal(format!("Auth HTTP {status}")),
    }
}

/// The version from an `ETag: "<n>"` header.
fn etag(resp: &Response) -> Option<i32> {
    resp.headers()
        .get("etag")?
        .to_str()
        .ok()?
        .trim_matches('"')
        .parse()
        .ok()
}

async fn read<T: DeserializeOwned>(resp: Response) -> Result<T> {
    if resp.status().is_success() {
        Ok(resp.json().await?)
    } else {
        Err(problem(resp).await)
    }
}

async fn ok(resp: Response) -> Result<()> {
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(problem(resp).await)
    }
}

async fn problem(resp: Response) -> Error {
    let status = resp.status();
    match resp.json::<Problem>().await {
        Ok(p) => Error::Api(p.title),
        Err(_) => Error::internal(format!("HTTP {status}")),
    }
}
