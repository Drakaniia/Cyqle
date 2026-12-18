//! Field encryption (spec §8.1, roadmap Epic 2.3).
//!
//! Each user has a random data-encryption key (DEK), stored wrapped by the master key. Sensitive
//! fields are AES-256-GCM with a random nonce and `user_id || column` as AAD, so a ciphertext
//! cannot be moved to another user or column. Emails are found through a keyed hash.
//!
//! Byte layout of wrapped DEKs and fields: 12-byte nonce, then the AES-GCM output (ciphertext and
//! 16-byte tag).
//!
//! Rotation (implemented in Phase 7): each master key has a `key_version`. A new master key gets
//! the next version and becomes current; the previous one stays loaded until a background job
//! re-wraps every `users.dek_wrapped` with the current key and bumps `users.key_version`. Field
//! ciphertexts do not change, because the DEKs do not. The email HMAC key is separate and does
//! not rotate with the master key: rotating it would mean rehashing every email.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::fmt;
use uuid::Uuid;

const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
/// AAD column for the wrapped DEK, so a wrapped DEK cannot be copied to another user.
const DEK_COLUMN: &str = "dek_wrapped";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoError {
    /// A key is not 32 bytes.
    BadKey,
    /// The OS random source failed.
    Random,
    Encrypt,
    /// Wrong key, wrong AAD, or tampered or truncated ciphertext.
    Decrypt,
    /// The DEK was wrapped by a master key that is not loaded.
    UnknownKeyVersion(i32),
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadKey => f.write_str("key must be 32 bytes"),
            Self::Random => f.write_str("random source failed"),
            Self::Encrypt => f.write_str("encryption failed"),
            Self::Decrypt => f.write_str("decryption failed"),
            Self::UnknownKeyVersion(v) => write!(f, "master key version {v} is not loaded"),
        }
    }
}

impl std::error::Error for CryptoError {}

/// Server-held keys: the master key that wraps DEKs, and the email lookup HMAC key.
pub struct ServerKeys {
    master: Aes256Gcm,
    version: i32,
    email_mac: Hmac<Sha256>,
}

impl ServerKeys {
    pub fn new(master: &[u8], version: i32, email_key: &[u8]) -> Result<Self, CryptoError> {
        if email_key.len() != KEY_LEN {
            return Err(CryptoError::BadKey);
        }
        Ok(Self {
            master: Aes256Gcm::new_from_slice(master).map_err(|_| CryptoError::BadKey)?,
            version,
            email_mac: <Hmac<Sha256> as Mac>::new_from_slice(email_key)
                .map_err(|_| CryptoError::BadKey)?,
        })
    }

    /// Version to store in `users.key_version` next to a DEK wrapped now.
    pub fn version(&self) -> i32 {
        self.version
    }

    /// A fresh DEK for `user_id`, and its wrapped form for `users.dek_wrapped`.
    pub fn new_dek(&self, user_id: Uuid) -> Result<(Dek, Vec<u8>), CryptoError> {
        let mut raw = [0u8; KEY_LEN];
        getrandom::fill(&mut raw).map_err(|_| CryptoError::Random)?;
        let wrapped = seal(&self.master, &raw, &aad(user_id, DEK_COLUMN))?;
        Ok((Dek::from_raw(&raw)?, wrapped))
    }

    pub fn unwrap_dek(
        &self,
        user_id: Uuid,
        wrapped: &[u8],
        key_version: i32,
    ) -> Result<Dek, CryptoError> {
        if key_version != self.version {
            return Err(CryptoError::UnknownKeyVersion(key_version));
        }
        Dek::from_raw(&open(&self.master, wrapped, &aad(user_id, DEK_COLUMN))?)
    }

    /// Keyed hash for `users.email_hash`. Case and surrounding spaces do not matter.
    pub fn email_hash(&self, email: &str) -> Vec<u8> {
        let mut mac = self.email_mac.clone();
        mac.update(normalize_email(email).as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    /// Keyed hash of a secret stored for lookup or comparison (OTP codes, refresh tokens).
    /// `purpose` separates the domains; it never contains a NUL, and emails are not hashed here.
    pub fn secret_hash(&self, purpose: &str, secret: &[u8]) -> Vec<u8> {
        let mut mac = self.email_mac.clone();
        mac.update(purpose.as_bytes());
        mac.update(&[0]);
        mac.update(secret);
        mac.finalize().into_bytes().to_vec()
    }
}

/// One user's data-encryption key.
pub struct Dek(Aes256Gcm);

impl Dek {
    fn from_raw(raw: &[u8]) -> Result<Self, CryptoError> {
        Aes256Gcm::new_from_slice(raw)
            .map(Self)
            .map_err(|_| CryptoError::BadKey)
    }

    /// Encrypts a value of `column` (e.g. `"email_enc"`) that belongs to `user_id`.
    pub fn encrypt(
        &self,
        user_id: Uuid,
        column: &str,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        seal(&self.0, plaintext, &aad(user_id, column))
    }

    pub fn decrypt(
        &self,
        user_id: Uuid,
        column: &str,
        sealed: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        open(&self.0, sealed, &aad(user_id, column))
    }
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// A random (version 4) UUID. Users get their id before insert, because it is part of the AAD.
pub fn random_uuid() -> Result<Uuid, CryptoError> {
    Ok(uuid::Builder::from_random_bytes(random_bytes()?).into_uuid())
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| CryptoError::Random)?;
    Ok(bytes)
}

/// The user id has a fixed 16 bytes, so `id || column` cannot collide across columns.
fn aad(user_id: Uuid, column: &str) -> Vec<u8> {
    [user_id.as_bytes().as_slice(), column.as_bytes()].concat()
}

fn seal(cipher: &Aes256Gcm, msg: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).map_err(|_| CryptoError::Random)?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg, aad })
        .map_err(|_| CryptoError::Encrypt)?;
    Ok([nonce.as_slice(), &ciphertext].concat())
}

fn open(cipher: &Aes256Gcm, sealed: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let (nonce, msg) = sealed
        .split_at_checked(NONCE_LEN)
        .ok_or(CryptoError::Decrypt)?;
    cipher
        .decrypt(Nonce::from_slice(nonce), Payload { msg, aad })
        .map_err(|_| CryptoError::Decrypt)
}
