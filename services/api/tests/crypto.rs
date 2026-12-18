//! Field encryption (roadmap Epic 2.3).

use api::crypto::{CryptoError, ServerKeys, random_uuid};

fn keys(master: u8) -> ServerKeys {
    ServerKeys::new(&[master; 32], 1, &[7; 32]).expect("valid keys")
}

#[test]
fn field_round_trips() {
    let keys = keys(1);
    let user = random_uuid().unwrap();
    let (dek, wrapped) = keys.new_dek(user).unwrap();
    let sealed = dek.encrypt(user, "data_enc", b"cramps").unwrap();
    assert_eq!(dek.decrypt(user, "data_enc", &sealed).unwrap(), b"cramps");

    // The DEK survives wrap and unwrap.
    let dek = keys.unwrap_dek(user, &wrapped, 1).unwrap();
    assert_eq!(dek.decrypt(user, "data_enc", &sealed).unwrap(), b"cramps");
}

#[test]
fn wrong_aad_fails() {
    let keys = keys(1);
    let (user, other) = (random_uuid().unwrap(), random_uuid().unwrap());
    let (dek, wrapped) = keys.new_dek(user).unwrap();
    let sealed = dek.encrypt(user, "data_enc", b"cramps").unwrap();

    assert_eq!(
        dek.decrypt(user, "email_enc", &sealed),
        Err(CryptoError::Decrypt)
    );
    assert_eq!(
        dek.decrypt(other, "data_enc", &sealed),
        Err(CryptoError::Decrypt)
    );
    // A wrapped DEK copied onto another user does not unwrap.
    assert!(matches!(
        keys.unwrap_dek(other, &wrapped, 1),
        Err(CryptoError::Decrypt)
    ));
}

#[test]
fn tampered_or_truncated_fails() {
    let keys = keys(1);
    let user = random_uuid().unwrap();
    let (dek, _) = keys.new_dek(user).unwrap();
    let mut sealed = dek.encrypt(user, "data_enc", b"cramps").unwrap();

    assert_eq!(
        dek.decrypt(user, "data_enc", &sealed[..11]),
        Err(CryptoError::Decrypt)
    );
    *sealed.last_mut().unwrap() ^= 1;
    assert_eq!(
        dek.decrypt(user, "data_enc", &sealed),
        Err(CryptoError::Decrypt)
    );
}

#[test]
fn wrong_master_key_or_version_fails() {
    let user = random_uuid().unwrap();
    let (_, wrapped) = keys(1).new_dek(user).unwrap();
    assert!(matches!(
        keys(2).unwrap_dek(user, &wrapped, 1),
        Err(CryptoError::Decrypt)
    ));
    assert!(matches!(
        keys(1).unwrap_dek(user, &wrapped, 2),
        Err(CryptoError::UnknownKeyVersion(2))
    ));
}

#[test]
fn nonces_are_random() {
    let keys = keys(1);
    let user = random_uuid().unwrap();
    let (dek, _) = keys.new_dek(user).unwrap();
    let a = dek.encrypt(user, "data_enc", b"same").unwrap();
    let b = dek.encrypt(user, "data_enc", b"same").unwrap();
    assert_ne!(a, b);
}

#[test]
fn email_hash_is_keyed_and_normalized() {
    let a = keys(1);
    assert_eq!(
        a.email_hash(" Ana@Example.com "),
        a.email_hash("ana@example.com")
    );
    assert_ne!(
        a.email_hash("ana@example.com"),
        a.email_hash("bo@example.com")
    );
    let other = ServerKeys::new(&[1; 32], 1, &[8; 32]).unwrap();
    assert_ne!(
        a.email_hash("ana@example.com"),
        other.email_hash("ana@example.com")
    );
}

#[test]
fn short_keys_are_rejected() {
    assert!(matches!(
        ServerKeys::new(&[1; 16], 1, &[7; 32]),
        Err(CryptoError::BadKey)
    ));
    assert!(matches!(
        ServerKeys::new(&[1; 32], 1, &[7; 16]),
        Err(CryptoError::BadKey)
    ));
}
