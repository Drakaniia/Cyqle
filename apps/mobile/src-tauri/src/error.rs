use serde::Serialize;

/// What a command reports to the UI. Serialized as `{ "kind": ..., "message": ... }`.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum Error {
    /// No connection to the API. Logging is disabled until it comes back (spec §9).
    Offline,
    /// The session ended (revoked, expired or signed out elsewhere). Sign in again.
    SignedOut,
    /// The user closed a sign-in sheet.
    #[cfg_attr(
        not(target_os = "android"),
        expect(dead_code, reason = "only the Android sign-in sheet reports a cancel")
    )]
    Cancelled,
    /// A day log changed on another device. Carries the server's copy (none when deleted) for
    /// the keep-mine-or-theirs prompt (spec §5).
    Conflict(Option<Box<api_types::DayLog>>),
    /// The API refused the request: the RFC 7807 title, e.g. "Invalid Or Expired Code".
    Api(String),
    /// A feature is not available on this platform (e.g. Google sign-in on desktop).
    #[cfg_attr(
        target_os = "android",
        expect(
            dead_code,
            reason = "only non-Android targets return unsupported stubs"
        )
    )]
    Unsupported(String),
    /// A bug or a broken device; the message is for logs, not for display.
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn internal(e: impl std::fmt::Display) -> Self {
        Self::Internal(e.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::internal(format!("cache: {e}"))
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if e.is_connect() || e.is_timeout() {
            Self::Offline
        } else {
            Self::internal(format!("http: {e}"))
        }
    }
}
