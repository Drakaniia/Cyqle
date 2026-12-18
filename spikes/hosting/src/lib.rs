//! Throwaway hosting spike (roadmap Epic 1.1, gate G1): workers-rs on Workers Free,
//! tokio-postgres through Hyperdrive to Neon, a Worker secret, and Cron → Queue → consumer.
//!
//! Routes:
//! All queries use the `*_typed` calls: unnamed statements, because named ones (prepare, then
//! Close on drop) broke the second statement on a Hyperdrive connection.
//!
//! - `GET /db`: one `select` through Hyperdrive. Reports wall time for connect + query.
//! - `POST /seed`: writes one user's wrapped DEK and a year (365 rows) of encrypted day logs.
//! - `GET /bench`: reads the year in one query, unwraps the DEK with `MASTER_KEY`, decrypts every
//!   row, runs `predict()`. CPU time per request comes from `wrangler tail` (`cpuTime`), because
//!   the Workers clock does not advance during pure CPU work.
//!   `?crypto=web` decrypts with WebCrypto (native AES-GCM) to compare CPU time.
//! - `POST /notify`: sends one message to the queue, like the cron does.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use chrono::{DateTime, Days, NaiveDate};
use cycle_engine::{Input, Period, predict};
use js_sys::{Array, Object, Promise, Reflect, Uint8Array};
use serde::{Deserialize, Serialize};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use worker::postgres_tls::PassthroughTls;
use worker::*;

const USER_ID: i64 = 1;

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();
    match (req.method(), path.as_str()) {
        (Method::Get, "/db") => db(&env).await,
        (Method::Post, "/seed") => {
            // ?chunk=N splits the year insert into N-row statements (default: one statement).
            let chunk = req
                .url()?
                .query_pairs()
                .find(|(k, _)| k == "chunk")
                .and_then(|(_, v)| v.parse().ok());
            seed(&env, chunk.unwrap_or(365)).await
        }
        // ?crypto=web decrypts with WebCrypto instead of the WASM `aes-gcm` crate.
        (Method::Get, "/bench") => {
            let web = req
                .url()?
                .query_pairs()
                .any(|(k, v)| k == "crypto" && v == "web");
            bench(&env, web).await
        }
        (Method::Post, "/notify") => {
            send_tick(&env, "manual").await?;
            Response::ok("queued")
        }
        _ => Response::error("not found", 404),
    }
}

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    if let Err(e) = send_tick(&env, &event.cron()).await {
        console_error!("cron send failed: {e}");
    }
}

#[derive(Serialize, Deserialize)]
struct Tick {
    source: String,
    sent_ms: f64,
}

/// The notifier shape: one message carries a batch of work, so 1 cron tick costs ~3 queue ops
/// (write, read, delete) against the 10k/day free limit.
async fn send_tick(env: &Env, source: &str) -> Result<()> {
    let tick = Tick {
        source: source.into(),
        sent_ms: Date::now().as_millis() as f64,
    };
    env.queue("NOTIFY")?.send(tick).await
}

#[event(queue)]
async fn consume(batch: MessageBatch<Tick>, _env: Env, _ctx: Context) -> Result<()> {
    for msg in batch.messages()? {
        let t = msg.body();
        let lag = Date::now().as_millis() as f64 - t.sent_ms;
        console_log!("queue tick from {} after {lag} ms", t.source);
        msg.ack();
    }
    Ok(())
}

async fn connect(env: &Env) -> Result<Client> {
    let hd = env.hyperdrive("HYPERDRIVE")?;
    let config: tokio_postgres::Config = hd
        .connection_string()
        .parse()
        .map_err(|e| Error::RustError(format!("bad connection string: {e}")))?;
    let (client, conn) = config
        .connect_raw(hd.connect()?, PassthroughTls)
        .await
        .map_err(pg)?;
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = conn.await {
            console_error!("postgres connection: {e}");
        }
    });
    Ok(client)
}

fn pg(e: tokio_postgres::Error) -> Error {
    Error::RustError(format!("postgres: {e}"))
}

fn pg_at(stage: &str, e: tokio_postgres::Error) -> Error {
    Error::RustError(format!("postgres at {stage}: {e}"))
}

async fn db(env: &Env) -> Result<Response> {
    let t0 = Date::now().as_millis();
    let client = connect(env).await?;
    let t1 = Date::now().as_millis();
    let row = client
        .query_typed_one("select version()", &[])
        .await
        .map_err(pg)?;
    let t2 = Date::now().as_millis();
    let version: String = row.get(0);
    Response::ok(format!(
        "connect {} ms, query {} ms\n{version}\n",
        t1 - t0,
        t2 - t1
    ))
}

fn master_key(env: &Env) -> Result<Aes256Gcm> {
    let hex = env.secret("MASTER_KEY")?.to_string();
    let bytes = decode_hex(hex.trim())
        .ok_or_else(|| Error::RustError("MASTER_KEY must be 64 hex chars".into()))?;
    Aes256Gcm::new_from_slice(&bytes)
        .map_err(|_| Error::RustError("MASTER_KEY must be 32 bytes".into()))
}

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() != 64 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Ciphertext layout: 12-byte nonce || AES-256-GCM output. AAD binds it to user and column (spec §8.1).
fn seal(key: &Aes256Gcm, aad: &[u8], msg: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|e| Error::RustError(e.to_string()))?;
    let ct = key
        .encrypt(Nonce::from_slice(&nonce), Payload { msg, aad })
        .map_err(|_| Error::RustError("encrypt failed".into()))?;
    Ok([nonce.as_slice(), &ct].concat())
}

fn open(key: &Aes256Gcm, aad: &[u8], blob: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < 12 {
        return Err(Error::RustError("ciphertext too short".into()));
    }
    let (nonce, ct) = blob.split_at(12);
    key.decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad })
        .map_err(|_| Error::RustError("decrypt failed".into()))
}

/// `open` for a batch through WebCrypto: native AES-GCM, one import and one `Promise.all`.
async fn web_open_all(dek: &[u8], aad: &[u8], blobs: &[&[u8]]) -> Result<Vec<Vec<u8>>> {
    let subtle = Reflect::get(&js_sys::global(), &"crypto".into())?
        .unchecked_into::<web_sys::Crypto>()
        .subtle();
    let alg = Object::new();
    Reflect::set(&alg, &"name".into(), &"AES-GCM".into())?;
    let usages = Array::of1(&"decrypt".into());
    let key = JsFuture::from(subtle.import_key_with_object(
        "raw",
        &Uint8Array::from(dek),
        &alg,
        false,
        &usages,
    )?)
    .await?
    .unchecked_into::<web_sys::CryptoKey>();
    let aad = Uint8Array::from(aad);
    let pending = Array::new();
    for blob in blobs {
        if blob.len() < 12 {
            return Err(Error::RustError("ciphertext too short".into()));
        }
        let (nonce, ct) = blob.split_at(12);
        let params = web_sys::AesGcmParams::new("AES-GCM", &Uint8Array::from(nonce));
        params.set_additional_data(&aad);
        pending.push(
            &subtle
                .decrypt_with_object_and_u8_array(&params, &key, ct)?
                .into(),
        );
    }
    let out = JsFuture::from(Promise::all(&pending)).await?;
    Ok(Array::from(&out)
        .iter()
        .map(|b| Uint8Array::new(&b).to_vec())
        .collect())
}

fn today() -> NaiveDate {
    DateTime::from_timestamp_millis(Date::now().as_millis() as i64)
        .expect("clock in range")
        .date_naive()
}

async fn seed(env: &Env, chunk: usize) -> Result<Response> {
    let master = master_key(env)?;
    let mut dek = [0u8; 32];
    getrandom::fill(&mut dek).map_err(|e| Error::RustError(e.to_string()))?;
    let dek_wrapped = seal(&master, format!("{USER_ID}:dek").as_bytes(), &dek)?;
    let dek = Aes256Gcm::new_from_slice(&dek).expect("32-byte key");

    let start = today() - Days::new(365);
    let aad = format!("{USER_ID}:data_enc");
    // ~400 bytes, the size of a busy day log (symptoms, mood, note).
    let payload = format!(
        r#"{{"symptoms":["cramps","bloating","headache"],"mood":["calm"],"note":"{}"}}"#,
        "x".repeat(320)
    );
    let mut days = Vec::with_capacity(365);
    let mut blobs = Vec::with_capacity(365);
    for d in 0..365 {
        days.push(start + Days::new(d));
        blobs.push(seal(&dek, aad.as_bytes(), payload.as_bytes())?);
    }

    let client = connect(env).await?;
    client
        .execute_typed(
            "insert into spike_users (id, dek_wrapped) values ($1, $2)
             on conflict (id) do update set dek_wrapped = excluded.dek_wrapped",
            &[(&USER_ID, Type::INT8), (&dek_wrapped, Type::BYTEA)],
        )
        .await
        .map_err(|e| pg_at("upsert user", e))?;
    client
        .execute_typed(
            "delete from spike_day_logs where user_id = $1",
            &[(&USER_ID, Type::INT8)],
        )
        .await
        .map_err(|e| pg_at("delete logs", e))?;
    let mut n = 0;
    for (d, b) in days.chunks(chunk.max(1)).zip(blobs.chunks(chunk.max(1))) {
        n += client
            .execute_typed(
                "insert into spike_day_logs (user_id, day, data_enc)
                 select $1, * from unnest($2::date[], $3::bytea[])",
                &[
                    (&USER_ID, Type::INT8),
                    (&d, Type::DATE_ARRAY),
                    (&b, Type::BYTEA_ARRAY),
                ],
            )
            .await
            .map_err(|e| pg_at("insert logs", e))?;
    }
    Response::ok(format!("seeded {n} rows\n"))
}

#[derive(Serialize)]
struct BenchResult {
    rows: usize,
    decrypted_bytes: usize,
    query_ms: u64,
    prediction: cycle_engine::Prediction,
}

async fn bench(env: &Env, web: bool) -> Result<Response> {
    let master = master_key(env)?;
    let client = connect(env).await?;
    let t0 = Date::now().as_millis();
    // One round trip for the user and the year, the shape `/snapshot` needs.
    let rows = client
        .query_typed(
            "select u.dek_wrapped, l.day, l.data_enc
             from spike_users u join spike_day_logs l on l.user_id = u.id
             where u.id = $1 order by l.day",
            &[(&USER_ID, Type::INT8)],
        )
        .await
        .map_err(pg)?;
    let query_ms = Date::now().as_millis() - t0;
    let Some(first) = rows.first() else {
        return Response::error("no data, POST /seed first", 409);
    };

    let dek = open(
        &master,
        format!("{USER_ID}:dek").as_bytes(),
        first.get::<_, &[u8]>(0),
    )?;
    let aad = format!("{USER_ID}:data_enc");
    let blobs: Vec<&[u8]> = rows.iter().map(|r| r.get(2)).collect();
    let plain = if web {
        web_open_all(&dek, aad.as_bytes(), &blobs).await?
    } else {
        let dek =
            Aes256Gcm::new_from_slice(&dek).map_err(|_| Error::RustError("bad DEK".into()))?;
        blobs
            .iter()
            .map(|b| open(&dek, aad.as_bytes(), b))
            .collect::<Result<_>>()?
    };
    let decrypted_bytes = plain.iter().map(Vec::len).sum();
    let mut periods = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        // shortcut: synthetic 28-day cycles from row index; real cycles come from the `cycles` table in Phase 3.
        if i % 28 == 0 {
            let start: NaiveDate = row.get(1);
            periods.push(Period {
                start,
                end: Some(start + Days::new(4)),
                excluded: false,
                keep_outlier: false,
            });
        }
    }
    let input = Input {
        periods,
        bbt: vec![],
        lh_positive: vec![],
        stages: vec![],
        luteal_override: None,
        typical_length: None,
    };
    let prediction = predict(&input, today());
    Response::from_json(&BenchResult {
        rows: rows.len(),
        decrypted_bytes,
        query_ms,
        prediction,
    })
}
