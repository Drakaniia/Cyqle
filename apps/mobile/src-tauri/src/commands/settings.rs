use crate::cache;
use crate::error::{Error, Result};
use crate::session::Core;
use api_types::{Me, MePatch};
use jiff::{Zoned, civil::Date, tz::TimeZone};
use tauri::{AppHandle, State};

pub fn zone(me: Option<&Me>) -> Option<TimeZone> {
    TimeZone::get(&me?.timezone).ok()
}

pub fn today(me: Option<&Me>) -> Date {
    zone(me).map_or_else(
        || Zoned::now().date(),
        |tz| Zoned::now().with_time_zone(tz).date(),
    )
}

// Compare with the values the user saw when opening the sheet. A foreground sync can
// replace the cache while the user is editing, before we obtain the server's current ETag.
fn changed(original: &Me, remote: &Me, patch: &MePatch) -> bool {
    original.id != remote.id
        || (patch.profile.is_some() && original.profile != remote.profile)
        || (patch.locale.is_some() && original.locale != remote.locale)
        || (patch.timezone.is_some() && original.timezone != remote.timezone)
        || (patch.units.is_some() && original.units != remote.units)
        || (patch.typical_cycle_length.is_some()
            && original.typical_cycle_length != remote.typical_cycle_length)
        || (patch.luteal_length.is_some() && original.luteal_length != remote.luteal_length)
}

/// Updates temperature unit (°C/°F) and/or manual luteal-length override (10 to 16, or null).
/// Also accepts independent profile and regional preference patches.
#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    core: State<'_, Core>,
    patch: MePatch,
    original: Option<Me>,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if original.is_some() || cache.get(cache::GUEST_MODE)?.is_none() {
            return Err(Error::SignedOut);
        }
        return cache.patch_guest_me(&patch);
    }
    let original = original.ok_or_else(|| Error::Api("Precondition Failed".into()))?;
    let scoped = state.partner_api(api);
    let me = state
        .authed(&app, &scoped, |t| {
            let patch = &patch;
            let original = &original;
            let scoped = &scoped;
            async move {
                let Some((remote, version)) = scoped.me(&t).await? else {
                    return Ok(None);
                };
                if changed(original, &remote, patch) {
                    return Err(Error::Api("Precondition Failed".into()));
                }
                scoped.patch_me(&t, version, patch).await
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
    if let Some(partner) = &mut state.partner {
        partner.me = Some(me);
        return Ok(());
    }
    let json = serde_json::to_string(&me).map_err(Error::internal)?;
    state.cache(&app)?.set(cache::ME, &json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_edited_fields_and_account_even_after_a_background_sync() {
        let initial: Me = serde_json::from_value(serde_json::json!({
            "id":"account", "locale":"en", "timezone":"UTC", "units":{"temperature":"c"}
        }))
        .unwrap();
        let mut current = initial.clone();
        current.profile.display_name = Some("Changed elsewhere".into());
        let profile = MePatch {
            profile: Some(Default::default()),
            ..Default::default()
        };
        let region = MePatch {
            timezone: Some("Asia/Manila".into()),
            ..Default::default()
        };
        assert!(changed(&initial, &current, &profile));
        assert!(!changed(&initial, &current, &region));
        current.timezone = "Europe/London".into();
        assert!(changed(&initial, &current, &region));
        current.id = "other".into();
        assert!(changed(&initial, &current, &MePatch::default()));
    }
}
