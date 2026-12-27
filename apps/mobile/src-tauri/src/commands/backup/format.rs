//! CYQLE/1 plaintext is checksum || JSON. Protected files are salt || nonce || AES-GCM ciphertext and tag.
//! Both bodies are standard Base64 after the ASCII header and newline.
use crate::error::{Error, Result};
use api_types::{MAX_BACKUP_BYTES, TrackingBackup};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    aead, digest, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use std::num::NonZeroU32;

const PLAIN: &str = "CYQLE/1/plain\n";
const PROTECTED: &str = "CYQLE/1/protected\n";

fn invalid() -> Error {
    Error::Api("Invalid, damaged or unsupported Cyqle backup.".into())
}

fn key(password: &str, salt: &[u8]) -> Result<aead::LessSafeKey> {
    let mut bytes = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(600_000).ok_or_else(invalid)?,
        salt,
        password.as_bytes(),
        &mut bytes,
    );
    aead::UnboundKey::new(&aead::AES_256_GCM, &bytes)
        .map(aead::LessSafeKey::new)
        .map_err(|_| invalid())
}

pub fn encode(data: &TrackingBackup, password: Option<&str>) -> Result<String> {
    let mut bytes = serde_json::to_vec(data).map_err(Error::internal)?;
    if bytes.len() > MAX_BACKUP_BYTES {
        return Err(Error::Api(
            "Backup exceeds the 8 MB tracking data limit.".into(),
        ));
    }
    if let Some(password) = password {
        if password.chars().count() < 8 {
            return Err(Error::Api("Use at least 8 characters.".into()));
        }
        let mut prefix = [0; 28];
        SystemRandom::new()
            .fill(&mut prefix)
            .map_err(|_| Error::internal("random source unavailable"))?;
        let nonce = aead::Nonce::try_assume_unique_for_key(&prefix[16..]).map_err(|_| invalid())?;
        key(password, &prefix[..16])?
            .seal_in_place_append_tag(nonce, aead::Aad::from(PROTECTED), &mut bytes)
            .map_err(|_| invalid())?;
        Ok(format!(
            "{PROTECTED}{}",
            STANDARD.encode([&prefix[..], &bytes].concat())
        ))
    } else {
        let checksum = digest::digest(&digest::SHA256, &bytes);
        Ok(format!(
            "{PLAIN}{}",
            STANDARD.encode([checksum.as_ref(), &bytes].concat())
        ))
    }
}

pub fn decode(file: &str, password: Option<&str>) -> Result<TrackingBackup> {
    if file.len() > 12 * 1024 * 1024 {
        return Err(invalid());
    }
    let mut bytes;
    let json = if let Some(body) = file.strip_prefix(PLAIN) {
        bytes = STANDARD.decode(body).map_err(|_| invalid())?;
        let (checksum, json) = bytes.split_at_checked(32).ok_or_else(invalid)?;
        if checksum != digest::digest(&digest::SHA256, json).as_ref() {
            return Err(invalid());
        }
        json
    } else if let Some(body) = file.strip_prefix(PROTECTED) {
        let password = password.ok_or_else(invalid)?;
        bytes = STANDARD.decode(body).map_err(|_| invalid())?;
        let (prefix, ciphertext) = bytes.split_at_mut_checked(28).ok_or_else(invalid)?;
        let nonce = aead::Nonce::try_assume_unique_for_key(&prefix[16..]).map_err(|_| invalid())?;
        key(password, &prefix[..16])?
            .open_in_place(nonce, aead::Aad::from(PROTECTED), ciphertext)
            .map_err(|_| Error::Api("Incorrect password or damaged backup.".into()))?
    } else {
        return Err(invalid());
    };
    if json.len() > MAX_BACKUP_BYTES {
        return Err(invalid());
    }
    serde_json::from_slice(json).map_err(|_| invalid())
}
