use crate::MePatch;
use base64::{Engine, engine::general_purpose::STANDARD};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Avatar {
    #[default]
    Lavender,
    Rose,
    Mint,
    Sky,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default)]
pub struct Profile {
    pub display_name: Option<String>,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub birth_date: Option<Date>,
    pub avatar: Avatar,
    /// Square JPEG thumbnail, base64 without a data URL prefix. At most 64 KiB encoded.
    pub photo: Option<String>,
}

impl MePatch {
    /// Shared by the API and local-only guest writes. Each checks its own time zone database.
    pub fn validate(&self, today: Date) -> Result<(), &'static str> {
        if let Some(locale) = &self.locale
            && (!(2..=35).contains(&locale.len())
                || !locale
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-'))
        {
            return Err("Invalid Locale");
        }
        if self
            .typical_cycle_length
            .flatten()
            .is_some_and(|n| !(18..=60).contains(&n))
        {
            return Err("Invalid Cycle Length");
        }
        if self
            .luteal_length
            .flatten()
            .is_some_and(|n| !(10..=16).contains(&n))
        {
            return Err("Invalid Luteal Length");
        }
        let Some(profile) = &self.profile else {
            return Ok(());
        };
        if let Some(name) = &profile.display_name
            && (name.trim().is_empty()
                || name.chars().count() > 60
                || name.chars().any(char::is_control))
        {
            return Err("Invalid Display Name");
        }
        if profile
            .birth_date
            .is_some_and(|date| date > today || date.year() < 1900)
        {
            return Err("Invalid Birth Date");
        }
        if let Some(photo) = &profile.photo {
            if photo.len() > 65536 {
                return Err("Invalid Profile Photo");
            }
            let bytes = STANDARD
                .decode(photo)
                .map_err(|_| "Invalid Profile Photo")?;
            if !bytes.starts_with(&[255, 216, 255]) || !bytes.ends_with(&[255, 217]) {
                return Err("Invalid Profile Photo");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_old_settings_and_round_trips_explicit_resets() {
        let old: crate::Me = serde_json::from_value(json!({
            "id":"guest", "locale":"en", "timezone":"UTC", "units":{"temperature":"c"}
        }))
        .unwrap();
        assert_eq!(old.profile, Profile::default());
        let body = json!({"typical_cycle_length":null,"luteal_length":null});
        let patch: MePatch = serde_json::from_value(body.clone()).unwrap();
        assert_eq!(patch.typical_cycle_length, Some(None));
        assert_eq!(patch.luteal_length, Some(None));
        assert!(patch.profile.is_none());
        assert_eq!(serde_json::to_value(patch).unwrap(), body);
    }

    #[test]
    fn rejects_bad_personal_details_and_out_of_range_defaults() {
        let today = Date::new(2026, 12, 25).unwrap();
        for value in [
            json!({"profile":{"birth_date":"2026-12-26"}}),
            json!({"profile":{"birth_date":"1899-12-31"}}),
            json!({"profile":{"display_name":"a\nb"}}),
            json!({"profile":{"display_name":" ".repeat(3)}}),
            json!({"profile":{"display_name":"x".repeat(61)}}),
            json!({"profile":{"photo":"a".repeat(65537)}}),
            json!({"profile":{"photo":"PHN2Zz4="}}),
            json!({"typical_cycle_length":17}),
            json!({"luteal_length":17}),
        ] {
            let patch: MePatch = serde_json::from_value(value).unwrap();
            assert!(patch.validate(today).is_err());
        }
        assert!(
            serde_json::from_value::<MePatch>(json!({"profile":{"avatar":"invalid"}})).is_err()
        );
    }
}
