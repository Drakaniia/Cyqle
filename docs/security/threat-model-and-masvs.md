# Cyqle Threat Model & OWASP MASVS Self-Review (v1)

Updated: 2026-12-18 (Roadmap Epic 7.3, Track T5, spec §8 & §11).
Paid external security review is deferred to post-v1 (roadmap decision 6).

## 1. Threat Model & Trust Boundaries

| Boundary | Assets | Controls Implemented | Residual Risk / Trade-off |
|---|---|---|---|
| **Android WebView ↔ Rust Core** | Session tokens, health cache, HTTP transport | Strict Tauri CSP (no remote scripts, no direct WebView HTTP). Every IPC command requires an explicit `allow-*` capability in `capabilities/default.json`. | Compromised WebView renderer could invoke allowed IPC commands while unlocked; mitigated by App Lock and `FLAG_SECURE`. |
| **On-device Storage** | SQLCipher DB (`cache.db`), refresh token, local crash log | SQLCipher 256-bit raw key wrapped by Android Keystore (`KeystorePlugin.kt`). When App Lock is enabled, key access is gated by Biometric `CryptoObject` or PBKDF2 PIN wrap. Local crash log (`crash.rs`) strips emails, JWTs, bearer tokens, and long digit runs and never reads health tables. | Rooted device with live memory inspection while app is unlocked. |
| **Network (App ↔ Cloudflare Workers)** | JWT access tokens, refresh tokens, health payloads | `reqwest` on `rustls` over HTTPS/TLS 1.2+ using Android system trust store. Access tokens expire in 15 min; refresh tokens rotate with reuse detection. | **Certificate pinning deferred to Phase 9** (decided 2026-12-18): avoids bricking sideloaded APKs when Cloudflare/CA certificates rotate. |
| **API Worker ↔ Neon Postgres** | Encrypted health fields, wrapped DEKs, `email_hash` | Per-user AES-256-GCM DEK wrapped by `MASTER_KEY` with `user_id \|\| column` AAD. Postgres RLS on `cyqle_app` role (`db::as_user`). Per-IP rate limiting (`AUTH_LIMITER`, `API_LIMITER`). Structured logs (`telemetry.rs`) never log health fields or PII. | **Server-held keys trade-off (§8.1):** compromise of both Cloudflare secrets and Neon DB, or a valid legal order, could expose stored data. Disclosed in Privacy screen and policy. |
| **Partner Sharing** | Scoped summary (`period_dates`, `predictions`, `fertile_window`) | Single-use 48 h invite tokens stored hashed (`secret_hash`). Server enforces scopes in `services/api/src/sharing.rs`; symptoms, notes, and BBT are never queried or serialized. Instant revoke. | Partner can screenshot their own phone if they disable their own privacy settings. |
| **Push & Local Notifications** | Lock-screen visibility | Push payloads never include health data; discreet mode replaces copy with neutral text ("Reminder"). Invalid FCM tokens are purged (`devices.invalidated_at`). | Standard OS notification metadata (app icon/name) unless Discreet Mode (`LauncherDiscreet`) is enabled. |

## 2. OWASP MASVS v2 Self-Review Checklist

- **MASVS-STORAGE**
  - [x] Sensitive health data & refresh token stored only inside Keystore-keyed SQLCipher (`apps/mobile/src-tauri/src/cache.rs`).
  - [x] No sensitive data written to Android logs, WebView `localStorage`, or unencrypted preferences.
  - [x] `FLAG_SECURE` enabled automatically with App Lock and toggleable in Discreet Mode (`PrivacyPlugin.kt`).
  - [x] Local cache wiped on logout and account deletion (`commands/data_rights.rs`).
- **MASVS-CRYPTO**
  - [x] AES-256-GCM with random 96-bit nonces and per-user/column AAD (`services/api/src/crypto.rs`).
  - [x] Keyed HMAC-SHA256 for email/OTP/refresh-token lookup hashes.
  - [x] Zero-downtime master-key rotation (`MASTER_KEY_PREV` + `rewrap_stale_deks` background job).
- **MASVS-AUTH**
  - [x] Short-lived HS256 JWT (15 min) + rotating refresh tokens with reuse-detection session revocation.
  - [x] OTP 6-digit codes: 10 min expiry, max 5 attempts, 60 s cooldown, 10/day cap, hashed at rest.
  - [x] Biometric unlock backed by Android Keystore `CryptoObject` (not boolean UI gate).
  - [x] Session list and per-device revocation (`GET /v1/me/sessions`, `DELETE /v1/me/sessions/{id}`).
- **MASVS-NETWORK**
  - [x] TLS enforced via `rustls`; cleartext HTTP disabled in Android release builds.
  - [x] Certificate pinning: explicitly deferred to Phase 9 for sideloaded APK reliability.
- **MASVS-PLATFORM**
  - [x] Minimal Tauri capabilities (`capabilities/default.json`), strict CSP, no arbitrary IPC or eval.
  - [x] Deep links (`cyqle://invite/<token>`) validate token format before API call; cannot redeem own invite.
- **MASVS-CODE**
  - [x] Automated `cargo audit`, `cargo deny`, `npm audit --audit-level=high`, and CodeQL in `.github/workflows/security.yml`.
  - [x] Release APKs signed via CI keystore secrets with published SHA-256 checksums.
- **MASVS-PRIVACY**
  - [x] Zero third-party analytics, ads, location, or crash-reporting SDKs (Gate G4: local sanitized crash log only).
  - [x] Full JSON data export (`POST /v1/me/export`) and immediate soft-lock + 30-day hard-delete (`DELETE /v1/me`).
