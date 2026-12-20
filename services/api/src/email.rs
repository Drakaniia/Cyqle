//! OTP email delivery (gate G3: Brevo free tier, 300 emails/day, decided 2026-12-19).
//!
//! `EMAIL_MODE` picks the sender: `"log"` writes the code to the Worker log (staging only),
//! `"brevo"` sends it through the Brevo transactional API. Brevo secrets: `BREVO_API_KEY` and
//! `BREVO_SENDER` (a sender address verified in Brevo; a secret so it stays out of the public repo).
//! The message names no health data, only the code.

use serde_json::{Value, json};

pub const BREVO_URL: &str = "https://api.brevo.com/v3/smtp/email";

/// The Brevo `smtp/email` request body for one sign-in code.
pub fn brevo_body(sender: &str, to: &str, code: &str) -> Value {
    json!({
        "sender": { "name": "Cyqle", "email": sender },
        "to": [{ "email": to }],
        "subject": "Your sign-in code",
        "textContent": format!(
            "Your sign-in code is {code}. It expires in 10 minutes.\n\n\
             If you did not ask for this code, you can ignore this email."
        ),
    })
}

#[cfg(target_arch = "wasm32")]
pub use send::send_code;

#[cfg(target_arch = "wasm32")]
mod send {
    use super::{BREVO_URL, brevo_body};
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
        let not_configured = |_| ApiError::client(503, "Email Delivery Not Configured");
        let api_key = env
            .secret("BREVO_API_KEY")
            .map_err(not_configured)?
            .to_string();
        let sender = env
            .secret("BREVO_SENDER")
            .map_err(not_configured)?
            .to_string();
        let headers = Headers::new();
        headers.set("api-key", api_key.trim()).map_err(internal)?;
        headers
            .set("content-type", "application/json")
            .map_err(internal)?;
        headers
            .set("accept", "application/json")
            .map_err(internal)?;
        let body = brevo_body(sender.trim(), email, code).to_string();
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(body.into()));
        let req = Request::new_with_init(BREVO_URL, &init).map_err(internal)?;
        let resp = Fetch::Request(req).send().await.map_err(internal)?;
        match resp.status_code() {
            200..=299 => Ok(()),
            // The daily quota is spent: the caller can retry tomorrow, like the per-email cap.
            429 => Err(ApiError::client(503, "Email Delivery Unavailable")),
            // The body may echo the address, so only the status is logged.
            status => Err(internal(format!("brevo answered {status}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::brevo_body;

    #[test]
    fn brevo_body_carries_only_the_code() {
        let body = brevo_body("noreply@example.org", "user@example.com", "042917");
        assert_eq!(body["sender"]["email"], "noreply@example.org");
        assert_eq!(body["to"][0]["email"], "user@example.com");
        let text = body["textContent"].as_str().unwrap_or_default();
        assert!(text.contains("042917"));
        assert!(text.contains("10 minutes"));
        assert!(
            !body["subject"]
                .as_str()
                .unwrap_or_default()
                .contains("period")
        );
    }
}
