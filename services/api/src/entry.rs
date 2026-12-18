//! Worker entry point: routing and the Hyperdrive connection.

use api_types::Problem;
use tokio_postgres::Client;
use worker::postgres_tls::PassthroughTls;
use worker::{Context, Env, Method, Request, Response, Result, console_error, event};

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    match (req.method(), req.path().as_str()) {
        (Method::Get, "/v1/health") => health(&env).await,
        _ => problem(Problem::new(404, "Not Found")),
    }
}

/// Liveness plus one round trip to Postgres.
async fn health(env: &Env) -> Result<Response> {
    let ok = match connect(env).await {
        Ok(client) => client.query_typed("select 1", &[]).await.is_ok(),
        Err(_) => false,
    };
    if ok {
        Response::ok("ok")
    } else {
        problem(Problem::new(503, "Database Unavailable"))
    }
}

fn problem(p: Problem) -> Result<Response> {
    let status = p.status;
    let mut resp = Response::from_json(&p)?.with_status(status);
    resp.headers_mut()
        .set("content-type", "application/problem+json")?;
    Ok(resp)
}

async fn connect(env: &Env) -> Result<Client> {
    let hd = env.hyperdrive("HYPERDRIVE")?;
    let config: tokio_postgres::Config = hd
        .connection_string()
        .parse()
        .map_err(|e| worker::Error::RustError(format!("bad connection string: {e}")))?;
    let (client, conn) = config
        .connect_raw(hd.connect()?, PassthroughTls)
        .await
        .map_err(|e| worker::Error::RustError(format!("postgres: {e}")))?;
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = conn.await {
            console_error!("postgres connection: {e}");
        }
    });
    Ok(client)
}
