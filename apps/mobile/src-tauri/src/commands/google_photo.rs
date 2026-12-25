//! Optional profile picture from the user's Google account. The webview has no network, so the
//! core remembers the `picture` claim of the Google ID token and downloads it only when the user
//! taps "Use Google photo". The webview re-encodes it like any picked photo before it is saved.

use crate::cache;
use crate::error::Result;
use crate::session::Core;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

#[derive(Deserialize)]
struct Claims {
    picture: Option<String>,
}

#[derive(Serialize)]
pub struct GooglePhoto {
    pub mime: String,
    pub data: String,
}

/// Only HTTPS pictures served by Google are ever fetched.
pub fn trusted(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url
            .host_str()
            .is_some_and(|host| host.ends_with(".googleusercontent.com"))
}

/// The picture URL of a Google ID token, resized to 256 px. The token came straight from Google's
/// own sign-in sheet and the API verifies it separately, so the claim is read without a signature check.
pub fn picture_url(id_token: &str) -> Option<String> {
    let payload = URL_SAFE_NO_PAD.decode(id_token.split('.').nth(1)?).ok()?;
    let picture = serde_json::from_slice::<Claims>(&payload).ok()?.picture?;
    let url = Url::parse(&picture).ok().filter(trusted)?;
    let base = url.as_str().split(['?', '#']).next()?;
    let base = base.rsplit_once('=').map_or(base, |(head, _)| head);
    Some(format!("{base}=s256-c"))
}

#[tauri::command]
pub async fn google_photo_available(app: AppHandle, core: State<'_, Core>) -> Result<bool> {
    let mut state = core.lock().await;
    Ok(state.cache(&app)?.get(cache::GOOGLE_PICTURE)?.is_some())
}

#[tauri::command]
pub async fn google_photo(app: AppHandle, core: State<'_, Core>) -> Result<Option<GooglePhoto>> {
    let url = {
        let mut state = core.lock().await;
        state.cache(&app)?.get(cache::GOOGLE_PICTURE)?
    };
    let Some(url) = url else { return Ok(None) };
    let (mime, bytes) = core.api.image(&url).await?;
    Ok(Some(GooglePhoto {
        mime,
        data: STANDARD.encode(bytes),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(picture: &str) -> String {
        let payload = serde_json::json!({ "picture": picture }).to_string();
        format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(payload))
    }

    #[test]
    fn resizes_google_pictures() {
        let url = "https://lh3.googleusercontent.com/a/ACg8oc=s96-c";
        assert_eq!(
            picture_url(&token(url)).as_deref(),
            Some("https://lh3.googleusercontent.com/a/ACg8oc=s256-c")
        );
        let bare = "https://lh3.googleusercontent.com/a/ACg8oc";
        assert_eq!(
            picture_url(&token(bare)).as_deref(),
            Some("https://lh3.googleusercontent.com/a/ACg8oc=s256-c")
        );
    }

    #[test]
    fn rejects_other_hosts_schemes_and_broken_tokens() {
        for url in [
            "http://lh3.googleusercontent.com/a/x",
            "https://googleusercontent.com.evil.test/a/x",
            "https://evil.test/lh3.googleusercontent.com",
            "https://user@lh3.googleusercontent.com/a/x",
            "https://lh3.googleusercontent.com:8443/a/x",
        ] {
            assert_eq!(picture_url(&token(url)), None, "{url}");
        }
        assert_eq!(picture_url("not-a-token"), None);
        assert_eq!(picture_url("e30.!!!.sig"), None);
    }
}
