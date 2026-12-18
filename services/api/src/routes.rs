//! Phase 3 tracking routes: cycles, day logs, the symptom catalog, predictions and the snapshot. Split from
//! `entry.rs` to keep that file to the Worker plumbing and auth routes.

use crate::entry::{
    authenticate, connect, if_match, internal, json, json_body_bytes, keys, with_etag,
};
use crate::error::{ApiError, ApiResult};
use crate::write::{Idempotency, Reply};
use crate::{bbt, catalog, cycles, fertility_tests, logs, predictions, snapshot};
use api_types::{BbtLogPut, CycleCreate, CyclePatch, DayLogPut, TestLogPut, TestType};
use chrono::NaiveDate;
use serde::de::DeserializeOwned;
use uuid::Uuid;
use worker::{Env, Method, Request, Response};

/// Answers a tracking route, or `None` when `segments` names none.
pub async fn route(req: &mut Request, env: &Env, segments: &[&str]) -> Option<ApiResult<Response>> {
    let method = req.method();
    let known = matches!(
        (&method, segments),
        (Method::Get | Method::Post, ["v1", "cycles"])
            | (Method::Patch | Method::Delete, ["v1", "cycles", _])
            | (Method::Get, ["v1", "logs"])
            | (Method::Put | Method::Delete, ["v1", "logs", _])
            | (Method::Get, ["v1", "bbt"])
            | (Method::Put | Method::Delete, ["v1", "bbt", _])
            | (Method::Get, ["v1", "tests"])
            | (Method::Put, ["v1", "tests", _])
            | (Method::Delete, ["v1", "tests", _, _])
            | (Method::Get, ["v1", "catalog", "symptoms"])
            | (Method::Get, ["v1", "predictions"])
            | (Method::Get, ["v1", "snapshot"])
    );
    if !known {
        return None;
    }
    Some(handle(req, env, method, segments).await)
}

async fn handle(
    req: &mut Request,
    env: &Env,
    method: Method,
    segments: &[&str],
) -> ApiResult<Response> {
    if let (Method::Get, ["v1", "catalog", "symptoms"]) = (&method, segments) {
        let known = query(req, "version")?
            .map(|v| {
                v.parse()
                    .map_err(|_| ApiError::client(400, "Invalid Version"))
            })
            .transpose()?;
        return match catalog::symptoms(&connect(env).await?, known).await? {
            Some(cat) => json(&cat),
            None => Ok(Response::empty().map_err(internal)?.with_status(304)),
        };
    }
    let user = authenticate(req, env)?.sub;
    let mut client = connect(env).await?;
    let keys = keys(env)?;
    let reply = match (&method, segments) {
        (Method::Get, ["v1", "cycles"]) => {
            let limit = query(req, "limit")?
                .map(|v| {
                    v.parse()
                        .map_err(|_| ApiError::client(400, "Invalid Limit"))
                })
                .transpose()?;
            let cursor = query(req, "cursor")?;
            let page = cycles::list(&mut client, user, cursor.as_deref(), limit).await?;
            return json(&page);
        }
        (Method::Post, ["v1", "cycles"]) => {
            let (body, idem) = write_body::<CycleCreate>(req).await?;
            cycles::create(&mut client, &keys, user, idem.as_ref(), &body).await?
        }
        (Method::Patch, ["v1", "cycles", id]) => {
            let id = cycle_id(id)?;
            let if_match = if_match(req)?;
            let (body, idem) = write_body::<CyclePatch>(req).await?;
            cycles::patch(&mut client, &keys, user, id, if_match, idem.as_ref(), &body).await?
        }
        (Method::Delete, ["v1", "cycles", id]) => {
            let id = cycle_id(id)?;
            let if_match = if_match(req)?;
            let idem = idempotency(req, &[])?;
            cycles::delete(&mut client, &keys, user, id, if_match, idem.as_ref()).await?
        }
        (Method::Get, ["v1", "logs"]) => {
            let from = date_query(req, "from")?;
            let to = date_query(req, "to")?;
            return json(&logs::range(&mut client, &keys, user, from, to).await?);
        }
        (Method::Put, ["v1", "logs", date]) => {
            let date = log_date(date)?;
            let if_match = if_match(req)?;
            let (body, idem) = write_body::<DayLogPut>(req).await?;
            logs::put(
                &mut client,
                &keys,
                user,
                date,
                if_match,
                idem.as_ref(),
                &body,
            )
            .await?
        }
        (Method::Delete, ["v1", "logs", date]) => {
            let date = log_date(date)?;
            let if_match = if_match(req)?;
            let idem = idempotency(req, &[])?;
            logs::delete(&mut client, &keys, user, date, if_match, idem.as_ref()).await?
        }
        (Method::Get, ["v1", "bbt"]) => {
            let from = date_query(req, "from")?;
            let to = date_query(req, "to")?;
            return json(&bbt::range(&mut client, &keys, user, from, to).await?);
        }
        (Method::Put, ["v1", "bbt", date]) => {
            let date = log_date(date)?;
            let if_match = if_match(req)?;
            let (body, idem) = write_body::<BbtLogPut>(req).await?;
            bbt::put(
                &mut client,
                &keys,
                user,
                date,
                if_match,
                idem.as_ref(),
                &body,
            )
            .await?
        }
        (Method::Delete, ["v1", "bbt", date]) => {
            let date = log_date(date)?;
            let if_match = if_match(req)?;
            let idem = idempotency(req, &[])?;
            bbt::delete(&mut client, &keys, user, date, if_match, idem.as_ref()).await?
        }
        (Method::Get, ["v1", "tests"]) => {
            let from = date_query(req, "from")?;
            let to = date_query(req, "to")?;
            return json(&fertility_tests::range(&mut client, &keys, user, from, to).await?);
        }
        (Method::Put, ["v1", "tests", date]) => {
            let date = log_date(date)?;
            let if_match = if_match(req)?;
            let (body, idem) = write_body::<TestLogPut>(req).await?;
            fertility_tests::put(
                &mut client,
                &keys,
                user,
                date,
                if_match,
                idem.as_ref(),
                &body,
            )
            .await?
        }
        (Method::Delete, ["v1", "tests", date, kind]) => {
            let date = log_date(date)?;
            let kind =
                TestType::parse(kind).ok_or_else(|| ApiError::client(400, "Invalid Test Type"))?;
            let if_match = if_match(req)?;
            let idem = idempotency(req, &[])?;
            fertility_tests::delete(
                &mut client,
                &keys,
                user,
                date,
                kind,
                if_match,
                idem.as_ref(),
            )
            .await?
        }
        (Method::Get, ["v1", "predictions"]) => {
            return json(&predictions::get(&mut client, &keys, user).await?);
        }
        (Method::Get, ["v1", "snapshot"]) => {
            let since = query(req, "since")?
                .map(|v| {
                    v.parse()
                        .map_err(|_| ApiError::client(400, "Invalid Since"))
                })
                .transpose()?
                .unwrap_or(0);
            return json(&snapshot::get(&mut client, &keys, user, since).await?);
        }
        _ => return Err(ApiError::client(404, "Not Found")),
    };
    respond(reply)
}

/// The JSON body and, when the client sent one, its `Idempotency-Key` bound to that body.
async fn write_body<T: DeserializeOwned>(req: &mut Request) -> ApiResult<(T, Option<Idempotency>)> {
    let bytes = json_body_bytes(req).await?;
    let body =
        serde_json::from_slice(&bytes).map_err(|_| ApiError::client(400, "Invalid JSON Body"))?;
    Ok((body, idempotency(req, &bytes)?))
}

fn idempotency(req: &Request, body: &[u8]) -> ApiResult<Option<Idempotency>> {
    let key = req.headers().get("idempotency-key").map_err(internal)?;
    key.map(|k| Idempotency::new(&k, req.method().as_ref(), &req.path(), body))
        .transpose()
}

fn respond(reply: Reply) -> ApiResult<Response> {
    let resp = match reply.body {
        Some(body) => {
            let mut resp = Response::ok(body).map_err(internal)?;
            let ct = if reply.status >= 400 {
                "application/problem+json"
            } else {
                "application/json"
            };
            resp.headers_mut()
                .set("content-type", ct)
                .map_err(internal)?;
            resp
        }
        None => Response::empty().map_err(internal)?,
    }
    .with_status(reply.status);
    match reply.etag {
        Some(v) => with_etag(resp, v),
        None => Ok(resp),
    }
}

fn query(req: &Request, name: &str) -> ApiResult<Option<String>> {
    let url = req.url().map_err(internal)?;
    Ok(url
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned()))
}

fn date_query(req: &Request, name: &str) -> ApiResult<NaiveDate> {
    query(req, name)?
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| ApiError::client(400, "Invalid Date Range"))
}

fn cycle_id(id: &str) -> ApiResult<Uuid> {
    Uuid::try_parse(id).map_err(|_| ApiError::client(404, "Cycle Not Found"))
}

fn log_date(date: &str) -> ApiResult<NaiveDate> {
    date.parse()
        .map_err(|_| ApiError::client(400, "Invalid Date"))
}
