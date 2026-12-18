//! Pulls the server's changes into the cache (Epic 3.5, spec §9): snapshot pages, then the
//! account settings and the symptom catalog. Runs on launch, on foreground and after each write.

use crate::api::Api;
use crate::cache;
use crate::error::{Error, Result};
use crate::session::State;
use api_types::SymptomCatalog;
use tauri::{AppHandle, Runtime};

pub async fn pull<R: Runtime>(state: &mut State, app: &AppHandle<R>, api: &Api) -> Result<()> {
    let mut since = state.cache(app)?.sync_rev()?;
    loop {
        let snap = state
            .authed(app, api, |t| async move { api.snapshot(&t, since).await })
            .await?;
        state.cache(app)?.apply(since, &snap)?;
        since = snap.rev;
        if !snap.more {
            break;
        }
    }

    let (me, _) = state
        .authed(app, api, |t| async move { api.me(&t).await })
        .await?;
    let me = serde_json::to_string(&me).map_err(Error::internal)?;
    state.cache(app)?.set(cache::ME, &me)?;

    let known = catalog(state, app)?.map(|c| c.version);
    if let Some(fresh) = api.catalog(known).await? {
        let json = serde_json::to_string(&fresh).map_err(Error::internal)?;
        state.cache(app)?.set(cache::CATALOG, &json)?;
    }
    let now = chrono::Utc::now().timestamp().to_string();
    state.cache(app)?.set(cache::LAST_SYNCED_AT, &now)?;
    Ok(())
}

/// The cached catalog, if a sync has fetched one.
pub fn catalog<R: Runtime>(
    state: &mut State,
    app: &AppHandle<R>,
) -> Result<Option<SymptomCatalog>> {
    state
        .cache(app)?
        .get(cache::CATALOG)?
        .map(|json| serde_json::from_str(&json).map_err(Error::internal))
        .transpose()
}
