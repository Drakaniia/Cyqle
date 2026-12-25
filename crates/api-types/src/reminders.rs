//! Reminders and push device registration types (roadmap Epics 5.3–5.5, spec §3.8, §5, §7).

use crate::Platform;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// Reminder categories (spec §3.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ReminderType {
    PeriodApproaching,
    FertileWindow,
    Ovulation,
    LogBbt,
    LogSymptoms,
    CustomDaily,
    BirthControl,
    Appointment,
}

impl ReminderType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PeriodApproaching => "period_approaching",
            Self::FertileWindow => "fertile_window",
            Self::Ovulation => "ovulation",
            Self::LogBbt => "log_bbt",
            Self::LogSymptoms => "log_symptoms",
            Self::CustomDaily => "custom_daily",
            Self::BirthControl => "birth_control",
            Self::Appointment => "appointment",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "period_approaching" => Self::PeriodApproaching,
            "fertile_window" => Self::FertileWindow,
            "ovulation" => Self::Ovulation,
            "log_bbt" => Self::LogBbt,
            "log_symptoms" => Self::LogSymptoms,
            "custom_daily" => Self::CustomDaily,
            "birth_control" => Self::BirthControl,
            "appointment" => Self::Appointment,
            _ => return None,
        })
    }
}

/// Schedule parameters for a reminder, in the user's local timezone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReminderSchedule {
    /// Local wall-clock time in 24-hour `HH:MM` format (e.g. `"08:30"`).
    pub time: String,
    /// Lead time in days for predicted cycle events (0 to 7, e.g. 2 days before period).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days_before: Option<i32>,
    /// Target calendar date for one-off `appointment` reminders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>, format = Date))]
    pub date: Option<Date>,
}

/// One reminder rule (`GET /v1/reminders`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Reminder {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: ReminderType,
    pub schedule: ReminderSchedule,
    pub enabled: bool,
    pub discreet_text: bool,
    /// Optional user-defined label (encrypted at rest; never sent in push payloads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub version: i32,
}

/// One entry in `PUT /v1/reminders`. Omit `id` to create a new reminder; omit an existing `id`
/// from the list to delete it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReminderPutItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub kind: ReminderType,
    pub schedule: ReminderSchedule,
    pub enabled: bool,
    pub discreet_text: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// `PUT /v1/reminders`: replaces the user's active reminder set atomically.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RemindersPut {
    pub items: Vec<ReminderPutItem>,
}

/// `POST /v1/devices`: registers or updates the device's push token and discreet flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DeviceRegister {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    pub platform: Platform,
    /// FCM (Android) or APNs (iOS) push token. Stored encrypted with the user's DEK.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push_token: Option<String>,
    pub discreet_notifications: bool,
}

/// Response of `POST /v1/devices`. Never echoes the raw push token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DeviceInfo {
    pub id: String,
    pub platform: Platform,
    pub discreet_notifications: bool,
    pub has_push_token: bool,
}

/// Deterministic positive 32-bit notification ID for `(kind, date)`.
/// Shared by `services/notifier` (FCM payload) and `apps/mobile` (local alarm) so Android
/// cancels any matching local alarm and posts under the same ID with zero duplicates (Epic 5.5).
pub fn notification_id(kind: ReminderType, date: Date) -> i32 {
    let mut hash: u32 = 2_166_136_261;
    for byte in kind
        .as_str()
        .bytes()
        .chain(std::iter::once(b':'))
        .chain(date.to_string().bytes())
    {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    let positive = (hash & 0x7fff_ffff) as i32;
    if positive == 0 { 1 } else { positive }
}

/// Validates a 24-hour `HH:MM` wall-clock string.
pub fn parse_hhmm(time: &str) -> Option<(u32, u32)> {
    let (h, m) = time.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let hour: u32 = h.parse().ok()?;
    let minute: u32 = m.parse().ok()?;
    (hour < 24 && minute < 60).then_some((hour, minute))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_id_is_deterministic_positive_and_distinct() {
        let d1 = Date::new(2026, 5, 10).unwrap();
        let d2 = Date::new(2026, 5, 11).unwrap();
        let a = notification_id(ReminderType::PeriodApproaching, d1);
        let b = notification_id(ReminderType::PeriodApproaching, d1);
        let c = notification_id(ReminderType::PeriodApproaching, d2);
        let d = notification_id(ReminderType::Ovulation, d1);
        assert!(a > 0);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }

    #[test]
    fn parse_hhmm_validates_bounds() {
        assert_eq!(parse_hhmm("08:30"), Some((8, 30)));
        assert_eq!(parse_hhmm("23:59"), Some((23, 59)));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("8:30"), None);
        assert_eq!(parse_hhmm("12:60"), None);
    }
}
