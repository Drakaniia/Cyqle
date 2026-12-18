//! `/v1/reminders`: user reminder rules (roadmap Epic 5.3, spec §3.8, §5).
//!
//! Optional labels are sealed with AES-256-GCM (`user_id + "reminders.label"` as AAD) and never
//! included in push payloads.

use crate::crypto::{Dek, ServerKeys};
use crate::db::as_user;
use crate::error::{ApiError, ApiResult};
use crate::write::{self, Begin, Idempotency, Reply, read_context};
use api_types::{
    Reminder, ReminderPutItem, ReminderSchedule, ReminderType, RemindersPut, parse_hhmm,
};
use std::collections::HashSet;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row};
use uuid::Uuid;

pub(crate) const COLS: &str =
    "id, reminder_type, schedule::text, enabled, discreet_text, label_enc, version";
const LABEL_COLUMN: &str = "reminders.label";
const MAX_REMINDERS: usize = 32;
const MAX_LABEL_CHARS: usize = 80;

/// Active reminders for the user.
pub async fn list(client: &mut Client, keys: &ServerKeys, user: Uuid) -> ApiResult<Vec<Reminder>> {
    let tx = as_user(client, user).await?;
    let (dek, _) = read_context(&tx, keys, user).await?;
    let rows = tx
        .query_typed(
            &format!(
                "select {COLS} from reminders where user_id = $1 and deleted_at is null \
                 order by reminder_type asc, id asc"
            ),
            &[(&user, Type::UUID)],
        )
        .await?;
    tx.commit().await?;
    rows.iter().map(|r| reminder(r, &dek, user)).collect()
}

/// Atomically upserts the provided reminder list and soft-deletes omitted reminders.
pub async fn put(
    client: &mut Client,
    keys: &ServerKeys,
    user: Uuid,
    idem: Option<&Idempotency>,
    body: &RemindersPut,
) -> ApiResult<Reply> {
    validate(body)?;
    let utx = match write::begin(client, keys, user, idem).await? {
        Begin::Replay(reply) => return Ok(reply),
        Begin::Write(utx) => utx,
    };

    let mut kept_ids: HashSet<Uuid> = HashSet::with_capacity(body.items.len());
    let mut out = Vec::with_capacity(body.items.len());

    for item in &body.items {
        let schedule_json = serde_json::to_string(&item.schedule)
            .map_err(|e| ApiError::Internal(format!("reminder schedule json: {e}")))?;
        let label_enc = match item
            .label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(label) => Some(utx.dek.encrypt(user, LABEL_COLUMN, label.as_bytes())?),
            None => None,
        };
        let existing_id = item
            .id
            .as_deref()
            .map(|raw| {
                Uuid::try_parse(raw).map_err(|_| ApiError::client(422, "Invalid Reminder Id"))
            })
            .transpose()?;

        let row = if let Some(id) = existing_id {
            let rows = utx
                .tx
                .query_typed(
                    &format!(
                        "update reminders set reminder_type = $2, schedule = $3::jsonb, enabled = $4, \
                         discreet_text = $5, label_enc = $6, deleted_at = null, \
                         version = version + 1, updated_at = now() \
                         where id = $1 and user_id = $7 returning {COLS}"
                    ),
                    &[
                        (&id, Type::UUID),
                        (&item.kind.as_str(), Type::TEXT),
                        (&schedule_json, Type::TEXT),
                        (&item.enabled, Type::BOOL),
                        (&item.discreet_text, Type::BOOL),
                        (&label_enc, Type::BYTEA),
                        (&user, Type::UUID),
                    ],
                )
                .await?;
            if let Some(r) = rows.into_iter().next() {
                r
            } else {
                insert_row(&utx.tx, user, item, &schedule_json, &label_enc).await?
            }
        } else {
            insert_row(&utx.tx, user, item, &schedule_json, &label_enc).await?
        };
        let saved = reminder(&row, &utx.dek, user)?;
        if let Ok(uuid) = Uuid::parse_str(&saved.id) {
            kept_ids.insert(uuid);
        }
        out.push(saved);
    }

    // Soft-delete any live reminder not present in the new set.
    let live = utx
        .tx
        .query_typed(
            "select id from reminders where user_id = $1 and deleted_at is null",
            &[(&user, Type::UUID)],
        )
        .await?;
    for row in live {
        let id: Uuid = row.get(0);
        if !kept_ids.contains(&id) {
            utx.tx
                .execute_typed(
                    "update reminders set deleted_at = now(), version = version + 1, \
                     updated_at = now() where id = $1",
                    &[(&id, Type::UUID)],
                )
                .await?;
        }
    }

    let reply = Reply::json(200, &out, None)?;
    write::finish(utx, idem, reply).await
}

async fn insert_row(
    tx: &tokio_postgres::Transaction<'_>,
    user: Uuid,
    item: &ReminderPutItem,
    schedule_json: &str,
    label_enc: &Option<Vec<u8>>,
) -> ApiResult<Row> {
    let rows = tx
        .query_typed(
            &format!(
                "insert into reminders \
                 (user_id, reminder_type, schedule, enabled, discreet_text, label_enc) \
                 values ($1, $2, $3::jsonb, $4, $5, $6) returning {COLS}"
            ),
            &[
                (&user, Type::UUID),
                (&item.kind.as_str(), Type::TEXT),
                (&schedule_json, Type::TEXT),
                (&item.enabled, Type::BOOL),
                (&item.discreet_text, Type::BOOL),
                (label_enc, Type::BYTEA),
            ],
        )
        .await?;
    rows.into_iter()
        .next()
        .ok_or_else(|| ApiError::Internal("no reminder row returned".into()))
}

fn validate(body: &RemindersPut) -> ApiResult<()> {
    if body.items.len() > MAX_REMINDERS {
        return Err(ApiError::client(422, "Too Many Reminders"));
    }
    for item in &body.items {
        if parse_hhmm(&item.schedule.time).is_none() {
            return Err(ApiError::client(422, "Invalid Reminder Time"));
        }
        if let Some(days) = item.schedule.days_before
            && !(0..=7).contains(&days)
        {
            return Err(ApiError::client(422, "Invalid Lead Days"));
        }
        if item.kind == ReminderType::Appointment && item.schedule.date.is_none() {
            return Err(ApiError::client(422, "Appointment Requires Date"));
        }
        if let Some(label) = &item.label
            && label.chars().count() > MAX_LABEL_CHARS
        {
            return Err(ApiError::client(422, "Reminder Label Too Long"));
        }
    }
    Ok(())
}

pub(crate) fn reminder(row: &Row, dek: &Dek, user: Uuid) -> ApiResult<Reminder> {
    let kind_str: String = row.get(1);
    let kind = ReminderType::parse(&kind_str)
        .ok_or_else(|| ApiError::Internal(format!("reminders.reminder_type: {kind_str}")))?;
    let schedule_str: String = row.get(2);
    let schedule: ReminderSchedule = serde_json::from_str(&schedule_str)
        .map_err(|e| ApiError::Internal(format!("reminders.schedule: {e}")))?;
    let label_enc: Option<Vec<u8>> = row.get(5);
    let label = match label_enc {
        Some(bytes) => {
            let plain = dek.decrypt(user, LABEL_COLUMN, &bytes)?;
            Some(
                String::from_utf8(plain)
                    .map_err(|e| ApiError::Internal(format!("reminders.label utf8: {e}")))?,
            )
        }
        None => None,
    };
    Ok(Reminder {
        id: row.get::<_, Uuid>(0).to_string(),
        kind,
        schedule,
        enabled: row.get(3),
        discreet_text: row.get(4),
        label,
        version: row.get(6),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_bad_time_and_missing_appointment_date() {
        let bad_time = RemindersPut {
            items: vec![ReminderPutItem {
                id: None,
                kind: ReminderType::LogBbt,
                schedule: ReminderSchedule {
                    time: "25:00".into(),
                    days_before: None,
                    date: None,
                },
                enabled: true,
                discreet_text: false,
                label: None,
            }],
        };
        assert!(validate(&bad_time).is_err());

        let bad_appt = RemindersPut {
            items: vec![ReminderPutItem {
                id: None,
                kind: ReminderType::Appointment,
                schedule: ReminderSchedule {
                    time: "09:00".into(),
                    days_before: None,
                    date: None,
                },
                enabled: true,
                discreet_text: false,
                label: None,
            }],
        };
        assert!(validate(&bad_appt).is_err());
    }
}
