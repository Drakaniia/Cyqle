//! Local sanitized crash log (roadmap Gate G4, spec §11).
//!
//! Captures Rust panics to a bounded local file inside the app cache directory with no third-party
//! SDK and no health data. Messages are scrubbed of email addresses, JWTs, bearer tokens, and
//! long digit runs before writing. Users can manually share or clear the log from Privacy settings.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

const CRASH_LOG_FILE: &str = "cyqle-crash.log";
const MAX_LOG_BYTES: u64 = 16 * 1024;
const MAX_MSG_CHARS: usize = 240;

pub fn log_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join(CRASH_LOG_FILE)
}

/// Installs a panic hook that appends a sanitized crash record to `crash.log`, chaining to any
/// previous hook so stderr/logcat still receives the panic.
pub fn install_panic_hook(cache_dir: PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_owned());
        let raw_msg = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("panic");
        let sanitized = sanitize_message(raw_msg);
        let ts = jiff::Timestamp::now().to_string();
        let entry = format!(
            "{ts} version={} os={} at={location} msg={sanitized}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        );
        let _ = append_bounded(&log_path(&cache_dir), &entry);
        prev(info);
    }));
}

fn append_bounded(path: &Path, entry: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Ok(meta) = fs::metadata(path)
        && meta.len() >= MAX_LOG_BYTES
    {
        let _ = fs::remove_file(path);
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(entry.as_bytes())
}

/// Scrubs emails, JWTs, bearer tokens, and long digit sequences, then truncates.
pub fn sanitize_message(input: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut redact_next = false;
    for raw in input.split_whitespace() {
        if redact_next {
            tokens.push("[redacted]".to_owned());
            redact_next = false;
            continue;
        }
        let lower = raw.to_ascii_lowercase();
        if lower == "bearer" || lower == "bearer:" {
            tokens.push("Bearer".to_owned());
            redact_next = true;
            continue;
        }
        if lower.starts_with("bearer:") {
            tokens.push("Bearer [redacted]".to_owned());
            continue;
        }
        if raw.contains('@')
            || raw.starts_with("eyJ")
            || raw.len() >= 32
                && raw
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
            || raw.chars().filter(char::is_ascii_digit).count() >= 6
        {
            tokens.push("[redacted]".to_owned());
        } else {
            tokens.push(raw.to_owned());
        }
    }
    let joined = tokens.join(" ");
    if joined.chars().count() > MAX_MSG_CHARS {
        let mut out: String = joined.chars().take(MAX_MSG_CHARS).collect();
        out.push('…');
        out
    } else {
        joined
    }
}

pub fn read_log(cache_dir: &Path) -> std::io::Result<Option<String>> {
    let path = log_path(cache_dir);
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)?;
    if text.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

pub fn clear_log(cache_dir: &Path) -> std::io::Result<()> {
    let path = log_path(cache_dir);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrubs_pii_and_tokens() {
        let msg =
            "failed for user@example.com with Bearer eyJhbGciOiJIUzI1NiJ9.abc.def id 12345678";
        let out = sanitize_message(msg);
        assert!(!out.contains("user@example.com"));
        assert!(!out.contains("eyJhbGciOi"));
        assert!(!out.contains("12345678"));
        assert!(out.contains("failed for [redacted]"));
        assert_eq!(
            sanitize_message("auth Bearer:secret123 ok"),
            "auth Bearer [redacted] ok"
        );
    }

    #[test]
    fn truncates_long_messages() {
        let long = "a ".repeat(200);
        let out = sanitize_message(&long);
        assert!(out.chars().count() <= MAX_MSG_CHARS + 1);
        assert!(out.ends_with('…'));
    }

    #[test]
    fn appends_and_clears_log() {
        let dir = std::env::temp_dir().join(format!("cyqle-crash-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(read_log(&dir).unwrap(), None);
        append_bounded(&log_path(&dir), "line1\n").unwrap();
        assert_eq!(read_log(&dir).unwrap().as_deref(), Some("line1\n"));
        clear_log(&dir).unwrap();
        assert_eq!(read_log(&dir).unwrap(), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
