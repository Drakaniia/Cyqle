use super::{Cache, GUEST_MODE, ME, REFRESH_TOKEN};
use crate::error::{Error, Result};
use api_types::{Me, MePatch, Temperature, Units};

impl Cache {
    /// A revoked account can leave a cache behind. Never open it as a guest or a new account.
    pub fn has_expired_account(&self) -> Result<bool> {
        Ok(self.get(REFRESH_TOKEN)?.is_none()
            && self.get(GUEST_MODE)?.is_none()
            && (self.get(ME)?.is_some() || self.sync_rev()? > 0))
    }

    pub fn guest_me(&self) -> Result<Me> {
        match self.get(ME)? {
            Some(json) => {
                let me: Me = serde_json::from_str(&json).map_err(Error::internal)?;
                if me.id != "guest" {
                    return Err(Error::SignedOut);
                }
                Ok(me)
            }
            None => Ok(Me {
                id: "guest".into(),
                profile: Default::default(),
                locale: "en".into(),
                timezone: "UTC".into(),
                units: Units {
                    temperature: Temperature::C,
                },
                typical_cycle_length: None,
                luteal_length: None,
            }),
        }
    }

    pub fn patch_guest_me(&self, patch: &MePatch) -> Result<()> {
        let mut me = self.guest_me()?;
        patch
            .validate(crate::commands::settings::today(Some(&me)))
            .map_err(|title| Error::Api(title.into()))?;
        if let Some(profile) = &patch.profile {
            me.profile = profile.clone();
        }
        if let Some(locale) = &patch.locale {
            me.locale = locale.clone();
        }
        if let Some(timezone) = &patch.timezone {
            if jiff::tz::TimeZone::get(timezone).is_err() {
                return Err(Error::Api("Invalid Timezone".into()));
            }
            me.timezone = timezone.clone();
        }
        if let Some(units) = patch.units {
            me.units = units;
        }
        if let Some(len) = patch.typical_cycle_length {
            me.typical_cycle_length = len;
        }
        if let Some(luteal) = patch.luteal_length {
            me.luteal_length = luteal;
        }
        self.set(ME, &serde_json::to_string(&me).map_err(Error::internal)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn guest_profile_and_defaults_survive_reload_and_clear_independently() {
        let cache = Cache::open(Path::new(":memory:"), &[7; 32]).unwrap();
        cache.set(GUEST_MODE, "1").unwrap();
        let patch = |value| cache.patch_guest_me(&serde_json::from_value(value).unwrap());
        patch(json!({"profile": {"display_name":"Guest", "birth_date":"2000-02-29", "avatar":"rose"}})).unwrap();
        patch(
            json!({"locale":"en-PH", "timezone":"Asia/Manila", "units":{"temperature":"f"},
            "typical_cycle_length":30, "luteal_length":12}),
        )
        .unwrap();
        let saved = cache.guest_me().unwrap();
        assert_eq!(saved.profile.display_name.as_deref(), Some("Guest"));
        assert_eq!(saved.timezone, "Asia/Manila");
        assert_eq!(saved.typical_cycle_length, Some(30));
        assert!(!cache.has_expired_account().unwrap());
        assert!(patch(json!({"timezone":"Mars/Olympus","profile":{}})).is_err());
        assert_eq!(cache.guest_me().unwrap(), saved);
        patch(json!({"typical_cycle_length":null,"luteal_length":null})).unwrap();
        let automatic = cache.guest_me().unwrap();
        assert_eq!(automatic.typical_cycle_length, None);
        assert_eq!(automatic.luteal_length, None);
        assert_eq!(automatic.profile, saved.profile);
        patch(json!({"profile":{}})).unwrap();
        let cleared = cache.guest_me().unwrap();
        assert_eq!(cleared.profile, api_types::Profile::default());
        assert_eq!(cleared.units.temperature, Temperature::F);
    }

    #[test]
    fn expired_account_is_never_read_as_a_guest() {
        let cache = Cache::open(Path::new(":memory:"), &[7; 32]).unwrap();
        let mut me = cache.guest_me().unwrap();
        me.id = "previous-account".into();
        cache.set(ME, &serde_json::to_string(&me).unwrap()).unwrap();
        cache.set(REFRESH_TOKEN, "active").unwrap();
        assert!(!cache.has_expired_account().unwrap());
        cache.remove(REFRESH_TOKEN).unwrap();
        assert!(cache.has_expired_account().unwrap());
        assert!(matches!(cache.guest_me(), Err(Error::SignedOut)));
    }
}
