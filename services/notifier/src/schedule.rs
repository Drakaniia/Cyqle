//! Pure reminder due-time calculation and privacy-safe notification copy (spec §3.8, Epic 5.4).
//!
//! Notification payloads never carry health data, cycle dates, symptoms, notes, or custom labels.

use api_types::{Reminder, ReminderType, notification_id, parse_hhmm};
use chrono::{Days, NaiveDate};
use cycle_engine::Prediction;
use serde::{Deserialize, Serialize};

/// One reminder event ready to enqueue for delivery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueEvent {
    pub reminder_id: String,
    pub kind: ReminderType,
    pub event_date: NaiveDate,
    pub notification_id: i32,
    pub discreet: bool,
}

/// Computes which enabled reminders are due inside the `[now - window_minutes, now]` window
/// on the user's `local_date` at `(local_hour, local_minute)`.
pub fn due_events(
    reminders: &[Reminder],
    prediction: &Prediction,
    local_date: NaiveDate,
    local_hour: u32,
    local_minute: u32,
    window_minutes: u32,
) -> Vec<DueEvent> {
    let now_min = local_hour * 60 + local_minute;
    let mut out = Vec::new();
    for rem in reminders {
        if !rem.enabled {
            continue;
        }
        let Some((h, m)) = parse_hhmm(&rem.schedule.time) else {
            continue;
        };
        let target_min = h * 60 + m;
        if now_min < target_min || now_min - target_min >= window_minutes {
            continue;
        }
        let Some(event_date) = target_date(rem, prediction, local_date) else {
            continue;
        };
        if event_date != local_date {
            continue;
        }
        out.push(DueEvent {
            reminder_id: rem.id.clone(),
            kind: rem.kind,
            event_date,
            notification_id: notification_id(rem.kind, event_date),
            discreet: rem.discreet_text,
        });
    }
    out
}

/// Returns the calendar date on which `rem` should fire, if any.
pub fn target_date(
    rem: &Reminder,
    prediction: &Prediction,
    local_date: NaiveDate,
) -> Option<NaiveDate> {
    let lead = u64::try_from(rem.schedule.days_before.unwrap_or(0).max(0)).ok()?;
    match rem.kind {
        ReminderType::PeriodApproaching => {
            let lead = u64::try_from(rem.schedule.days_before.unwrap_or(2).max(0)).ok()?;
            let Prediction::Cycle(f) = prediction else {
                return None;
            };
            f.next.first()?.start.checked_sub_days(Days::new(lead))
        }
        ReminderType::FertileWindow => {
            let Prediction::Cycle(f) = prediction else {
                return None;
            };
            f.next.first()?.fertile.0.checked_sub_days(Days::new(lead))
        }
        ReminderType::Ovulation => {
            let Prediction::Cycle(f) = prediction else {
                return None;
            };
            let proj = f.next.first()?;
            if !proj.precise {
                return None;
            }
            proj.ovulation.checked_sub_days(Days::new(lead))
        }
        ReminderType::LogBbt
        | ReminderType::LogSymptoms
        | ReminderType::CustomDaily
        | ReminderType::BirthControl => Some(local_date),
        ReminderType::Appointment => rem.schedule.date,
    }
}

/// Privacy-safe notification title and body. Never embeds health data or custom labels.
pub fn render_copy(kind: ReminderType, discreet: bool) -> (&'static str, &'static str) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use api_types::ReminderSchedule;
    use cycle_engine::{Confidence, Forecast, OvulationSource, Projection};

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn sample_prediction() -> Prediction {
        Prediction::Cycle(Forecast {
            cycle_day: 10,
            mean_length: 28.0,
            sigma: 1.0,
            confidence: Confidence::High,
            irregular: false,
            late_by: None,
            period_length: 5,
            luteal_length: 14,
            next: vec![Projection {
                start: d("2026-06-12"),
                range: (d("2026-06-11"), d("2026-06-13")),
                wide: (d("2026-06-10"), d("2026-06-14")),
                ovulation: d("2026-05-29"),
                ovulation_source: OvulationSource::Calendar,
                fertile: (d("2026-05-24"), d("2026-05-30")),
                precise: true,
            }],
            outliers: vec![],
            see_clinician: false,
        })
    }

    #[test]
    fn fires_period_approaching_with_lead_days_and_time_window() {
        let reminders = vec![Reminder {
            id: "r1".into(),
            kind: ReminderType::PeriodApproaching,
            schedule: ReminderSchedule {
                time: "09:00".into(),
                days_before: Some(2),
                date: None,
            },
            enabled: true,
            discreet_text: true,
            label: Some("private note".into()),
            version: 1,
        }];
        let pred = sample_prediction();
        // 2 days before 2026-06-12 is 2026-06-10; 09:05 is inside the 15-min window.
        let due = due_events(&reminders, &pred, d("2026-06-10"), 9, 5, 15);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].event_date, d("2026-06-10"));
        assert!(due[0].discreet);

        // Outside the 15-min window: does not fire.
        assert!(due_events(&reminders, &pred, d("2026-06-10"), 9, 15, 15).is_empty());
        // Wrong day: does not fire.
        assert!(due_events(&reminders, &pred, d("2026-06-09"), 9, 5, 15).is_empty());
    }

    #[test]
    fn discreet_copy_contains_no_health_terms() {
        let (title, body) = render_copy(ReminderType::Ovulation, true);
        assert_eq!(title, "Reminder");
        assert!(!body.to_lowercase().contains("ovul"));
        assert!(!body.to_lowercase().contains("period"));
    }

    #[test]
    fn pregnancy_mode_skips_cycle_reminders_but_keeps_appointments() {
        let pred = Prediction::Pregnant {
            due_date: d("2026-10-08"),
            gestational_age_days: 120,
        };
        let reminders = vec![
            Reminder {
                id: "r1".into(),
                kind: ReminderType::PeriodApproaching,
                schedule: ReminderSchedule {
                    time: "09:00".into(),
                    days_before: Some(2),
                    date: None,
                },
                enabled: true,
                discreet_text: false,
                label: None,
                version: 1,
            },
            Reminder {
                id: "r2".into(),
                kind: ReminderType::Appointment,
                schedule: ReminderSchedule {
                    time: "09:00".into(),
                    days_before: None,
                    date: Some(d("2026-06-10")),
                },
                enabled: true,
                discreet_text: false,
                label: None,
                version: 1,
            },
        ];
        let due = due_events(&reminders, &pred, d("2026-06-10"), 9, 0, 15);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].kind, ReminderType::Appointment);
    }
}
