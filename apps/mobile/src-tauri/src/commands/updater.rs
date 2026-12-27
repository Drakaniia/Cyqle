//! In-app Android APK updater backed by GitHub Releases with SHA-256 verification.

use crate::api::Api;
use crate::error::{Error, Result};
use crate::native;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const LATEST_MANIFEST_URL: &str =
    "https://github.com/Drakaniia/Cyqle/releases/latest/download/latest.json";
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/Drakaniia/Cyqle/releases/latest";
const TRUSTED_RELEASE_PREFIX: &str = "https://github.com/Drakaniia/Cyqle/releases/download/";
const CHECKSUM_ASSET: &str = "SHA256SUMS.txt";
const PROGRESS_EVENT: &str = "update-progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub release_notes: String,
    pub published_at: Option<String>,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub asset_name: Option<String>,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub started: bool,
    pub needs_permission: bool,
    pub path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseManifest {
    version: String,
    #[serde(default)]
    release_notes: String,
    #[serde(default)]
    published_at: Option<String>,
    asset_name: String,
    download_url: String,
    checksum_url: String,
    #[serde(default)]
    size_bytes: Option<u64>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn updater_client(timeout: Duration) -> Result<reqwest::Client> {
    let tls = Api::tls_config()?;
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !trusted_host(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(Into::into)
}

fn trusted_host(url: &reqwest::Url) -> bool {
    matches!(
        url.host_str(),
        Some(
            "api.github.com"
                | "github.com"
                | "objects.githubusercontent.com"
                | "release-assets.githubusercontent.com"
        )
    ) && url.scheme() == "https"
}

fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn is_newer(remote: &str, current: &str) -> bool {
    match (parse_version(remote), parse_version(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

fn parse_sha256_sum(contents: &str, asset_name: &str) -> Option<String> {
    for line in contents.lines() {
        let mut cols = line.split_whitespace();
        let (Some(hash), Some(name)) = (cols.next(), cols.next()) else {
            continue;
        };
        let name = name.trim_start_matches('*');
        if name == asset_name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn safe_asset_name(raw: &str) -> Result<&str> {
    let name = raw.trim();
    if name.is_empty()
        || !name.ends_with(".apk")
        || name.contains(['/', '\\'])
        || name.contains("..")
    {
        return Err(Error::Api("Invalid Update Asset".into()));
    }
    Ok(name)
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn file_sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(Error::internal)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(Error::internal)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_lower(&hasher.finalize()))
}

fn update_cache_path(app: &AppHandle, asset_name: &str) -> Result<PathBuf> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(Error::internal)?
        .join("updates");
    fs::create_dir_all(&dir).map_err(Error::internal)?;
    Ok(dir.join(asset_name))
}

fn no_update(
    current_version: String,
    latest_version: String,
    published_at: Option<String>,
) -> UpdateInfo {
    UpdateInfo {
        current_version,
        latest_version,
        available: false,
        release_notes: String::new(),
        published_at,
        download_url: None,
        checksum_url: None,
        asset_name: None,
        size_bytes: None,
    }
}

fn manifest_to_update_info(
    manifest: ReleaseManifest,
    current_version: String,
) -> Result<UpdateInfo> {
    let latest_version = manifest
        .version
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if !is_newer(&latest_version, &current_version) {
        return Ok(no_update(
            current_version,
            latest_version,
            manifest.published_at,
        ));
    }

    let asset = safe_asset_name(&manifest.asset_name)?;
    if !manifest.download_url.starts_with(TRUSTED_RELEASE_PREFIX)
        || !manifest.checksum_url.starts_with(TRUSTED_RELEASE_PREFIX)
    {
        return Err(Error::Api("Untrusted Update Source".into()));
    }

    Ok(UpdateInfo {
        current_version,
        latest_version,
        available: true,
        release_notes: manifest.release_notes,
        published_at: manifest.published_at,
        download_url: Some(manifest.download_url),
        checksum_url: Some(manifest.checksum_url),
        asset_name: Some(asset.to_owned()),
        size_bytes: manifest.size_bytes,
    })
}

fn classify_check_status(status: reqwest::StatusCode, rate_limit_remaining: Option<&str>) -> Error {
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS
        || (status == reqwest::StatusCode::FORBIDDEN && rate_limit_remaining == Some("0"))
    {
        return Error::Api("Update Rate Limited".into());
    }
    Error::Api("Update Check Failed".into())
}

async fn check_manifest(
    client: &reqwest::Client,
    current_version: &str,
) -> Result<Option<UpdateInfo>> {
    let resp = client
        .get(LATEST_MANIFEST_URL)
        .header("Accept", "application/json")
        .header("User-Agent", format!("Cyqle/{current_version}"))
        .send()
        .await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(Error::Api("Update Check Failed".into()));
    }
    let manifest: ReleaseManifest = resp.json().await?;
    Ok(Some(manifest_to_update_info(
        manifest,
        current_version.to_owned(),
    )?))
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<UpdateInfo> {
    let current_version = app.package_info().version.to_string();
    let client = updater_client(Duration::from_secs(15))?;

    // Primary: static latest.json on GitHub Releases (no REST API rate limit).
    if let Ok(Some(info)) = check_manifest(&client, &current_version).await {
        return Ok(info);
    }

    // Fallback: GitHub REST API (handles older releases without latest.json).
    let resp = client
        .get(LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("Cyqle/{current_version}"))
        .send()
        .await?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(no_update(current_version.clone(), current_version, None));
    }
    if !resp.status().is_success() {
        let remaining = resp
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok());
        return Err(classify_check_status(resp.status(), remaining));
    }

    let release: GithubRelease = resp.json().await?;
    let latest_version = release.tag_name.trim_start_matches(['v', 'V']).to_string();

    if release.draft || release.prerelease || !is_newer(&latest_version, &current_version) {
        return Ok(no_update(
            current_version,
            latest_version,
            release.published_at,
        ));
    }

    let apk = release
        .assets
        .iter()
        .find(|a| a.name.ends_with("android-arm64.apk"))
        .or_else(|| release.assets.iter().find(|a| a.name.ends_with(".apk")));
    let checksum = release.assets.iter().find(|a| a.name == CHECKSUM_ASSET);

    let (Some(apk), Some(checksum)) = (apk, checksum) else {
        return Ok(no_update(
            current_version,
            latest_version,
            release.published_at,
        ));
    };

    Ok(UpdateInfo {
        current_version,
        latest_version,
        available: true,
        release_notes: release.body.unwrap_or_default(),
        published_at: release.published_at,
        download_url: Some(apk.browser_download_url.clone()),
        checksum_url: Some(checksum.browser_download_url.clone()),
        asset_name: Some(apk.name.clone()),
        size_bytes: Some(apk.size),
    })
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    download_url: String,
    checksum_url: String,
    asset_name: String,
) -> Result<InstallResult> {
    let asset = safe_asset_name(&asset_name)?;
    if !download_url.starts_with(TRUSTED_RELEASE_PREFIX)
        || !checksum_url.starts_with(TRUSTED_RELEASE_PREFIX)
    {
        return Err(Error::Api("Untrusted Update Source".into()));
    }

    let current_version = app.package_info().version.to_string();
    let client = updater_client(Duration::from_secs(180))?;

    let checksum_resp = client
        .get(&checksum_url)
        .header("User-Agent", format!("Cyqle/{current_version}"))
        .send()
        .await?;
    if !checksum_resp.status().is_success() {
        return Err(Error::Api("Update Checksum Failed".into()));
    }
    let checksum_text = checksum_resp.text().await?;
    let expected = parse_sha256_sum(&checksum_text, asset)
        .ok_or_else(|| Error::Api("Update Checksum Missing".into()))?;

    let target_path = update_cache_path(&app, asset)?;

    // Reuse an already-downloaded APK if its checksum still matches (e.g. after granting
    // Android's "Install unknown apps" permission).
    let already_valid = target_path.exists()
        && file_sha256(&target_path)
            .map(|h| h == expected)
            .unwrap_or(false);

    if !already_valid {
        let temp_path = target_path.with_extension("apk.part");
        let mut resp = client
            .get(&download_url)
            .header("User-Agent", format!("Cyqle/{current_version}"))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(Error::Api("Update Download Failed".into()));
        }

        let total = resp.content_length();
        let mut file = File::create(&temp_path).map_err(Error::internal)?;
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();
        let mut last_percent: Option<u8> = None;

        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk).map_err(Error::internal)?;
            hasher.update(&chunk);
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            let percent = total.and_then(|t| {
                downloaded
                    .saturating_mul(100)
                    .checked_div(t)
                    .map(|p| p.min(100) as u8)
            });
            if percent != last_percent || last_emit.elapsed() >= Duration::from_millis(120) {
                let _ = app.emit(
                    PROGRESS_EVENT,
                    UpdateProgress {
                        downloaded,
                        total,
                        percent,
                    },
                );
                last_emit = Instant::now();
                last_percent = percent;
            }
        }
        file.flush().map_err(Error::internal)?;
        drop(file);

        let actual = hex_lower(&hasher.finalize());
        if actual != expected {
            let _ = fs::remove_file(&temp_path);
            let _ = fs::remove_file(&target_path);
            return Err(Error::Api("Update Checksum Mismatch".into()));
        }

        let _ = app.emit(
            PROGRESS_EVENT,
            UpdateProgress {
                downloaded,
                total: total.or(Some(downloaded)),
                percent: Some(100),
            },
        );
        fs::rename(&temp_path, &target_path).map_err(Error::internal)?;
    }

    let path_str = target_path.to_string_lossy().into_owned();
    let res = native::install_apk(&app, &path_str).await?;
    Ok(InstallResult {
        started: res.started,
        needs_permission: res.needs_permission,
        path: path_str,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn parses_sha256_manifest() {
        let hash = "a".repeat(64);
        let text = format!("\nmalformed\n{hash}  cyqle-v0.2.0-android-arm64.apk\n");
        assert_eq!(
            parse_sha256_sum(&text, "cyqle-v0.2.0-android-arm64.apk").as_deref(),
            Some(hash.as_str())
        );
        assert_eq!(parse_sha256_sum(&text, "other.apk"), None);
    }

    #[test]
    fn rejects_unsafe_asset_names() {
        assert!(safe_asset_name("../evil.apk").is_err());
        assert!(safe_asset_name("dir/app.apk").is_err());
        assert!(safe_asset_name("app.zip").is_err());
        assert!(safe_asset_name("cyqle-v0.2.0-android-arm64.apk").is_ok());
    }

    #[test]
    fn converts_manifest_and_validates_source() {
        let valid = ReleaseManifest {
            version: "0.1.13".into(),
            release_notes: "Fixes updater".into(),
            published_at: Some("2026-12-26T15:00:00Z".into()),
            asset_name: "cyqle-v0.1.13-android-arm64.apk".into(),
            download_url: format!(
                "{TRUSTED_RELEASE_PREFIX}v0.1.13/cyqle-v0.1.13-android-arm64.apk"
            ),
            checksum_url: format!("{TRUSTED_RELEASE_PREFIX}v0.1.13/SHA256SUMS.txt"),
            size_bytes: Some(12345),
        };
        let info = manifest_to_update_info(valid, "0.1.11".into()).unwrap();
        assert!(info.available);
        assert_eq!(info.latest_version, "0.1.13");
        assert_eq!(info.size_bytes, Some(12345));

        let untrusted = ReleaseManifest {
            version: "0.1.13".into(),
            release_notes: String::new(),
            published_at: None,
            asset_name: "cyqle-v0.1.13-android-arm64.apk".into(),
            download_url: "https://evil.example/app.apk".into(),
            checksum_url: format!("{TRUSTED_RELEASE_PREFIX}v0.1.13/SHA256SUMS.txt"),
            size_bytes: None,
        };
        assert!(manifest_to_update_info(untrusted, "0.1.11".into()).is_err());
    }

    #[test]
    fn classifies_rate_limit_statuses() {
        let err = classify_check_status(reqwest::StatusCode::FORBIDDEN, Some("0"));
        assert!(matches!(err, Error::Api(m) if m == "Update Rate Limited"));
        let err = classify_check_status(reqwest::StatusCode::FORBIDDEN, Some("10"));
        assert!(matches!(err, Error::Api(m) if m == "Update Check Failed"));
        let err = classify_check_status(reqwest::StatusCode::TOO_MANY_REQUESTS, None);
        assert!(matches!(err, Error::Api(m) if m == "Update Rate Limited"));
        let err = classify_check_status(reqwest::StatusCode::INTERNAL_SERVER_ERROR, None);
        assert!(matches!(err, Error::Api(m) if m == "Update Check Failed"));
    }
}
