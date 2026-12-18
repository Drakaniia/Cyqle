//! Database tests (roadmap Epics 2.2 and 2.3). They need a migrated Postgres at `DATABASE_URL`,
//! so they are `#[ignore]`d locally and CI runs them with `--include-ignored`.

use api::crypto::ServerKeys;
use api::db::{as_user, create_user};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

async fn connect() -> Client {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let (client, conn) = tokio_postgres::connect(&url, NoTls).await.expect("connect");
    tokio::spawn(conn);
    client
}

/// `email_hash` is unique, so each test user needs its own address.
fn unique_email() -> String {
    format!("user-{}@example.com", api::crypto::random_uuid().unwrap())
}

fn keys() -> ServerKeys {
    ServerKeys::new(&[1; 32], 1, &[7; 32]).unwrap()
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn stored_user_has_no_plaintext_email_and_round_trips() {
    let client = connect().await;
    let keys = keys();
    let email = unique_email();
    let id = create_user(&client, &keys, &email).await.unwrap();

    // The whole row as Postgres would dump it (bytea as hex).
    let row = client
        .query_typed(
            "select row_to_json(u)::text from users u where id = $1",
            &[(&id, Type::UUID)],
        )
        .await
        .unwrap()
        .remove(0);
    let dump: String = row.get(0);
    let email_hex: String = email.bytes().map(|b| format!("{b:02x}")).collect();
    assert!(!dump.contains(&email), "plaintext email in {dump}");
    assert!(!dump.contains(&email_hex), "hex email in {dump}");

    let row = client
        .query_typed(
            "select email_enc, dek_wrapped, key_version from users where email_hash = $1",
            &[(&keys.email_hash(&email.to_uppercase()), Type::BYTEA)],
        )
        .await
        .unwrap()
        .remove(0);
    let dek = keys.unwrap_dek(id, row.get(1), row.get(2)).unwrap();
    assert_eq!(
        dek.decrypt(id, "email_enc", row.get(0)).unwrap(),
        email.as_bytes()
    );
}

#[tokio::test]
#[ignore = "needs Postgres"]
async fn row_level_security_scopes_to_the_user() {
    let mut client = connect().await;
    let keys = keys();
    let a = create_user(&client, &keys, &unique_email()).await.unwrap();
    let b = create_user(&client, &keys, &unique_email()).await.unwrap();

    let tx = as_user(&mut client, a).await.unwrap();
    let rows = tx.query_typed("select id from users", &[]).await.unwrap();
    let ids: Vec<Uuid> = rows.iter().map(|r| r.get(0)).collect();
    assert_eq!(ids, [a]);

    // Writes for another user are refused.
    let err = tx
        .execute_typed(
            "insert into devices (user_id, platform) values ($1, 'android')",
            &[(&b, Type::UUID)],
        )
        .await;
    assert!(err.is_err());
    tx.rollback().await.unwrap();

    // Own writes work, including the audit log.
    let tx = as_user(&mut client, a).await.unwrap();
    tx.execute_typed(
        "insert into audit_log (user_id, event) values ($1, 'test')",
        &[(&a, Type::UUID)],
    )
    .await
    .unwrap();
    tx.rollback().await.unwrap();

    // The app role with no user set sees nothing.
    let tx = client.transaction().await.unwrap();
    tx.batch_execute("set local role cyqle_app").await.unwrap();
    let rows = tx.query_typed("select id from users", &[]).await.unwrap();
    assert!(rows.is_empty());
}
