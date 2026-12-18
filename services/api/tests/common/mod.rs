//! Shared helpers for the Postgres integration tests.

#![allow(dead_code, reason = "each test binary uses a different subset")]

use api::auth::jwt::Jwt;
use api::crypto::{ServerKeys, random_uuid};
use tokio_postgres::{Client, NoTls};

/// Connects to `DATABASE_URL`. TLS when the URL asks for it (a Neon dev branch), plain TCP
/// otherwise (the CI service container serves no TLS).
pub async fn connect() -> Client {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    if url.contains("sslmode=require") {
        let tls = native_tls::TlsConnector::new().expect("tls");
        let (client, conn) =
            tokio_postgres::connect(&url, postgres_native_tls::MakeTlsConnector::new(tls))
                .await
                .expect("connect");
        tokio::spawn(conn);
        client
    } else {
        let (client, conn) = tokio_postgres::connect(&url, NoTls).await.expect("connect");
        tokio::spawn(conn);
        client
    }
}

pub fn keys() -> ServerKeys {
    ServerKeys::new(&[1; 32], 1, &[7; 32]).unwrap()
}

pub fn jwt() -> Jwt {
    Jwt::new(&[3; 32]).unwrap()
}

/// `email_hash` is unique, so each test user needs its own address.
pub fn unique_email() -> String {
    format!("user-{}@example.com", random_uuid().unwrap())
}
