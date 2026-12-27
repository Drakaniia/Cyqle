//! Phase 3 tracking routes: cycles, day logs, the symptom catalog, predictions and the snapshot. Split from
//! `entry.rs` to keep that file to the Worker plumbing and auth routes.

use crate::entry::{
    authenticate, connect, if_match, internal, json, json_body_bytes, keys, resolve_user, with_etag,
};
use crate::error::{ApiError, ApiResult};
use crate::write::{Idempotency, Reply};
use crate::{
    bbt, catalog, cycles, devices, fertility_tests, life_stages, logs, me, predictions, pregnancy,
    reminders, sharing, snapshot,
};
use api_types::{
    BbtLogPut, CycleCreate, CyclePatch, DayLogPut, DeviceRegister, LifeStageCreate, MePatch,
    PregnancyCreate, PregnancyPatch, RemindersPut, ShareGrantPatch, ShareInviteCreate,
    ShareRedeemRequest, TestLogPut, TestType,
};
use jiff::civil::Date;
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
            | (Method::Get | Method::Post, ["v1", "life-stages"])
            | (Method::Get, ["v1", "pregnancies"])
            | (Method::Post, ["v1", "pregnancy"])
            | (Method::Patch, ["v1", "pregnancy", _])
            | (Method::Get | Method::Put, ["v1", "reminders"])
            | (Method::Post, ["v1", "devices"])
            | (Method::Post, ["v1", "shares", "invites"])
            | (Method::Post, ["v1", "shares", "redeem" | "activity"])
            | (Method::Get, ["v1", "shares"])
            | (Method::Patch | Method::Delete, ["v1", "shares", _])
            | (Method::Get, ["v1", "partner", _, "summary"])
            | (Method::Get, ["v1", "catalog", "symptoms"])
            | (Method::Get, ["v1", "predictions"])
            | (Method::Get, ["v1", "snapshot"])
            | (Method::Put, ["v1", "tracking-backup"])
    ) || is_partner_proxy(&method, segments);
    if !known {
        return None;
    }
    Some(handle(req, env, method, segments).await)
}

fn is_partner_proxy(method: &Method, segments: &[&str]) -> bool {
    let ["v1", "partner", _, rest @ ..] = segments else {
        return false;
    };
    matches!(
        (method, rest),
        (Method::Get | Method::Patch, ["me"])
            | (Method::Get | Method::Post, ["cycles"])
            | (Method::Patch | Method::Delete, ["cycles", _])
            | (Method::Get, ["logs"])
            | (Method::Put | Method::Delete, ["logs", _])
            | (Method::Get, ["bbt"])
            | (Method::Put | Method::Delete, ["bbt", _])
            | (Method::Get, ["tests"])
            | (Method::Put, ["tests", _])
            | (Method::Delete, ["tests", _, _])
            | (Method::Get | Method::Post, ["life-stages"])
            | (Method::Get, ["pregnancies"])
            | (Method::Post, ["pregnancy"])
            | (Method::Patch, ["pregnancy", _])
            | (Method::Get | Method::Put, ["reminders"])
            | (Method::Get, ["predictions"])
            | (Method::Get, ["snapshot"])
    )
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
    let claims = authenticate(req, env).await?;
    let mut client = connect(env).await?;
    let keys = keys(env)?;
    let user = resolve_user(&client, &keys, &claims).await?;
    let (user, effective): (Uuid, Vec<&str>) = if is_partner_proxy(&method, segments) {
        let owner_id =
            Uuid::try_parse(segments[2]).map_err(|_| ApiError::client(404, "Share Not Found"))?;
        sharing::require_full_control(&mut client, user, owner_id).await?;
        let mut eff = vec!["v1"];
        eff.extend_from_slice(&segments[3..]);
        (owner_id, eff)
    } else {
        (user, segments.to_vec())
    };
    let reply = match (&method, effective.as_slice()) {
        (Method::Put, ["v1", "tracking-backup"]) => {
            let bytes = json_body_bytes(req).await?;
            if bytes.len() > api_types::MAX_BACKUP_BYTES {
                return Err(ApiError::client(413, "Backup Too Large"));
            }
            let body = serde_json::from_slice(&bytes)
                .map_err(|_| ApiError::client(400, "Invalid Backup"))?;
            let idem = idempotency(req, &bytes)?;
            crate::backup::replace(&mut client, &keys, user, idem.as_ref(), body).await?
        }
        (Method::Get, ["v1", "me"]) => {
            let (profile, version) = me::get(&mut client, &keys, user).await?;
            return with_etag(json(&profile)?, version);
        }
        (Method::Patch, ["v1", "me"]) => {
            let version = if_match(req)?;
            let (body, _) = write_body::<MePatch>(req).await?;
            let (profile, version) = me::patch(&mut client, &keys, user, version, &body).await?;
            return with_etag(json(&profile)?, version);
        }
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
        (Method::Get, ["v1", "life-stages"]) => {
            return json(&life_stages::list(&mut client, user).await?);
        }
        (Method::Post, ["v1", "life-stages"]) => {
            let (body, idem) = write_body::<LifeStageCreate>(req).await?;
            life_stages::create(&mut client, &keys, user, idem.as_ref(), &body).await?
        }
        (Method::Get, ["v1", "pregnancies"]) => {
            return json(&pregnancy::list(&mut client, user).await?);
        }
        (Method::Post, ["v1", "pregnancy"]) => {
            let (body, idem) = write_body::<PregnancyCreate>(req).await?;
            pregnancy::create(&mut client, &keys, user, idem.as_ref(), &body).await?
        }
        (Method::Patch, ["v1", "pregnancy", id]) => {
            let id =
                Uuid::try_parse(id).map_err(|_| ApiError::client(404, "Pregnancy Not Found"))?;
            let if_match = if_match(req)?;
            let (body, idem) = write_body::<PregnancyPatch>(req).await?;
            pregnancy::patch(&mut client, &keys, user, id, if_match, idem.as_ref(), &body).await?
        }
        (Method::Get, ["v1", "reminders"]) => {
            return json(&reminders::list(&mut client, &keys, user).await?);
        }
        (Method::Put, ["v1", "reminders"]) => {
            let (body, idem) = write_body::<RemindersPut>(req).await?;
            reminders::put(&mut client, &keys, user, idem.as_ref(), &body).await?
        }
        (Method::Post, ["v1", "devices"]) => {
            let (body, _) = write_body::<DeviceRegister>(req).await?;
            return json(&devices::register(&mut client, &keys, user, &body).await?);
        }
        (Method::Post, ["v1", "shares", "invites"]) => {
            let (body, _) = write_body::<ShareInviteCreate>(req).await?;
            let invite = sharing::create_invite(&mut client, &keys, user, &body).await?;
            return Ok(json(&invite)?.with_status(201));
        }
        (Method::Post, ["v1", "shares", "activity"]) => {
            let (body, _) = write_body::<api_types::ShareAction>(req).await?;
            sharing::act(&mut client, &keys, user, &body).await?;
            return Ok(Response::empty().map_err(internal)?.with_status(204));
        }
        (Method::Post, ["v1", "shares", "redeem"]) => {
            let (body, _) = write_body::<ShareRedeemRequest>(req).await?;
            return json(&sharing::redeem_invite(&mut client, &keys, user, &body).await?);
        }
        (Method::Get, ["v1", "shares"]) => {
            return json(&sharing::list(&mut client, &keys, user).await?);
        }
        (Method::Patch, ["v1", "shares", id]) => {
            let id = Uuid::try_parse(id).map_err(|_| ApiError::client(404, "Share Not Found"))?;
            let (body, _) = write_body::<ShareGrantPatch>(req).await?;
            return json(&sharing::patch_grant(&mut client, &keys, user, id, &body).await?);
        }
        (Method::Delete, ["v1", "shares", id]) => {
            let id = Uuid::try_parse(id).map_err(|_| ApiError::client(404, "Share Not Found"))?;
            sharing::revoke_grant(&mut client, user, id).await?;
            return Ok(Response::empty().map_err(internal)?.with_status(204));
        }
        (Method::Get, ["v1", "partner", owner_id, "summary"]) => {
            let owner_id =
                Uuid::try_parse(owner_id).map_err(|_| ApiError::client(404, "Share Not Found"))?;
            return json(&sharing::partner_summary(&mut client, &keys, user, owner_id).await?);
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

fn date_query(req: &Request, name: &str) -> ApiResult<Date> {
    query(req, name)?
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| ApiError::client(400, "Invalid Date Range"))
}

fn cycle_id(id: &str) -> ApiResult<Uuid> {
    Uuid::try_parse(id).map_err(|_| ApiError::client(404, "Cycle Not Found"))
}

fn log_date(date: &str) -> ApiResult<Date> {
    date.parse()
        .map_err(|_| ApiError::client(400, "Invalid Date"))
}
