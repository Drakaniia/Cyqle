//! HTTP client for the API (spec §4.2: the Rust core owns all network access).

mod data_rights;
mod sharing;
mod tracking;

use crate::error::{Error, Result};
use api_types::{Me, OtpRequest, OtpVerify, Platform, Problem, RefreshRequest, TokenPair};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::sync::Arc;
use std::time::Duration;

/// Build with `CYQLE_API_URL` set to point at another environment.
const BASE_URL: &str = match option_env!("CYQLE_API_URL") {
    Some(url) => url,
    None => "https://cyqle-api-staging.ovpcasss.workers.dev",
};

#[cfg(target_os = "ios")]
pub const PLATFORM: Platform = Platform::Ios;
#[cfg(not(target_os = "ios"))]
pub const PLATFORM: Platform = Platform::Android;

pub struct Api(reqwest::Client);

impl Api {
    pub fn new() -> Result<Self> {
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        #[allow(
            deprecated,
            reason = "ring lacks post-quantum key exchange; aws-lc-rs needs CMake in the NDK build"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .map_err(Error::internal)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .https_only(true)
            .timeout(Duration::from_secs(20))
            .build()?;
        Ok(Self(client))
    }

    pub async fn request_code(&self, email: &str) -> Result<()> {
        let body = OtpRequest {
            email: email.into(),
        };
        let resp = self.post("/v1/auth/otp/request", &body, None).await?;
        ok(resp).await
    }

    pub async fn verify_code(&self, email: &str, code: &str) -> Result<TokenPair> {
        let body = OtpVerify {
            email: email.into(),
            code: code.into(),
            platform: PLATFORM,
        };
        read(self.post("/v1/auth/otp/verify", &body, None).await?).await
    }

    pub async fn google(&self, id_token: &str) -> Result<TokenPair> {
        let body = api_types::GoogleSignIn {
            id_token: id_token.into(),
            platform: PLATFORM,
        };
        read(self.post("/v1/auth/google", &body, None).await?).await
    }

    /// A 401 means the refresh token is dead: the session is over.
    pub async fn refresh(&self, refresh_token: &str) -> Result<TokenPair> {
        let body = RefreshRequest {
            refresh_token: refresh_token.into(),
        };
        let resp = self.post("/v1/auth/refresh", &body, None).await?;
        if resp.status() == StatusCode::UNAUTHORIZED {
            return Err(Error::SignedOut);
        }
        read(resp).await
    }

    pub async fn logout(&self, access_token: &str) -> Result<()> {
        ok(self
            .post("/v1/auth/logout", &(), Some(access_token))
            .await?)
        .await
    }

    /// The account settings and their version (the `ETag`, for `PATCH /v1/me`).
    pub async fn me(&self, token: &str) -> Result<Option<(Me, i32)>> {
        let Some(resp) = self.send(self.0.get(url("/v1/me")), token).await? else {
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
}

fn url(path: &str) -> String {
    format!("{BASE_URL}{path}")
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
