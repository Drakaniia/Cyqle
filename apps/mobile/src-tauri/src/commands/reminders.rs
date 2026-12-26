//! Reminder commands, 7-day offline local fallback scheduling, and Android 13+ notification
//! permission (Epics 5.3, 5.5, 5.6, spec §3.8, §9).

use crate::cache::{self, DISCREET_NOTIF_KEY};
use crate::error::Result;
use crate::native::{self, LocalNotificationEvent};
use crate::session::Core;
use crate::sync;
use api_types::{
    DeviceRegister, Platform, Reminder, ReminderPutItem, ReminderType, RemindersPut,
    notification_id, parse_hhmm,
};
use cycle_engine::{BbtReading, Input, Mode, Period, Prediction, Stage};
use jiff::{
    ToSpan,
    civil::{Date, Time},
    tz::TimeZone,
};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, State};

const DEVICE_ID_KEY: &str = "device_id";
const FALLBACK_DAYS: u64 = 7;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderSettings {
    pub reminders: Vec<Reminder>,
    pub discreet_notifications: bool,
    pub permission_granted: bool,
}

#[tauri::command]
pub async fn get_reminders(app: AppHandle, core: State<'_, Core>) -> Result<ReminderSettings> {
    let mut state = core.lock().await;
    if let Some(partner) = &state.partner {
        return Ok(ReminderSettings {
            reminders: partner.cache.reminders()?,
            discreet_notifications: false,
            permission_granted: true,
        });
    }
    let cache = state.cache(&app)?;
    let reminders = cache.reminders()?;
    let discreet_notifications = cache
        .get(DISCREET_NOTIF_KEY)?
        .and_then(|v| v.parse().ok())
        .unwrap_or(false);
    let permission_granted = native::notification_permission_granted(&app)?;
    Ok(ReminderSettings {
        reminders,
        discreet_notifications,
        permission_granted,
    })
}

/// Saves reminder rules to `PUT /v1/reminders`, registers/updates device discreet setting and
/// FCM token via `POST /v1/devices`, pulls snapshot, and reschedules the 7-day local fallback.
#[tauri::command]
pub async fn save_reminders(
    app: AppHandle,
    core: State<'_, Core>,
    items: Vec<ReminderPutItem>,
    discreet_notifications: bool,
) -> Result<()> {
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        let cache = state.cache(&app)?;
        if cache.get(cache::GUEST_MODE)?.is_none() {
            return Err(crate::error::Error::SignedOut);
        }
        cache.save_guest_reminders(items, discreet_notifications)?;
        return reschedule_from_cache(&app, cache, discreet_notifications);
    }
    let push_token = native::fcm_token(&app).await;
    let body = RemindersPut { items };
    if state.partner.is_some() {
        let scoped = state.partner_api(api);
        state
            .authed(&app, &scoped, |t| {
                let body = &body;
                let scoped = &scoped;
                async move { scoped.put_reminders(&t, body).await }
            })
            .await?;
        return sync::pull(&mut state, &app, api).await;
    }
    state
        .authed(&app, api, |t| {
            let body = &body;
            async move { api.put_reminders(&t, body).await }
        })
        .await?;

    let existing_device_id = state.cache(&app)?.get(DEVICE_ID_KEY)?;
    let dev_body = DeviceRegister {
        device_id: existing_device_id,
        platform: Platform::Android,
        push_token,
        discreet_notifications,
    };
    let dev_info = state
        .authed(&app, api, |t| {
            let dev_body = &dev_body;
            async move { api.register_device(&t, dev_body).await }
        })
        .await?;

    {
        let cache = state.cache(&app)?;
        cache.set(DEVICE_ID_KEY, &dev_info.id)?;
        cache.set(DISCREET_NOTIF_KEY, &discreet_notifications.to_string())?;
    }

    sync::pull(&mut state, &app, api).await?;
    reschedule_from_cache(&app, state.cache(&app)?, discreet_notifications)
}

/// Requests Android 13+ `POST_NOTIFICATIONS` after in-app consent (Epic 5.6), registers the FCM
/// token if available, and schedules 7-day local fallback alarms.
#[tauri::command]
pub async fn request_notification_permission(
    app: AppHandle,
    core: State<'_, Core>,
) -> Result<bool> {
    let granted = native::request_notification_permission(&app).await?;
    if !granted {
        return Ok(false);
    }
    let api = &core.api;
    let mut state = core.lock().await;
    if !state.signed_in(&app)? {
        return Ok(true);
    }
    let push_token = native::fcm_token(&app).await;
    let (existing_device_id, discreet) = {
        let cache = state.cache(&app)?;
        (
            cache.get(DEVICE_ID_KEY)?,
            cache
                .get(DISCREET_NOTIF_KEY)?
                .and_then(|v| v.parse().ok())
                .unwrap_or(false),
        )
    };
    if let Ok(dev_info) = state
        .authed(&app, api, |t| {
            let dev_body = DeviceRegister {
                device_id: existing_device_id.clone(),
                platform: Platform::Android,
                push_token: push_token.clone(),
                discreet_notifications: discreet,
            };
            async move { api.register_device(&t, &dev_body).await }
        })
        .await
    {
        let _ = state
            .cache(&app)
            .and_then(|c| c.set(DEVICE_ID_KEY, &dev_info.id));
    }
    let _ = reschedule_from_cache(&app, state.cache(&app)?, discreet);
    Ok(true)
}

/// Recomputes and syncs the next 7 days of local fallback notifications from cached data.
#[tauri::command]
pub async fn reschedule_local_notifications(app: AppHandle, core: State<'_, Core>) -> Result<()> {
    let mut state = core.lock().await;
    let cache = state.cache(&app)?;
    let discreet = cache
        .get(DISCREET_NOTIF_KEY)?
        .and_then(|v| v.parse().ok())
        .unwrap_or(false);
    reschedule_from_cache(&app, cache, discreet)
}

fn reschedule_from_cache(
    app: &AppHandle,
    cache: &cache::Cache,
    device_discreet: bool,
) -> Result<()> {
    let reminders = cache.reminders()?;
    let cycles = cache.cycles()?;
    let logs = cache.day_logs()?;
    let bbt = cache.bbt_logs()?;
    let tests = cache.test_logs()?;
    let life_stages = cache.life_stages()?;
    let pregnancies = cache.pregnancies()?;
    let me: Option<api_types::Me> = cache
        .get(cache::ME)?
        .and_then(|json| serde_json::from_str(&json).ok());
    let today = super::settings::today(me.as_ref());

    let preg_by_stage: HashMap<&str, &api_types::Pregnancy> = pregnancies
        .iter()
        .filter_map(|p| p.life_stage_id.as_deref().map(|sid| (sid, p)))
        .collect();
    let stages = life_stages
        .iter()
        .map(|s| {
            let mode = match s.mode {
                api_types::LifeStage::Period => Mode::Period,
                api_types::LifeStage::Ttc => Mode::TryingToConceive,
                api_types::LifeStage::Perimenopause => Mode::Perimenopause,
                api_types::LifeStage::Pregnancy => match preg_by_stage.get(s.id.as_str()) {
                    Some(p) => Mode::Pregnancy {
                        lmp: p.lmp_date,
                        due_override: p.due_override,
                    },
                    None => Mode::Period,
                },
            };
            Stage {
                since: s.started_on,
                mode,
            }
        })
        .collect();

    let input = Input {
        periods: cycles
            .iter()
            .map(|c| Period {
                start: c.start,
                end: c.end,
                excluded: c.excluded,
                keep_outlier: c.keep_outlier,
            })
            .collect(),
        bbt: bbt
            .iter()
            .map(|b| BbtReading {
                date: b.date,
                celsius: b.celsius,
                disturbed: b.disturbed,
            })
            .collect(),
        lh_positive: tests
            .iter()
            .filter(|t| {
                t.kind == api_types::TestType::Lh
                    && matches!(
                        t.result,
                        api_types::TestResult::Positive | api_types::TestResult::Peak
                    )
            })
            .map(|t| t.date)
            .collect(),
        fertile_mucus: logs
            .iter()
            .filter(|l| l.data.mucus.is_some_and(api_types::Mucus::is_fertile))
            .map(|l| l.date)
            .collect(),
        stages,
        luteal_override: me.as_ref().and_then(|m| m.luteal_length).map(i64::from),
        typical_length: me
            .as_ref()
            .and_then(|m| m.typical_cycle_length)
            .map(i64::from),
    };
    let prediction = cycle_engine::predict(&input, today);
    let tz = super::settings::zone(me.as_ref()).unwrap_or_else(TimeZone::system);
    let events = compute_7_day_schedule(&reminders, &prediction, today, device_discreet, &tz);
    native::sync_local_notifications(app, &events)
}

/// Computes local alarms for `[today, today + 7 days)` using the shared deterministic
/// `notification_id(kind, date)` so FCM pushes cancel matching local alarms without duplicates.
pub fn compute_7_day_schedule(
    reminders: &[Reminder],
    prediction: &Prediction,
    today: Date,
    device_discreet: bool,
    zone: &TimeZone,
) -> Vec<LocalNotificationEvent> {
    let mut out = Vec::new();
    let Ok(horizon) = today.checked_add((FALLBACK_DAYS as i64).days()) else {
        return out;
    };
    for rem in reminders {
        if !rem.enabled {
            continue;
        }
        let Some((h, m)) = parse_hhmm(&rem.schedule.time) else {
            continue;
        };
        let (Ok(h), Ok(m)) = (i8::try_from(h), i8::try_from(m)) else {
            continue;
        };
        let Ok(time) = Time::new(h, m, 0, 0) else {
            continue;
        };
        let (title, body) = render_copy(rem.kind, rem.discreet_text || device_discreet);
        for offset in 0..FALLBACK_DAYS {
            let Ok(day) = today.checked_add((offset as i64).days()) else {
                continue;
            };
            if day >= horizon {
                break;
            }
            if !fires_on(rem, prediction, day) {
                continue;
            }
            let Ok(zdt) = zone.to_zoned(day.to_datetime(time)) else {
                continue;
            };
            let trigger_at_ms = zdt.timestamp().as_millisecond();
            out.push(LocalNotificationEvent {
                id: notification_id(rem.kind, day),
                trigger_at_ms,
                title: title.into(),
                body: body.into(),
            });
        }
    }
    out
}

fn fires_on(rem: &Reminder, prediction: &Prediction, day: Date) -> bool {
    let lead = i64::from(rem.schedule.days_before.unwrap_or(0).max(0));
    match rem.kind {
        ReminderType::PeriodApproaching => {
            let lead = i64::from(rem.schedule.days_before.unwrap_or(2).max(0));
            let Prediction::Cycle(f) = prediction else {
                return false;
            };
            f.next
                .first()
                .and_then(|p| p.start.checked_sub(lead.days()).ok())
                == Some(day)
        }
        ReminderType::FertileWindow => {
            let Prediction::Cycle(f) = prediction else {
                return false;
            };
            f.next
                .first()
                .and_then(|p| p.fertile.0.checked_sub(lead.days()).ok())
                == Some(day)
        }
        ReminderType::Ovulation => {
            let Prediction::Cycle(f) = prediction else {
                return false;
            };
            f.next
                .first()
                .filter(|p| p.precise)
                .and_then(|p| p.ovulation.checked_sub(lead.days()).ok())
                == Some(day)
        }
        ReminderType::LogBbt
        | ReminderType::LogSymptoms
        | ReminderType::CustomDaily
        | ReminderType::BirthControl => true,
        ReminderType::Appointment => rem.schedule.date == Some(day),
    }
}

fn render_copy(kind: ReminderType, discreet: bool) -> (&'static str, &'static str) {
    if discreet {
        return ("Reminder", "You have a scheduled check-in.");
    }
    match kind {
        ReminderType::PeriodApproaching => ("Cyqle", "Your next cycle may start soon."),
        ReminderType::FertileWindow => ("Cyqle", "Your estimated fertile window is starting."),
        ReminderType::Ovulation => ("Cyqle", "Estimated ovulation day."),
        ReminderType::LogBbt => ("Cyqle", "Time to log your morning temperature."),
        ReminderType::LogSymptoms => ("Cyqle", "Take a moment to log today."),
        ReminderType::CustomDaily => ("Cyqle", "Daily reminder."),
        ReminderType::BirthControl => ("Cyqle", "Time for your daily routine."),
        ReminderType::Appointment => ("Cyqle", "You have an upcoming appointment today."),
    }
}
