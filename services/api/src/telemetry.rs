//! Structured JSON logging and request tracing (spec §11, Epic 2.7).
//!
//! Logs are emitted as single-line JSON so Cloudflare Workers Logs index every field.
//! Payloads never include emails, tokens, request bodies, or health data.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct RequestLog<'a> {
    pub level: &'static str,
    pub request_id: &'a str,
    pub method: &'a str,
    pub route: &'a str,
    pub status: u16,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<&'a str>,
}

/// Maps a request method and path segments to a low-cardinality route label for metrics and logs.
pub fn route_label(method: &str, segments: &[&str]) -> &'static str {
    match (method, segments) {
        ("GET", ["v1", "health"]) => "/v1/health",
        ("POST", ["v1", "auth", "otp", "request"]) => "/v1/auth/otp/request",
        ("POST", ["v1", "auth", "otp", "verify"]) => "/v1/auth/otp/verify",
        ("POST", ["v1", "auth", "google"]) => "/v1/auth/google",
        ("POST", ["v1", "auth", "refresh"]) => "/v1/auth/refresh",
        ("POST", ["v1", "auth", "logout"]) => "/v1/auth/logout",
        ("GET" | "PATCH" | "DELETE", ["v1", "me"]) => "/v1/me",
        ("POST", ["v1", "me", "export"]) => "/v1/me/export",
        ("GET", ["v1", "me", "export", _]) => "/v1/me/export/{token}",
        ("GET", ["v1", "me", "sessions"]) => "/v1/me/sessions",
        ("DELETE", ["v1", "me", "sessions", _]) => "/v1/me/sessions/{id}",
        ("POST", ["v1", "shares", "invites"]) => "/v1/shares/invites",
        ("POST", ["v1", "shares", "redeem"]) => "/v1/shares/redeem",
        ("GET", ["v1", "shares"]) => "/v1/shares",
        ("PATCH" | "DELETE", ["v1", "shares", _]) => "/v1/shares/{id}",
        ("GET", ["v1", "partner", _, "summary"]) => "/v1/partner/{owner_id}/summary",
        ("GET" | "PATCH", ["v1", "partner", _, "me"]) => "/v1/partner/{owner_id}/me",
        ("GET", ["v1", "partner", _, "snapshot"]) => "/v1/partner/{owner_id}/snapshot",
        ("GET", ["v1", "partner", _, "predictions"]) => "/v1/partner/{owner_id}/predictions",
        ("GET" | "POST", ["v1", "partner", _, "cycles"]) => "/v1/partner/{owner_id}/cycles",
        ("PATCH" | "DELETE", ["v1", "partner", _, "cycles", _]) => {
            "/v1/partner/{owner_id}/cycles/{id}"
        }
        ("GET", ["v1", "partner", _, "logs"]) => "/v1/partner/{owner_id}/logs",
        ("PUT" | "DELETE", ["v1", "partner", _, "logs", _]) => "/v1/partner/{owner_id}/logs/{date}",
        ("GET", ["v1", "partner", _, "bbt"]) => "/v1/partner/{owner_id}/bbt",
        ("PUT" | "DELETE", ["v1", "partner", _, "bbt", _]) => "/v1/partner/{owner_id}/bbt/{date}",
        ("GET", ["v1", "partner", _, "tests"]) => "/v1/partner/{owner_id}/tests",
        ("PUT", ["v1", "partner", _, "tests", _]) => "/v1/partner/{owner_id}/tests/{date}",
        ("DELETE", ["v1", "partner", _, "tests", _, _]) => {
            "/v1/partner/{owner_id}/tests/{date}/{kind}"
        }
        ("GET" | "POST", ["v1", "partner", _, "life-stages"]) => {
            "/v1/partner/{owner_id}/life-stages"
        }
        ("GET", ["v1", "partner", _, "pregnancies"]) => "/v1/partner/{owner_id}/pregnancies",
        ("POST", ["v1", "partner", _, "pregnancy"]) => "/v1/partner/{owner_id}/pregnancy",
        ("PATCH", ["v1", "partner", _, "pregnancy", _]) => "/v1/partner/{owner_id}/pregnancy/{id}",
        ("GET" | "PUT", ["v1", "partner", _, "reminders"]) => "/v1/partner/{owner_id}/reminders",
        _ => "unmatched",
    }
}

/// Formats a structured request log entry as a single-line JSON string.
pub fn format_request_log(
    request_id: &str,
    method: &str,
    route: &str,
    status: u16,
    duration_ms: u64,
    error: Option<&str>,
) -> String {
    let level = if status >= 500 {
        "error"
    } else if status >= 400 {
        "warn"
    } else {
        "info"
    };
    let entry = RequestLog {
        level,
        request_id,
        method,
        route,
        status,
        duration_ms,
        error,
    };
    serde_json::to_string(&entry).unwrap_or_else(|_| {
        format!(r#"{{"level":"error","request_id":"{request_id}","status":{status}}}"#)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_label_normalizes_session_id() {
        assert_eq!(
            route_label("DELETE", &["v1", "me", "sessions", "abc-123"]),
            "/v1/me/sessions/{id}"
        );
        assert_eq!(
            route_label("GET", &["v1", "partner", "owner-1", "snapshot"]),
            "/v1/partner/{owner_id}/snapshot"
        );
        assert_eq!(
            route_label("GET", &["v1", "partner", "owner-1", "me"]),
            "/v1/partner/{owner_id}/me"
        );
        assert_eq!(route_label("GET", &["unknown"]), "unmatched");
    }

    #[test]
    fn format_request_log_sets_level_and_omits_none_error() {
        let ok = format_request_log("req-1", "GET", "/v1/health", 200, 12, None);
        let parsed: serde_json::Value = serde_json::from_str(&ok).unwrap();
        assert_eq!(parsed["level"], "info");
        assert_eq!(parsed["status"], 200);
        assert_eq!(parsed["duration_ms"], 12);
        assert!(parsed.get("error").is_none());

        let err = format_request_log("req-2", "PATCH", "/v1/me", 500, 45, Some("db timeout"));
        let parsed_err: serde_json::Value = serde_json::from_str(&err).unwrap();
        assert_eq!(parsed_err["level"], "error");
        assert_eq!(parsed_err["error"], "db timeout");
    }
}
