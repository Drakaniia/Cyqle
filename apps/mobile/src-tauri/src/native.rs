//! Custom Kotlin plugins (gate G2) in `gen/android/app/src/main/java/dev/cyqle/app/`. They are
//! called from Rust only, so the webview gets no permission for them.

use crate::error::{Error, Result};
#[cfg(target_os = "android")]
use tauri::Manager;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Runtime};

#[cfg(target_os = "android")]
struct Keystore<R: Runtime>(tauri::plugin::PluginHandle<R>);
#[cfg(target_os = "android")]
struct GoogleSignIn<R: Runtime>(tauri::plugin::PluginHandle<R>);
#[cfg(target_os = "android")]
struct Privacy<R: Runtime>(tauri::plugin::PluginHandle<R>);

pub fn keystore<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("keystore")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _app.manage(Keystore(
                _api.register_android_plugin("dev.cyqle.app", "KeystorePlugin")?,
            ));
            Ok(())
        })
        .build()
}

pub fn google_sign_in<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("google-sign-in")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _app.manage(GoogleSignIn(
                _api.register_android_plugin("dev.cyqle.app", "GoogleSignInPlugin")?,
            ));
            Ok(())
        })
        .build()
}

pub fn privacy<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("privacy")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _app.manage(Privacy(
                _api.register_android_plugin("dev.cyqle.app", "PrivacyPlugin")?,
            ));
            Ok(())
        })
        .build()
}

#[derive(serde::Deserialize)]
pub struct CacheKey {
    /// Standard base64 of 32 bytes.
    pub key: String,
    /// A new key: the old cache file, if any, cannot be read and must be deleted.
    pub fresh: bool,
}

/// The SQLCipher key from the Android Keystore.
pub fn cache_key<R: Runtime>(app: &AppHandle<R>) -> Result<CacheKey> {
    #[cfg(target_os = "android")]
    {
        app.state::<Keystore<R>>()
            .0
            .run_mobile_plugin("cacheKey", ())
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(Error::internal("secure storage is Android-only for now"))
    }
}

/// A Google ID token for `server_client_id`, from the Credential Manager sheet.
pub async fn google_id_token<R: Runtime>(
    app: &AppHandle<R>,
    server_client_id: &str,
) -> Result<String> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct IdToken {
            id_token: String,
        }
        let args = serde_json::json!({ "serverClientId": server_client_id });
        let handle = &app.state::<GoogleSignIn<R>>().0;
        match handle
            .run_mobile_plugin_async::<IdToken>("idToken", args)
            .await
        {
            Ok(t) => Ok(t.id_token),
            Err(e) if e.to_string().contains("cancelled") => Err(Error::Cancelled),
            Err(e) => Err(Error::internal(e)),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, server_client_id);
        Err(Error::internal("Google sign-in is Android-only for now"))
    }
}

/// The launcher entry, one per `activity-alias` in the manifest (spec §3.10).
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppIcon {
    Default,
    Discreet,
}

/// Turns `FLAG_SECURE` on or off: no screenshots or app-switcher preview (spec §8.3). The plugin
/// keeps the choice across restarts.
pub fn set_secure_screen<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        app.state::<Privacy<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>(
                "setSecure",
                serde_json::json!({ "enabled": enabled }),
            )
            .map(drop)
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, enabled);
        Err(Error::internal("screen protection is Android-only for now"))
    }
}

/// Shows `icon` in the launcher and hides the other entry.
pub fn set_app_icon<R: Runtime>(app: &AppHandle<R>, icon: AppIcon) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        app.state::<Privacy<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>(
                "setIcon",
                serde_json::json!({ "icon": icon }),
            )
            .map(drop)
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, icon);
        Err(Error::internal("icon switching is Android-only for now"))
    }
}
