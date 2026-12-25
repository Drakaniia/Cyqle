//! Signed-in state: the refresh token in the encrypted cache, the access token in memory only.

use crate::api::Api;
use crate::cache::{self, Cache};
use crate::error::{Error, Result};
use crate::native;
use api_types::TokenPair;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::{Mutex, MutexGuard};

/// Refresh this long before the access token expires, to allow for clock skew and latency.
const EXPIRY_MARGIN_SECS: i64 = 60;

pub struct Core {
    pub api: Api,
    // shortcut: one lock serializes every API call, so a refresh never races another (a raced
    // refresh replays the old token and the server revokes the session). Fine for one user's taps;
    // split read and write paths if screens start loading in parallel.
    state: Mutex<State>,
}

#[derive(Default)]
pub struct State {
    cache: Option<Cache>,
    access: Option<Access>,
    /// Active partner full-control session backed by its own encrypted SQLite cache.
    pub partner: Option<PartnerSession>,
}

/// Persistent encrypted mirror of a partner's tracking data while full-control mode is active.
pub struct PartnerSession {
    pub owner_id: String,
    pub cache: Cache,
}

struct Access {
    token: String,
    expires_at: i64,
}

impl Core {
    pub fn new() -> Result<Self> {
        Ok(Self {
            api: Api::new()?,
            state: Mutex::default(),
        })
    }

    pub async fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().await
    }
}

impl State {
    /// The cache, opened on first use with the Keystore key.
    pub fn cache<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<&Cache> {
        if self.cache.is_none() {
            let path = cache_path(app)?;
            let key = native::cache_key(app)?;
            if key.fresh {
                remove_file(&path)?;
                remove_partner_caches(app)?;
            }
            let raw = decode_key(&key.key)?;
            self.cache = Some(Cache::open(&path, &raw)?);
        }
        self.cache
            .as_ref()
            .ok_or_else(|| Error::internal("cache not open"))
    }

    /// Opens (and remembers) the separate encrypted SQLite cache for `owner_id`.
    pub fn open_partner<R: Runtime>(&mut self, app: &AppHandle<R>, owner_id: &str) -> Result<()> {
        if !valid_owner_id(owner_id) {
            return Err(Error::Api("Share Not Found".into()));
        }
        let path = partner_cache_path(app, owner_id)?;
        let key = native::cache_key(app)?;
        if key.fresh {
            remove_file(&path)?;
        }
        let raw = decode_key(&key.key)?;
        let cache = Cache::open(&path, &raw)?;
        self.partner = Some(PartnerSession {
            owner_id: owner_id.to_owned(),
            cache,
        });
        Ok(())
    }

    pub fn signed_in<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<bool> {
        Ok(self.cache(app)?.get(cache::REFRESH_TOKEN)?.is_some())
    }

    pub fn prepare_session<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<()> {
        if self.cache(app)?.has_expired_account()? {
            self.wipe(app)?;
        }
        Ok(())
    }

    /// Stores a new token pair. The refresh token is written before it is ever used.
    pub fn store<R: Runtime>(&mut self, app: &AppHandle<R>, pair: TokenPair) -> Result<()> {
        self.prepare_session(app)?;
        self.cache(app)?
            .set(cache::REFRESH_TOKEN, &pair.refresh_token)?;
        self.access = Some(Access {
            token: pair.access_token,
            expires_at: now() + pair.expires_in,
        });
        Ok(())
    }

    /// A live access token, refreshing first if needed. `SignedOut` clears the stored session.
    pub async fn access_token<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        api: &Api,
    ) -> Result<String> {
        if let Some(a) = &self.access
            && a.expires_at - EXPIRY_MARGIN_SECS > now()
        {
            return Ok(a.token.clone());
        }
        let refresh = self
            .cache(app)?
            .get(cache::REFRESH_TOKEN)?
            .ok_or(Error::SignedOut)?;
        match api.refresh(&refresh).await {
            Ok(pair) => {
                let token = pair.access_token.clone();
                self.store(app, pair)?;
                Ok(token)
            }
            Err(Error::SignedOut) => {
                self.forget(app)?;
                Err(Error::SignedOut)
            }
            Err(e) => Err(e),
        }
    }

    /// Runs `call` with a live token. When the server refuses it (`None`: maybe revoked, maybe
    /// the signing key rotated), refreshes once and retries to find out.
    pub async fn authed<R: Runtime, T, F, Fut>(
        &mut self,
        app: &AppHandle<R>,
        api: &Api,
        mut call: F,
    ) -> Result<T>
    where
        F: FnMut(String) -> Fut,
        Fut: std::future::Future<Output = Result<Option<T>>> + Send,
    {
        let token = self.access_token(app, api).await?;
        if let Some(value) = call(token).await? {
            return Ok(value);
        }
        self.expire_access();
        let token = self.access_token(app, api).await?;
        call(token).await?.ok_or(Error::SignedOut)
    }

    /// Drops the access token so the next call refreshes (after the server refused it).
    pub fn expire_access(&mut self) {
        self.access = None;
    }

    pub fn partner_api(&self, api: &Api) -> Api {
        api.for_partner(self.partner.as_ref().map(|p| p.owner_id.as_str()))
    }

    /// Clears the session but keeps the cache (the refresh token died server-side).
    fn forget<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<()> {
        self.access = None;
        self.partner = None;
        self.cache(app)?.remove(cache::REFRESH_TOKEN)
    }

    /// Drops the open cache handle and access token when the app locks (Epic 6.3, spec §8.3).
    pub fn lock_cache(&mut self) {
        self.access = None;
        self.partner = None;
        self.cache = None;
    }

    /// Sign-out: closes and deletes the whole cache file and any partner caches (spec §8.3).
    pub fn wipe<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<()> {
        self.access = None;
        self.partner = None;
        self.cache = None;
        if let Err(error) = native::partner_reminder(app, Some(false)) {
            log::warn!("Could not cancel check-in reminder: {error:?}");
        }
        remove_partner_caches(app)?;
        remove_file(&cache_path(app)?)
    }
}

fn decode_key(key: &str) -> Result<[u8; 32]> {
    STANDARD
        .decode(key)
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or_else(|| Error::internal("bad cache key from Keystore"))
}

fn valid_owner_id(owner_id: &str) -> bool {
    !owner_id.is_empty()
        && owner_id.len() <= 64
        && owner_id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn app_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf> {
    let dir = app.path().app_data_dir().map_err(Error::internal)?;
    std::fs::create_dir_all(&dir).map_err(Error::internal)?;
    Ok(dir)
}

fn cache_path<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf> {
    Ok(app_dir(app)?.join("cache.db"))
}

fn partner_cache_path<R: Runtime>(app: &AppHandle<R>, owner_id: &str) -> Result<PathBuf> {
    Ok(app_dir(app)?.join(format!("partner_{owner_id}.db")))
}

fn remove_partner_caches<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    let dir = app_dir(app)?;
    for entry in std::fs::read_dir(&dir).map_err(Error::internal)? {
        let entry = entry.map_err(Error::internal)?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with("partner_") && name.ends_with(".db") {
            remove_file(&entry.path())?;
        }
    }
    Ok(())
}

fn remove_file(path: &PathBuf) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::internal(e)),
        _ => Ok(()),
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs().cast_signed())
}

#[cfg(test)]
mod tests {
    use super::valid_owner_id;

    #[test]
    fn validates_partner_owner_id_for_cache_filename() {
        assert!(valid_owner_id("550e8400-e29b-41d4-a716-446655440000"));
        assert!(!valid_owner_id(""));
        assert!(!valid_owner_id("../cache"));
        assert!(!valid_owner_id("a/b"));
        assert!(!valid_owner_id("owner_1"));
    }
}
