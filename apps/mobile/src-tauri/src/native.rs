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
#[cfg(target_os = "android")]
struct Notifications<R: Runtime>(tauri::plugin::PluginHandle<R>);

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

pub fn notifications<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("notifications")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _app.manage(Notifications(
                _api.register_android_plugin("dev.cyqle.app", "NotificationsPlugin")?,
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
            Err(e) if e.to_string().contains("CYQLE_SIGN_IN_CANCELLED") => Err(Error::Cancelled),
            Err(e) => Err(Error::internal(e)),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, server_client_id);
        Err(Error::Unsupported(
            "Google sign-in is only available on Android. Use email sign-in on desktop.".into(),
        ))
    }
}

/// The launcher entry, one per `activity-alias` in the manifest (spec §3.10).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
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

/// A save returns an empty string, an open returns the file, and cancellation returns None.
pub async fn backup_document<R: Runtime>(
    app: &AppHandle<R>,
    content: Option<String>,
) -> Result<Option<String>> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Document {
            content: Option<String>,
        }
        let handle = &app.state::<Privacy<R>>().0;
        let (command, args) = match content {
            Some(file) => (
                "saveBackup",
                serde_json::json!({"content":file,"name":format!("Cyqle-{}.cyqle",jiff::Zoned::now().date())}),
            ),
            None => ("openBackup", serde_json::json!({})),
        };
        handle
            .run_mobile_plugin_async::<Document>(command, args)
            .await
            .map(|r| r.content)
            .map_err(|_| {
                Error::Api("Could not access the file. Choose a .cyqle backup under 12 MB.".into())
            })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, content);
        Err(Error::Unsupported("Backup files require Android.".into()))
    }
}

/// Opens the native Android share sheet for a file in the app cache dir (Epic 6.2).
pub fn share_file<R: Runtime>(
    app: &AppHandle<R>,
    path: &str,
    mime_type: &str,
    title: &str,
) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        app.state::<Privacy<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>(
                "shareFile",
                serde_json::json!({
                    "path": path,
                    "mimeType": mime_type,
                    "title": title,
                }),
            )
            .map(drop)
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, path, mime_type, title);
        Ok(())
    }
}

/// Result of launching Android's package installer for a verified update APK.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallApkResult {
    pub started: bool,
    pub needs_permission: bool,
}

/// Launches Android's system package installer for a verified APK in the app cache dir.
pub async fn install_apk<R: Runtime>(app: &AppHandle<R>, path: &str) -> Result<InstallApkResult> {
    #[cfg(target_os = "android")]
    {
        app.state::<Privacy<R>>()
            .0
            .run_mobile_plugin_async("installApk", serde_json::json!({ "path": path }))
            .await
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, path);
        Ok(InstallApkResult {
            started: false,
            needs_permission: false,
        })
    }
}

/// One local alarm scheduled via `NotificationsPlugin.syncSchedule` (Epic 5.5).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalNotificationEvent {
    pub id: i32,
    pub trigger_at_ms: i64,
    pub title: String,
    pub body: String,
}

/// Whether Android 13+ `POST_NOTIFICATIONS` is granted (always true on Android < 13 / desktop).
pub fn notification_permission_granted<R: Runtime>(app: &AppHandle<R>) -> Result<bool> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Resp {
            granted: bool,
        }
        let resp: Resp = app
            .state::<Notifications<R>>()
            .0
            .run_mobile_plugin("permissionStatus", ())
            .map_err(Error::internal)?;
        Ok(resp.granted)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(true)
    }
}

/// Prompts the user for Android 13+ `POST_NOTIFICATIONS` after in-app consent (Epic 5.6).
pub async fn request_notification_permission<R: Runtime>(app: &AppHandle<R>) -> Result<bool> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Resp {
            granted: bool,
        }
        let resp: Resp = app
            .state::<Notifications<R>>()
            .0
            .run_mobile_plugin_async("requestPermission", ())
            .await
            .map_err(Error::internal)?;
        Ok(resp.granted)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(true)
    }
}

/// Replaces all scheduled 7-day local fallback alarms on Android (Epic 5.5).
pub fn sync_local_notifications<R: Runtime>(
    app: &AppHandle<R>,
    events: &[LocalNotificationEvent],
) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        app.state::<Notifications<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>(
                "syncSchedule",
                serde_json::json!({ "events": events }),
            )
            .map(drop)
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, events);
        Ok(())
    }
}

/// Fetches the Android FCM registration token if Firebase Messaging is configured, else `None`.
pub async fn fcm_token<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Resp {
            token: Option<String>,
        }
        app.state::<Notifications<R>>()
            .0
            .run_mobile_plugin_async::<Resp>("fcmToken", ())
            .await
            .ok()
            .and_then(|r| r.token)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        None
    }
}

/// App lock status from `KeystorePlugin` (Epic 6.3, spec §3.10, §8.3).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    pub enabled: bool,
    pub locked: bool,
    pub biometric_enabled: bool,
    pub biometric_available: bool,
    pub timeout_secs: i32,
}

/// Current discreet/screen-protection status from `PrivacyPlugin` (Epics 6.3, 6.4).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscreetStatus {
    pub secure_screen: bool,
    pub icon: AppIcon,
}

pub fn lock_status<R: Runtime>(app: &AppHandle<R>) -> Result<LockStatus> {
    #[cfg(target_os = "android")]
    {
        app.state::<Keystore<R>>()
            .0
            .run_mobile_plugin("lockStatus", ())
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(LockStatus {
            enabled: false,
            locked: false,
            biometric_enabled: false,
            biometric_available: false,
            timeout_secs: 60,
        })
    }
}

pub async fn set_lock<R: Runtime>(
    app: &AppHandle<R>,
    enabled: bool,
    pin: Option<&str>,
    biometric_enabled: bool,
    timeout_secs: i32,
) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        let args = serde_json::json!({
            "enabled": enabled,
            "pin": pin,
            "biometricEnabled": biometric_enabled,
            "timeoutSecs": timeout_secs,
        });
        match app
            .state::<Keystore<R>>()
            .0
            .run_mobile_plugin_async::<serde::de::IgnoredAny>("setLock", args)
            .await
        {
            Ok(_) => Ok(()),
            Err(e) if e.to_string().contains("cancelled") => Err(Error::Cancelled),
            Err(e) => Err(Error::Api(e.to_string())),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, enabled, pin, biometric_enabled, timeout_secs);
        Ok(())
    }
}

pub fn unlock_with_pin<R: Runtime>(app: &AppHandle<R>, pin: &str) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        match app
            .state::<Keystore<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>(
                "unlockWithPin",
                serde_json::json!({ "pin": pin }),
            ) {
            Ok(_) => Ok(()),
            Err(e) if e.to_string().contains("wrong_pin") => Err(Error::Api("Wrong PIN".into())),
            Err(e) => Err(Error::internal(e)),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, pin);
        Ok(())
    }
}

pub async fn unlock_with_biometric<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        match app
            .state::<Keystore<R>>()
            .0
            .run_mobile_plugin_async::<serde::de::IgnoredAny>("unlockWithBiometric", ())
            .await
        {
            Ok(_) => Ok(()),
            Err(e) if e.to_string().contains("cancelled") => Err(Error::Cancelled),
            Err(e) => Err(Error::internal(e)),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(())
    }
}

pub fn lock_now<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        app.state::<Keystore<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>("lockNow", ())
            .map(drop)
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(())
    }
}

pub fn discreet_status<R: Runtime>(app: &AppHandle<R>) -> Result<DiscreetStatus> {
    #[cfg(target_os = "android")]
    {
        app.state::<Privacy<R>>()
            .0
            .run_mobile_plugin("status", ())
            .map_err(Error::internal)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(DiscreetStatus {
            secure_screen: false,
            icon: AppIcon::Default,
        })
    }
}

pub fn take_partner_invite<R: Runtime>(app: &AppHandle<R>) -> Result<Option<String>> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Invite {
            token: Option<String>,
        }
        let invite: Invite = app
            .state::<Privacy<R>>()
            .0
            .run_mobile_plugin("takePartnerInvite", ())
            .map_err(Error::internal)?;
        Ok(invite.token)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(None)
    }
}

pub fn partner_reminder<R: Runtime>(app: &AppHandle<R>, enabled: Option<bool>) -> Result<i64> {
    #[cfg(target_os = "android")]
    {
        #[derive(serde::Deserialize)]
        struct Reminder {
            time: i64,
        }
        let result: Reminder = app
            .state::<Notifications<R>>()
            .0
            .run_mobile_plugin("partnerReminder", serde_json::json!({"enabled":enabled}))
            .map_err(Error::internal)?;
        Ok(result.time)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        if enabled == Some(true) {
            return Err(Error::Unsupported("Local reminders require Android".into()));
        }
        Ok(0)
    }
}
