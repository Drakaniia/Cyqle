//! Push notification sender abstraction (Epic 5.4, spec §3.8).
//!
//! Uses FCM HTTP v1 when `FCM_PROJECT_ID` and `FCM_ACCESS_TOKEN` are configured, falling back to
//! a log-only sender (no raw token logged) until Firebase credentials are provisioned.
//!
//! shortcut: `FCM_ACCESS_TOKEN` expects a pre-minted OAuth2 bearer token; upgrade to RS256
//! service-account JWT exchange via WebCrypto once the Firebase project is created.

use api_types::ReminderType;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payload queued from the Cron Trigger to the Queue consumer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueMessage {
    pub user_id: Uuid,
    pub reminder_id: Uuid,
    pub kind: ReminderType,
    pub event_date: NaiveDate,
    pub notification_id: i32,
    pub discreet: bool,
}

/// Concrete push payload for one device. Data-only so Android's FCM receiver cancels any matching
/// local alarm with `notification_id` before posting the single notification (Epic 5.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushMessage {
    pub device_id: Uuid,
    pub token: String,
    pub notification_id: i32,
    pub kind: ReminderType,
    pub event_date: NaiveDate,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushOutcome {
    Sent,
    /// FCM rejected the registration token (`UNREGISTERED` / 404); mark device invalidated.
    InvalidToken,
    /// Temporary failure (network, 5xx, 429); retry via Cloudflare Queues -> DLQ.
    TransientError(String),
}

/// Builds the FCM HTTP v1 JSON payload. Data-only so client-side dedupe always runs.
pub fn fcm_v1_body(msg: &PushMessage) -> serde_json::Value {
    serde_json::json!({
        "message": {
            "token": msg.token,
            "data": {
                "notification_id": msg.notification_id.to_string(),
                "reminder_type": msg.kind.as_str(),
                "event_date": msg.event_date.to_string(),
                "title": msg.title,
                "body": msg.body,
            },
            "android": {
                "priority": "HIGH"
            }
        }
    })
}

/// Classifies an FCM HTTP v1 response status + body into [`PushOutcome`].
pub fn classify_fcm_response(status: u16, body: &str) -> PushOutcome {
    if (200..300).contains(&status) {
        return PushOutcome::Sent;
    }
    if status == 404 || body.contains("UNREGISTERED") || body.contains("INVALID_ARGUMENT") {
        return PushOutcome::InvalidToken;
    }
    PushOutcome::TransientError(format!("fcm status {status}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fcm_v1_payload_is_data_only_with_deterministic_id() {
        let msg = PushMessage {
            device_id: Uuid::nil(),
            token: "tok_123".into(),
            notification_id: 4242,
            kind: ReminderType::LogBbt,
            event_date: NaiveDate::from_ymd_opt(2026, 6, 10).unwrap(),
            title: "Reminder".into(),
            body: "You have a scheduled check-in.".into(),
        };
        let v = fcm_v1_body(&msg);
        assert!(v["message"].get("notification").is_none());
        assert_eq!(v["message"]["data"]["notification_id"], "4242");
        assert_eq!(v["message"]["data"]["reminder_type"], "log_bbt");
    }

    #[test]
    fn classifies_unregistered_as_invalid_token_and_503_as_transient() {
        assert_eq!(classify_fcm_response(200, "{}"), PushOutcome::Sent);
        assert_eq!(
            classify_fcm_response(
                404,
                r#"{"error":{"details":[{"errorCode":"UNREGISTERED"}]}}"#
            ),
            PushOutcome::InvalidToken
        );
        assert!(matches!(
            classify_fcm_response(503, "unavailable"),
            PushOutcome::TransientError(_)
        ));
    }
}
