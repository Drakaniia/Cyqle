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

/// Server-held keys: the master key that wraps DEKs, an optional previous master key during
/// rotation, and the email lookup HMAC key.
pub struct ServerKeys {
    master: Aes256Gcm,
    version: i32,
    previous: Option<(i32, Aes256Gcm)>,
    email_mac: Hmac<Sha256>,
}

impl ServerKeys {
    pub fn new(master: &[u8], version: i32, email_key: &[u8]) -> Result<Self, CryptoError> {
        Self::with_previous(master, version, None, email_key)
    }

    /// Builds keys with an optional previous master key loaded for zero-downtime rotation.
    pub fn with_previous(
        master: &[u8],
        version: i32,
        previous: Option<(&[u8], i32)>,
        email_key: &[u8],
    ) -> Result<Self, CryptoError> {
        if email_key.len() != KEY_LEN {
            return Err(CryptoError::BadKey);
        }
        let prev = match previous {
            Some((key, prev_ver)) => {
                if prev_ver == version {
                    return Err(CryptoError::BadKey);
                }
                let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::BadKey)?;
                Some((prev_ver, cipher))
            }
            None => None,
        };
        Ok(Self {
            master: Aes256Gcm::new_from_slice(master).map_err(|_| CryptoError::BadKey)?,
            version,
            previous: prev,
            email_mac: <Hmac<Sha256> as Mac>::new_from_slice(email_key)
                .map_err(|_| CryptoError::BadKey)?,
        })
    }

    /// Version to store in `users.key_version` next to a DEK wrapped now.
    pub fn version(&self) -> i32 {
        self.version
    }

    /// True while a previous master key is loaded for background DEK re-wrapping.
    pub fn has_previous(&self) -> bool {
        self.previous.is_some()
    }

    /// A fresh DEK for `user_id`, and its wrapped form for `users.dek_wrapped`.
    pub fn new_dek(&self, user_id: Uuid) -> Result<(Dek, Vec<u8>), CryptoError> {
        let mut raw = [0u8; KEY_LEN];
        getrandom::fill(&mut raw).map_err(|_| CryptoError::Random)?;
        let wrapped = seal(&self.master, &raw, &aad(user_id, DEK_COLUMN))?;
        Ok((Dek::from_raw(&raw)?, wrapped))
    }

    fn master_for(&self, key_version: i32) -> Result<&Aes256Gcm, CryptoError> {
        if key_version == self.version {
            return Ok(&self.master);
        }
        if let Some((prev_ver, ref cipher)) = self.previous
            && prev_ver == key_version
        {
            return Ok(cipher);
        }
        Err(CryptoError::UnknownKeyVersion(key_version))
    }

    pub fn unwrap_dek(
        &self,
        user_id: Uuid,
        wrapped: &[u8],
        key_version: i32,
    ) -> Result<Dek, CryptoError> {
        let master = self.master_for(key_version)?;
        Dek::from_raw(&open(master, wrapped, &aad(user_id, DEK_COLUMN))?)
    }

    /// Re-wraps a user's DEK from a previous master key to the current master key without changing
    /// the DEK itself (so field ciphertexts stay valid). Returns `Ok(None)` if already current.
    pub fn rewrap_dek(
        &self,
        user_id: Uuid,
        wrapped: &[u8],
        key_version: i32,
    ) -> Result<Option<Vec<u8>>, CryptoError> {
        if key_version == self.version {
            return Ok(None);
        }
        let old_master = self.master_for(key_version)?;
        let aad_bytes = aad(user_id, DEK_COLUMN);
        let raw_dek = open(old_master, wrapped, &aad_bytes)?;
        let rewrapped = seal(&self.master, &raw_dek, &aad_bytes)?;
        Ok(Some(rewrapped))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_key_rotation_rewraps_dek_without_touching_fields() {
        let hmac = [3u8; 32];
        let v1_key = [1u8; 32];
        let v2_key = [2u8; 32];
        let user_id = random_uuid().unwrap();

        let keys_v1 = ServerKeys::new(&v1_key, 1, &hmac).unwrap();
        let (dek_v1, wrapped_v1) = keys_v1.new_dek(user_id).unwrap();
        let sealed_field = dek_v1
            .encrypt(user_id, "email_enc", b"a@example.com")
            .unwrap();

        // Transition: v2 current, v1 previous.
        let keys_rot = ServerKeys::with_previous(&v2_key, 2, Some((&v1_key, 1)), &hmac).unwrap();
        assert!(keys_rot.has_previous());
        let dek_during = keys_rot.unwrap_dek(user_id, &wrapped_v1, 1).unwrap();
        assert_eq!(
            dek_during
                .decrypt(user_id, "email_enc", &sealed_field)
                .unwrap(),
            b"a@example.com"
        );

        let wrapped_v2 = keys_rot
            .rewrap_dek(user_id, &wrapped_v1, 1)
            .unwrap()
            .expect("should rewrap v1 -> v2");
        assert!(
            keys_rot
                .rewrap_dek(user_id, &wrapped_v2, 2)
                .unwrap()
                .is_none()
        );

        // Wrong user_id fails AAD check on rewrap.
        let other = random_uuid().unwrap();
        assert_eq!(
            keys_rot.rewrap_dek(other, &wrapped_v1, 1),
            Err(CryptoError::Decrypt)
        );

        // Retire v1: only v2 remains loaded, original field ciphertext still decrypts.
        let keys_v2_only = ServerKeys::new(&v2_key, 2, &hmac).unwrap();
        assert_eq!(
            keys_v2_only.unwrap_dek(user_id, &wrapped_v1, 1).err(),
            Some(CryptoError::UnknownKeyVersion(1))
        );
        let dek_after = keys_v2_only.unwrap_dek(user_id, &wrapped_v2, 2).unwrap();
        assert_eq!(
            dek_after
                .decrypt(user_id, "email_enc", &sealed_field)
                .unwrap(),
            b"a@example.com"
        );
    }
}
