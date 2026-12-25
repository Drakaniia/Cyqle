//! Worker entry point: routing, secrets, the Hyperdrive connection, and HTTP mapping.
//!
//! Secrets (`wrangler secret put <NAME> --env <env>`), each 32 bytes in standard base64:
//! `MASTER_KEY` (wraps DEKs), `EMAIL_HMAC_KEY` (email lookup hashes).
//! Vars: `NEON_AUTH_URL` (Neon Auth base URL), `NEON_AUTH_JWKS_URL` (JWKS endpoint URL),
//! `KEY_VERSION` (of `MASTER_KEY`, default 1).
//! Rate limit bindings, per client IP: `AUTH_LIMITER` (auth paths), `API_LIMITER` (the rest).

use crate::auth::jwt::{Claims as SessionClaims, Jwt};
use crate::auth::neon::{self, Jwks};
use crate::auth::{google, session};
use crate::crypto::ServerKeys;
use crate::data_rights::{self, ExportObjectStore};
use crate::error::{ApiError, ApiResult};
use crate::me;
use crate::telemetry::{format_request_log, route_label};
use api_types::{GoogleSignIn, MePatch, Problem, RefreshRequest};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::cell::RefCell;
use tokio_postgres::Client;
use uuid::Uuid;
use worker::postgres_tls::PassthroughTls;
use worker::{
    Context, Date, Env, Fetch, Method, Request, Response, Result, Url, console_error, console_log,
    event,
};

const JWKS_TTL_SECS: i64 = 300;

thread_local! {
    static JWKS_CACHE: RefCell<Option<(String, Jwks, i64)>> = const { RefCell::new(None) };
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let start_ms = Date::now().as_millis();
    let request_id = req
        .headers()
        .get("cf-ray")
        .ok()
        .flatten()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            let mut bytes = [0u8; 16];
            let _ = getrandom::fill(&mut bytes);
            uuid::Builder::from_random_bytes(bytes)
                .into_uuid()
                .to_string()
        });
    let method = req.method().to_string();
    let path = req.path();
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    let route_name = route_label(&method, &segments);

    let (mut resp, err_msg) = match route(&mut req, &env).await {
        Ok(resp) => (resp, None),
        Err(e) => {
            let err_msg = match &e {
                ApiError::Internal(msg) => Some(msg.clone()),
                ApiError::Client(_) => None,
            };
            (problem(e.into_problem())?, err_msg)
        }
    };

    let duration_ms = Date::now().as_millis().saturating_sub(start_ms);
    let status = resp.status_code();
    let log_line = format_request_log(
        &request_id,
        &method,
        route_name,
        status,
        duration_ms,
        err_msg.as_deref(),
    );
    if status >= 500 {
        console_error!("{log_line}");
    } else {
        console_log!("{log_line}");
    }

    let _ = resp.headers_mut().set("x-request-id", &request_id);
    Ok(resp)
}

async fn route(req: &mut Request, env: &Env) -> ApiResult<Response> {
    let path = req.path();
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    rate_limit(req, env, segments.get(1) == Some(&"auth")).await?;
    if let Some(resp) = crate::routes::route(req, env, &segments).await {
        return resp;
    }
    match (req.method(), segments.as_slice()) {
        (Method::Get, ["v1", "health"]) => health(env).await,
        (Method::Post, ["v1", "auth", "google"]) => {
            let body: GoogleSignIn = json_body(req).await?;
            let (sub, email) = google_identity(env, &body.id_token).await?;
            let (client, keys) = (connect(env).await?, keys(env)?);
            let user = google::sign_in(&client, &keys, &sub, &email).await?;
            let pair =
                session::create(&client, &keys, &jwt(env)?, user, body.platform, now()).await?;
            json(&pair)
        }
        (Method::Post, ["v1", "auth", "refresh"]) => {
            let body: RefreshRequest = json_body(req).await?;
            let client = connect(env).await?;
            let pair =
                session::refresh(&client, &keys(env)?, &jwt(env)?, &body.refresh_token, now())
                    .await?;
            json(&pair)
        }
        (Method::Post, ["v1", "auth", "logout"]) => match authenticate(req, env).await? {
            AuthIdentity::Session(claims) => {
                session::revoke(&mut connect(env).await?, claims.sub, claims.sid).await?;
                no_content()
            }
            AuthIdentity::Neon(_) => no_content(),
        },
        (Method::Get, ["v1", "me"]) => {
            let claims = authenticate(req, env).await?;
            let mut client = connect(env).await?;
            let keys = keys(env)?;
            let user = resolve_user(&client, &keys, &claims).await?;
            let (me, version) = me::get(&mut client, &keys, user).await?;
            with_etag(json(&me)?, version)
        }
        (Method::Patch, ["v1", "me"]) => {
            let claims = authenticate(req, env).await?;
            let if_match = if_match(req)?;
            let body: MePatch = json_body(req).await?;
            let mut client = connect(env).await?;
            let keys = keys(env)?;
            let user = resolve_user(&client, &keys, &claims).await?;
            let (me, version) = me::patch(&mut client, &keys, user, if_match, &body).await?;
            with_etag(json(&me)?, version)
        }
        (Method::Delete, ["v1", "me"]) => {
            let claims = authenticate(req, env).await?;
            let mut client = connect(env).await?;
            let keys = keys(env)?;
            let user = resolve_user(&client, &keys, &claims).await?;
            json(&data_rights::delete_account(&mut client, user).await?)
        }
        (Method::Post, ["v1", "me", "export"]) => {
            let claims = authenticate(req, env).await?;
            let mut client = connect(env).await?;
            let keys = keys(env)?;
            let user = resolve_user(&client, &keys, &claims).await?;
            if let Ok(bucket) = env.bucket("EXPORTS") {
                let store = R2ExportStore(bucket);
                json(
                    &data_rights::create_stored_export(&mut client, &keys, user, now(), &store)
                        .await?,
                )
            } else {
                json(&data_rights::create_inline_export(&mut client, &keys, user, now()).await?)
            }
        }
        (Method::Get, ["v1", "me", "export", id]) => {
            let claims = authenticate(req, env).await?;
            let export_id = Uuid::try_parse(id)
                .map_err(|_| ApiError::client(404, "Export Not Found Or Expired"))?;
            let bucket = env
                .bucket("EXPORTS")
                .map_err(|_| ApiError::client(404, "Export Not Found Or Expired"))?;
            let mut client = connect(env).await?;
            let keys = keys(env)?;
            let user = resolve_user(&client, &keys, &claims).await?;
            let bytes = data_rights::download_stored_export(
                &mut client,
                &keys,
                user,
                export_id,
                &R2ExportStore(bucket),
            )
            .await?;
            let mut resp = Response::from_bytes(bytes).map_err(internal)?;
            resp.headers_mut()
                .set("content-type", "application/json")
                .map_err(internal)?;
            Ok(resp)
        }
        _ => Err(ApiError::client(404, "Not Found")),
    }
}

/// Liveness plus one round trip to Postgres.
async fn health(env: &Env) -> ApiResult<Response> {
    let client = connect(env)
        .await
        .map_err(|_| ApiError::client(503, "Database Unavailable"))?;
    client
        .query_typed("select 1", &[])
        .await
        .map_err(|_| ApiError::client(503, "Database Unavailable"))?;
    Response::ok("ok").map_err(internal)
}

/// 429 once this client IP is over its budget. A missing binding is a 500: never fail open.
async fn rate_limit(req: &Request, env: &Env, auth: bool) -> ApiResult<()> {
    let binding = if auth { "AUTH_LIMITER" } else { "API_LIMITER" };
    // Cloudflare sets this header at the edge; clients cannot override it.
    let ip = req
        .headers()
        .get("cf-connecting-ip")
        .map_err(internal)?
        .unwrap_or_default();
    let outcome = env
        .rate_limiter(binding)
        .map_err(internal)?
        .limit(ip)
        .await
        .map_err(internal)?;
    if outcome.success {
        Ok(())
    } else {
        Err(ApiError::client(429, "Too Many Requests"))
    }
}

async fn fetch_jwks(jwks_url: &str, force_refresh: bool) -> ApiResult<Jwks> {
    let ts = now();
    if !force_refresh
        && let Some(jwks) = JWKS_CACHE.with(|cache| {
            let guard = cache.borrow();
            match guard.as_ref() {
                Some((cached_url, jwks, expires_at))
                    if cached_url == jwks_url && ts < *expires_at =>
                {
                    Some(jwks.clone())
                }
                _ => None,
            }
        })
    {
        return Ok(jwks);
    }

    let url = Url::parse(jwks_url).map_err(internal)?;
    let mut resp = Fetch::Url(url).send().await.map_err(internal)?;
    if resp.status_code() != 200 {
        return Err(internal(format!(
            "JWKS endpoint returned {}",
            resp.status_code()
        )));
    }
    let jwks: Jwks = resp.json().await.map_err(internal)?;
    JWKS_CACHE.with(|cache| {
        *cache.borrow_mut() = Some((jwks_url.to_string(), jwks.clone(), ts + JWKS_TTL_SECS));
    });
    Ok(jwks)
}

pub(crate) enum AuthIdentity {
    Neon(neon::Claims),
    Session(SessionClaims),
}

pub(crate) async fn resolve_user(
    client: &Client,
    keys: &ServerKeys,
    identity: &AuthIdentity,
) -> ApiResult<Uuid> {
    match identity {
        AuthIdentity::Neon(claims) => neon::resolve_user(client, keys, claims).await,
        AuthIdentity::Session(claims) => Ok(claims.sub),
    }
}

/// Has Google check the ID token's signature, then checks it is ours and current.
async fn google_identity(env: &Env, id_token: &str) -> ApiResult<(String, String)> {
    if !google::looks_like_id_token(id_token) {
        return Err(ApiError::client(401, "Invalid Google Token"));
    }
    let client_id = env.var("GOOGLE_CLIENT_ID").map_err(internal)?.to_string();
    let url = Url::parse_with_params(google::TOKENINFO_URL, &[("id_token", id_token)])
        .map_err(internal)?;
    let mut resp = Fetch::Url(url).send().await.map_err(internal)?;
    match resp.status_code() {
        200 => {}
        400 => return Err(ApiError::client(401, "Invalid Google Token")),
        status => return Err(internal(format!("tokeninfo answered {status}"))),
    }
    let info: google::TokenInfo = resp.json().await.map_err(internal)?;
    google::check_claims(&info, &client_id, now())
}

fn jwt(env: &Env) -> ApiResult<Jwt> {
    Jwt::new(&secret(env, "JWT_KEY")?).ok_or_else(|| ApiError::Internal("bad JWT_KEY".into()))
}

fn no_content() -> ApiResult<Response> {
    Ok(Response::empty().map_err(internal)?.with_status(204))
}

pub(crate) async fn authenticate(req: &Request, env: &Env) -> ApiResult<AuthIdentity> {
    let unauthorized = || ApiError::client(401, "Unauthorized");
    let header = req
        .headers()
        .get("authorization")
        .map_err(internal)?
        .ok_or_else(unauthorized)?;
    let token = header.strip_prefix("Bearer ").ok_or_else(unauthorized)?;
    // Native Google sign-in issues HS256 API session JWTs; Neon Auth issues EdDSA JWTs.
    if token.starts_with("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.") {
        return jwt(env)?
            .verify(token, now())
            .map(AuthIdentity::Session)
            .ok_or_else(unauthorized);
    }
    let jwks_url = env.var("NEON_AUTH_JWKS_URL").map_err(internal)?.to_string();
    let ts = now();
    let jwks = fetch_jwks(&jwks_url, false).await?;
    if let Some(claims) = neon::verify_jwt(token, &jwks, ts) {
        return Ok(AuthIdentity::Neon(claims));
    }
    // Retry once with a fresh JWKS fetch in case Neon Auth rotated its signing key.
    let fresh_jwks = fetch_jwks(&jwks_url, true).await?;
    neon::verify_jwt(token, &fresh_jwks, ts)
        .map(AuthIdentity::Neon)
        .ok_or_else(unauthorized)
}

/// The version from `If-Match: "<n>"`. 428 when absent, since `PATCH` must not overwrite blindly.
pub(crate) fn if_match(req: &Request) -> ApiResult<i32> {
    let value = req
        .headers()
        .get("if-match")
        .map_err(internal)?
        .ok_or_else(|| ApiError::client(428, "If-Match Required"))?;
    value
        .trim_start_matches("W/")
        .trim_matches('"')
        .parse()
        .map_err(|_| ApiError::client(412, "Precondition Failed"))
}

/// The raw body, for writes that hash it for `Idempotency-Key`.
pub(crate) async fn json_body_bytes(req: &mut Request) -> ApiResult<Vec<u8>> {
    req.bytes()
        .await
        .map_err(|_| ApiError::client(400, "Invalid JSON Body"))
}

async fn json_body<T: DeserializeOwned>(req: &mut Request) -> ApiResult<T> {
    req.json()
        .await
        .map_err(|_| ApiError::client(400, "Invalid JSON Body"))
}

pub(crate) fn json<T: Serialize>(value: &T) -> ApiResult<Response> {
    Response::from_json(value).map_err(internal)
}

pub(crate) fn with_etag(mut resp: Response, version: i32) -> ApiResult<Response> {
    resp.headers_mut()
        .set("etag", &format!("\"{version}\""))
        .map_err(internal)?;
    Ok(resp)
}

fn problem(p: Problem) -> Result<Response> {
    let status = p.status;
    let mut resp = Response::from_json(&p)?.with_status(status);
    resp.headers_mut()
        .set("content-type", "application/problem+json")?;
    Ok(resp)
}

pub(crate) fn keys(env: &Env) -> ApiResult<ServerKeys> {
    let version: i32 = match env.var("KEY_VERSION") {
        Ok(v) => v.to_string().parse().map_err(internal)?,
        Err(_) => 1,
    };
    let prev_bytes = optional_secret(env, "MASTER_KEY_PREV")?;
    let prev_version = match env.var("KEY_VERSION_PREV") {
        Ok(v) => v.to_string().parse().map_err(internal)?,
        Err(_) => version - 1,
    };
    let previous = prev_bytes.as_deref().map(|b| (b, prev_version));
    Ok(ServerKeys::with_previous(
        &secret(env, "MASTER_KEY")?,
        version,
        previous,
        &secret(env, "EMAIL_HMAC_KEY")?,
    )?)
}

fn optional_secret(env: &Env, name: &str) -> ApiResult<Option<Vec<u8>>> {
    let Ok(raw) = env.secret(name) else {
        return Ok(None);
    };
    let value = raw.to_string();
    if value.trim().is_empty() {
        return Ok(None);
    }
    STANDARD
        .decode(value.trim())
        .map(Some)
        .map_err(|e| ApiError::Internal(format!("{name} is not base64: {e}")))
}

fn secret(env: &Env, name: &str) -> ApiResult<Vec<u8>> {
    let value = env.secret(name).map_err(internal)?.to_string();
    STANDARD
        .decode(value.trim())
        .map_err(|e| ApiError::Internal(format!("{name} is not base64: {e}")))
}

fn now() -> i64 {
    // Unix milliseconds fit an i64 until the year 292 million.
    (Date::now().as_millis() / 1000) as i64
}

pub(crate) fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::Internal(e.to_string())
}

struct R2ExportStore(worker::Bucket);

impl ExportObjectStore for R2ExportStore {
    async fn put_encrypted(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.0.put(key, bytes).execute().await.map_err(internal)?;
        Ok(())
    }

    async fn get_encrypted(&self, key: &str) -> ApiResult<Option<Vec<u8>>> {
        let Some(obj) = self.0.get(key).execute().await.map_err(internal)? else {
            return Ok(None);
        };
        let Some(body) = obj.body() else {
            return Ok(None);
        };
        let bytes = body.bytes().await.map_err(internal)?;
        Ok(Some(bytes))
    }
}

pub(crate) async fn connect(env: &Env) -> ApiResult<Client> {
    let hd = env.hyperdrive("HYPERDRIVE").map_err(internal)?;
    let config: tokio_postgres::Config = hd
        .connection_string()
        .parse()
        .map_err(|e| ApiError::Internal(format!("bad connection string: {e}")))?;
    let (client, conn) = config
        .connect_raw(hd.connect().map_err(internal)?, PassthroughTls)
        .await?;
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = conn.await {
            console_error!("postgres connection: {e}");
        }
    });
    Ok(client)
}
