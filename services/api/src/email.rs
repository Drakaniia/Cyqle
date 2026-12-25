//! OTP email delivery (gate G3: Brevo free tier, 300 emails/day, decided 2026-12-19).
//!
//! `EMAIL_MODE` picks the sender: `"log"` writes the code to the Worker log (local/dev only),
//! `"brevo"` sends it through the Brevo transactional API. Brevo secrets: `BREVO_API_KEY` and
//! `BREVO_SENDER` (verified sender in Brevo, either `email@domain` or `Name <email@domain>`;
//! kept as a secret so it stays out of the public repo).
//! The message names no health data, only the code.

use serde_json::{Value, json};

pub const BREVO_URL: &str = "https://api.brevo.com/v3/smtp/email";
const DEFAULT_SENDER_NAME: &str = "Cyqle";

/// Splits `"Display Name <addr@example.com>"` into `(name, email)`.
/// Falls back to `("Cyqle", trimmed)` when no angle brackets are present.
pub fn parse_sender(raw: &str) -> Option<(&str, &str)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (name, email) = match trimmed.split_once('<') {
        Some((n, rest)) => {
            let addr = rest.strip_suffix('>')?.trim();
            let n = n.trim();
            (if n.is_empty() { DEFAULT_SENDER_NAME } else { n }, addr)
        }
        None => (DEFAULT_SENDER_NAME, trimmed),
    };
    let valid_addr = !email.is_empty()
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    valid_addr.then_some((name, email))
}

/// The Brevo `smtp/email` request body for one sign-in code.
pub fn brevo_body(sender: &str, to: &str, code: &str) -> Value {
    let (sender_name, sender_email) =
        parse_sender(sender).unwrap_or((DEFAULT_SENDER_NAME, sender.trim()));
    let text = format!(
        "Your sign-in code is {code}. It expires in 10 minutes.\n\n\
         If you did not ask for this code, you can ignore this email."
    );
    let html = format!(
        "<div style=\"font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;\
         color:#1f2328;line-height:1.5;max-width:440px;margin:0 auto;padding:24px;\">\
         <p style=\"margin:0 0 12px;font-size:15px;\">Your sign-in code is:</p>\
         <p style=\"margin:0 0 16px;padding:14px 18px;background:#f4f5f7;border-radius:10px;\
         font-size:28px;font-weight:700;letter-spacing:0.24em;text-align:center;\
         font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;\">{code}</p>\
         <p style=\"margin:0 0 16px;font-size:14px;color:#57606a;\">It expires in 10 minutes.</p>\
         <p style=\"margin:0;font-size:13px;color:#6e7781;\">\
         If you did not ask for this code, you can ignore this email.</p>\
         </div>"
    );
    json!({
        "sender": { "name": sender_name, "email": sender_email },
        "to": [{ "email": to }],
        "subject": "Your sign-in code",
        "textContent": text,
        "htmlContent": html,
    })
}

/// Maps a non-2xx Brevo HTTP status to an `ApiError` without including response bodies or PII.
pub fn map_brevo_error(status: u16) -> crate::error::ApiError {
    use crate::error::ApiError;
    match status {
        // Daily quota exhausted: caller can retry later.
        429 => ApiError::client(503, "Email Delivery Unavailable"),
        // Invalid API key, unverified sender, or IP restriction.
        401 | 403 => ApiError::Internal(format!("brevo auth rejected: {status}")),
        400 => ApiError::Internal(format!("brevo bad request: {status}")),
        _ => ApiError::Internal(format!("brevo answered {status}")),
    }
}

#[cfg(target_arch = "wasm32")]
pub use send::send_code;

#[cfg(target_arch = "wasm32")]
mod send {
    use super::{BREVO_URL, brevo_body, map_brevo_error, parse_sender};
    use crate::entry::internal;
    use crate::error::{ApiError, ApiResult};
    use worker::{Env, Fetch, Headers, Method, Request, RequestInit, console_log};

    /// Delivers an OTP code with the sender `EMAIL_MODE` names. 503 when none is configured.
    pub async fn send_code(env: &Env, email: &str, code: &str) -> ApiResult<()> {
        match env.var("EMAIL_MODE").map(|v| v.to_string()).as_deref() {
            Ok("log") => {
                // The domain only, so the log holds no full address.
                let domain = email.rsplit_once('@').map_or("", |(_, d)| d);
                console_log!("otp for *@{domain}: {code}");
                Ok(())
            }
            Ok("brevo") => send_brevo(env, email, code).await,
            _ => Err(ApiError::client(503, "Email Delivery Not Configured")),
        }
    }

    async fn send_brevo(env: &Env, email: &str, code: &str) -> ApiResult<()> {
        let not_configured = || ApiError::client(503, "Email Delivery Not Configured");
        let api_key = env
            .secret("BREVO_API_KEY")
            .map_err(|_| not_configured())?
            .to_string();
        let api_key = api_key.trim();
        if api_key.is_empty() {
            return Err(not_configured());
        }
        let sender = env
            .secret("BREVO_SENDER")
            .map_err(|_| not_configured())?
            .to_string();
        if parse_sender(&sender).is_none() {
            return Err(not_configured());
        }
        let headers = Headers::new();
        headers.set("api-key", api_key).map_err(internal)?;
        headers
            .set("content-type", "application/json")
            .map_err(internal)?;
        headers
            .set("accept", "application/json")
            .map_err(internal)?;
        let body = brevo_body(&sender, email, code).to_string();
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(body.into()));
        let req = Request::new_with_init(BREVO_URL, &init).map_err(internal)?;
        let resp = Fetch::Request(req).send().await.map_err(internal)?;
        let status = resp.status_code();
        if (200..=299).contains(&status) {
            Ok(())
        } else {
            Err(map_brevo_error(status))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{brevo_body, map_brevo_error, parse_sender};
    use crate::error::ApiError;

    #[test]
    fn parse_sender_handles_bare_and_named_addresses() {
        assert_eq!(
            parse_sender("noreply@example.org"),
            Some(("Cyqle", "noreply@example.org"))
        );
        assert_eq!(
            parse_sender("Cyqle Period Tracker<alistairybaez574@gmail.com>"),
            Some(("Cyqle Period Tracker", "alistairybaez574@gmail.com"))
        );
        assert_eq!(
            parse_sender("  Cyqle App < hello@example.org >  "),
            Some(("Cyqle App", "hello@example.org"))
        );
        assert_eq!(parse_sender("   "), None);
        assert_eq!(parse_sender("not-an-email"), None);
        assert_eq!(parse_sender("Name <>"), None);
    }

    #[test]
    fn brevo_body_carries_only_the_code() {
        let body = brevo_body(
            "Cyqle Period Tracker<noreply@example.org>",
            "user@example.com",
            "042917",
        );
        assert_eq!(body["sender"]["name"], "Cyqle Period Tracker");
        assert_eq!(body["sender"]["email"], "noreply@example.org");
        assert_eq!(body["to"][0]["email"], "user@example.com");
        let text = body["textContent"].as_str().unwrap_or_default();
        let html = body["htmlContent"].as_str().unwrap_or_default();
        assert!(text.contains("042917"));
        assert!(text.contains("10 minutes"));
        assert!(html.contains("042917"));
        assert!(html.contains("10 minutes"));
        assert!(
            !body["subject"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .contains("period")
        );
    }

    #[test]
    fn map_brevo_error_classifies_statuses_without_pii() {
        match map_brevo_error(429) {
            ApiError::Client(p) => assert_eq!(p.status, 503),
            ApiError::Internal(m) => panic!("expected 503 client error, got {m}"),
        }
        for (code, expected) in [
            (400, "brevo bad request: 400"),
            (401, "brevo auth rejected: 401"),
            (403, "brevo auth rejected: 403"),
            (500, "brevo answered 500"),
        ] {
            match map_brevo_error(code) {
                ApiError::Internal(msg) => assert_eq!(msg, expected),
                ApiError::Client(p) => panic!("expected internal error, got {}", p.status),
            }
        }
    }
}
