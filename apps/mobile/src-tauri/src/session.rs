//! Signed-in state: the refresh token in the encrypted cache, the access token in memory only.

use crate::api::Api;
use crate::cache::{self, Cache};
use crate::error::{Error, Result};
use crate::native;
use api_types::{
    BbtLog, Cycle, DayLog, LifeStageEntry, Me, Pregnancy, Reminder, Snapshot, TokenPair,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::collections::BTreeMap;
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
    /// Active partner full-control session. Strictly in-memory; never written to SQLite.
    pub partner: Option<PartnerCache>,
}

/// Online-only mirror of a partner's tracking data while full-control mode is active.
pub struct PartnerCache {
    pub owner_id: String,
    pub rev: i64,
    pub me: Option<Me>,
    pub cycles: BTreeMap<String, Cycle>,
    pub logs: BTreeMap<jiff::civil::Date, DayLog>,
    pub bbt: BTreeMap<jiff::civil::Date, BbtLog>,
    pub tests: BTreeMap<(jiff::civil::Date, String), api_types::TestLog>,
    pub life_stages: BTreeMap<String, LifeStageEntry>,
    pub pregnancies: BTreeMap<String, Pregnancy>,
    pub reminders: BTreeMap<String, Reminder>,
    pub last_synced_at: Option<i64>,
}

impl PartnerCache {
    pub fn new(owner_id: String) -> Self {
        Self {
            owner_id,
            rev: 0,
            me: None,
            cycles: BTreeMap::new(),
            logs: BTreeMap::new(),
            bbt: BTreeMap::new(),
            tests: BTreeMap::new(),
            life_stages: BTreeMap::new(),
            pregnancies: BTreeMap::new(),
            reminders: BTreeMap::new(),
            last_synced_at: None,
        }
    }

    pub fn apply(&mut self, snap: &Snapshot) {
        for c in &snap.cycles {
            self.cycles.insert(c.id.clone(), c.clone());
        }
        for id in &snap.deleted_cycles {
            self.cycles.remove(id);
        }
        for l in &snap.logs {
            self.logs.insert(l.date, l.clone());
        }
        for d in &snap.deleted_logs {
            self.logs.remove(d);
        }
        for b in &snap.bbt {
            self.bbt.insert(b.date, b.clone());
        }
        for d in &snap.deleted_bbt {
            self.bbt.remove(d);
        }
        for t in &snap.tests {
            self.tests
                .insert((t.date, t.kind.as_str().to_owned()), t.clone());
        }
        for dt in &snap.deleted_tests {
            self.tests.remove(&(dt.date, dt.kind.as_str().to_owned()));
        }
        for s in &snap.life_stages {
            self.life_stages.insert(s.id.clone(), s.clone());
        }
        for id in &snap.deleted_life_stages {
            self.life_stages.remove(id);
        }
        for p in &snap.pregnancies {
            self.pregnancies.insert(p.id.clone(), p.clone());
        }
        for id in &snap.deleted_pregnancies {
            self.pregnancies.remove(id);
        }
        for r in &snap.reminders {
            self.reminders.insert(r.id.clone(), r.clone());
        }
        for id in &snap.deleted_reminders {
            self.reminders.remove(id);
        }
        self.rev = snap.rev;
    }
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
            }
            let raw: [u8; 32] = STANDARD
                .decode(&key.key)
                .ok()
                .and_then(|k| k.try_into().ok())
                .ok_or_else(|| Error::internal("bad cache key from Keystore"))?;
            self.cache = Some(Cache::open(&path, &raw)?);
        }
        self.cache
            .as_ref()
            .ok_or_else(|| Error::internal("cache not open"))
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

    /// Sign-out: closes and deletes the whole cache file (spec §8.3).
    pub fn wipe<R: Runtime>(&mut self, app: &AppHandle<R>) -> Result<()> {
        self.access = None;
        self.partner = None;
        self.cache = None;
        if let Err(error) = native::partner_reminder(app, Some(false)) {
            log::warn!("Could not cancel check-in reminder: {error:?}");
        }
        remove_file(&cache_path(app)?)
    }
}

fn cache_path<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf> {
    let dir = app.path().app_data_dir().map_err(Error::internal)?;
    std::fs::create_dir_all(&dir).map_err(Error::internal)?;
    Ok(dir.join("cache.db"))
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
