use crate::cache;
use crate::error::{Error, Result};
use crate::session::Core;
use api_types::{Me, MePatch};
use chrono::{Local, NaiveDate, Utc};
use chrono_tz::Tz;
use tauri::{AppHandle, State};

pub fn zone(me: Option<&Me>) -> Option<Tz> {
    me?.timezone.parse().ok()
}

pub fn today(me: Option<&Me>) -> NaiveDate {
    zone(me).map_or_else(
        || Local::now().date_naive(),
        |tz| Utc::now().with_timezone(&tz).date_naive(),
    )
}

/// Updates temperature unit (°C/°F) and/or manual luteal-length override (10 to 16, or null).
/// Also accepts independent profile and regional preference patches.
#[tauri::command]
pub async fn save_settings(app: AppHandle, core: State<'_, Core>, patch: MePatch) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if cache.get(cache::GUEST_MODE)?.is_none() {
            return Err(Error::SignedOut);
        }
        return cache.patch_guest_me(&patch);
    }
    let cached: Option<Me> = state
        .cache(&app)?
        .get(cache::ME)?
        .map(|json| serde_json::from_str(&json).map_err(Error::internal))
        .transpose()?;
    let me = state
        .authed(&app, api, |t| {
            let patch = &patch;
            let cached = &cached;
            async move {
                let Some((remote, version)) = api.me(&t).await? else {
                    return Ok(None);
                };
                if patch.profile.is_some()
                    && cached.as_ref().is_some_and(|local| {
                        local.id != remote.id || local.profile != remote.profile
                    })
                {
                    return Err(Error::Api("Profile Changed".into()));
                }
                api.patch_me(&t, version, patch).await
            }
        })
        .await?;
    if patch
        .profile
        .as_ref()
        .is_some_and(|profile| *profile != me.profile)
    {
        return Err(Error::Api("Profile Not Saved".into()));
    }
    let json = serde_json::to_string(&me).map_err(Error::internal)?;
    state.cache(&app)?.set(cache::ME, &json)
}
