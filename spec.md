# Period Tracker: Product & Technical Spec (v1)

Status: Draft v0.1 | Date: 2026-12-15

## 1. Overview

A free, privacy-conscious cycle tracking app for iOS and Android. It is built with **Tauri 2 (Rust core + SvelteKit UI)** on the client and a **Rust API + Postgres** on **Cloudflare**. It covers period and flow logging, symptoms and mood, ovulation and fertile-window prediction, BBT and ovulation tests, pregnancy mode, reminders, insights, doctor exports and partner sharing. It is inspired by Flo and Clue.

### 1.1 Decisions locked during planning

| Area | Decision |
|---|---|
| Data location | Cloud accounts, server-side backend (Rust API + Postgres) |
| Platforms | iOS + Android (Tauri 2 mobile) |
| Prediction | Adaptive statistics (weighted averages, irregular-cycle handling, confidence ranges) |
| Auth | Passwordless (email magic link/OTP) + Sign in with Apple / Google |
| Server data protection | Field-level encryption; **server holds keys** |
| Frontend | SvelteKit (static adapter, SPA mode) in the Tauri webview |
| Offline | Read-only offline; writes require a connection |
| Business model | Free, no monetization, no ads |
| Partner sharing | Invite link, read-only, limited scopes |
| Extras | Cycle-exclusion, life-stage modes, discreet mode |
| Hosting | Cloudflare stack |

### 1.2 Non-goals (v1)

- Not a contraceptive or conception aid, and no medical diagnosis. Show a disclaimer in onboarding and in the fertile-window UI.
- No community or chat features, no ads, no third-party analytics SDKs.
- No client-side E2EE (see §8 for the trade-off).
- No wearable integration (Apple Health / Health Connect), deferred to v1.1.
- No monetization, subscriptions or paywalls.

### 1.3 Decisions locked during grilling (2026-12-17)

| Area | Decision |
|---|---|
| First build slice | Monorepo + `cycle-engine` only. API, app, auth and the rest follow the milestones. |
| Hosting (§4.3) | Axum + sqlx in Cloudflare Containers behind a Worker, Neon Postgres via Hyperdrive. |
| Platforms | Android first. iOS later via macOS CI runner or a Mac; keep code platform-neutral. |
| Repo | git, root Cargo workspace with existing crates only, GitHub Actions: fmt, clippy `-D warnings`, tests, llvm-cov ≥ 90% on the engine. |
| Dates | `chrono::NaiveDate`; `today` is an explicit engine input. |
| Outliers (§3.7, §6.2) | Cycles < 18 or > 60 days (> 90 in perimenopause) are dropped from statistics and flagged. A user override ("this was real") counts them again. |
| Sparse history (§6.2) | With n < 3 valid cycles, pad with (3 − n) virtual 28-day cycles as the oldest entries, floor σ at 4, confidence Low. |
| Projections (§6.3) | Range for projection k = ± max(1, round(σ·√k)), capped at ±10 (±15 in perimenopause). |
| Late period | Engine returns "late by N days"; projections re-anchor from today. |
| Period duration | 0.85^age weighted mean of the last 12 logged periods (valid 1 to 15 days), rounded; default 5. |
| Ovulation precedence (§6.5) | BBT shift > LH (ovulation = LH day + 1) > calendar (next start − luteal). |
| Luteal learning | Mean of the last 6 BBT-confirmed cycles once ≥ 2 exist, clamped 10 to 16; manual setting overrides. |
| BBT shift rule | 3 temps above the prior-6 max (cover line), 3rd ≥ 0.2 °C above (configurable); disturbed temps skipped. |
| Irregular fertile window (§6.4) | Window still returned, widened by the cycle range, precision Low. Confirmed BBT/LH yields a precise window. |
| Perimenopause (§6.6) | σ × 1.5, range cap ±15, outlier ceiling 90 days. |
| Clinician prompt (§6.4) | 3 of the last 4 valid cycles < 21 or > 38 days, or > 90 days since the last period start outside pregnancy. Thresholds are constants pending clinical review. |
| Partner accounts (§12.8) | Decided 2026-12-18 (G5): full account in the mobile app (reuses OTP/Google auth, `cyqle://invite/<token>` deep link, separate lightweight read-only partner view). |
| G1 hosting (2026-12-18) | `workers-rs` on Workers Free, Hyperdrive (caching off), Neon Free project `cyqle` in `aws-ap-southeast-1`. Queries use tokio-postgres `*_typed` calls. Scale is 2 users, so free-tier headroom is not a concern. |
| G2 Android plugins (2026-12-18) | Official plugins for biometric, deep links and local notifications. Build 4 custom Kotlin plugins in Phase 2: Keystore secure storage, FCM, `FLAG_SECURE`, and icon/name via `activity-alias`. |

#### Phase 1 spike results (2026-12-18)

Code: `spikes/`. CI: `.github/workflows/spikes.yml`. Measured from a home network in PH (Worker colo SIN), not yet from a phone network.

**Hosting (Epic 1.1, G1).** `workers-rs` 0.9 on Workers Free → Hyperdrive → Neon Free works end to end. The table is from the first Neon project in `us-east-1`. The Singapore rerun follows it. Deploy and `sqlx migrate run` both run from GitHub Actions.

| Measure | Result |
|---|---|
| Edge round trip only (404 route) | ~260 ms |
| `/db` (connect + 1 query) | p50 546 ms, p95 699 ms; the query alone ~235 ms (SIN to `us-east-1`) |
| 20 concurrent `/db` | all 200, p95 617 ms |
| Neon cold start after 6 min idle | first query 1015 ms, then ~270 ms |
| `/bench` (1 query for 365 rows, DEK unwrap, AES-GCM decrypt of 143 KB, `predict()`) | CPU 9 to 74 ms (warm 9 to 33), wall p50 924 ms |
| Worker secret (`MASTER_KEY`) | read OK |
| Cron → Queue → consumer | message consumed after 6.4 s (5 s batch timeout), consumer CPU 4 ms |

Findings:
- tokio-postgres named statements break on Hyperdrive. The second statement on a connection fails with `connection closed` or `unexpected message from server`. Use the `*_typed` calls (unnamed statements). They also save a round trip per query.
- Hyperdrive query caching is disabled. Health reads must not be served stale after a write.
- A full-year decrypt is over the 10 ms free CPU limit. Workers did not reject those requests, but we must not depend on that. Delta `/snapshot?since=` keeps normal requests small. Test WebCrypto (`SubtleCrypto`) AES-GCM in place of the WASM `aes-gcm` crate.
- Latency comes from distance: each query adds one SIN to `us-east-1` round trip.

Rerun with Neon in `aws-ap-southeast-1`: `/db` p50 276 ms, p95 360 ms, so the database now adds ~15 ms to the edge round trip. `/bench` CPU is 9 to 41 ms with the WASM `aes-gcm` crate and 9 to 31 ms with WebCrypto (median ~20 vs ~14 ms). WebCrypto saves ~30% but a full-year read stays over 10 ms. Keep the `aes-gcm` crate for now: it is synchronous and host-testable. Switch to WebCrypto if requests start hitting the CPU limit. Keep normal requests small with delta `/snapshot?since=`.

**Android (Epic 1.2, G2).** The CI-built universal debug APK (253 MB, arm64 + x86_64) installs and runs on an API 35 x86_64 emulator. The physical device is not tested yet.

| Capability | Result |
|---|---|
| `cycle-engine` from a Tauri command | works; equals the `regular` golden fixture on device |
| Biometric prompt | official plugin works; it reports `biometryNotEnrolled` on the emulator. The prompt itself needs a device with enrolled biometrics |
| Deep links | official plugin works for `cyqle://invite/abc`. Verified App Links need a hosted `assetlinks.json` (untested) |
| Scheduled local notifications | official plugin works; fired with the app in background. The alarm is inexact (~45 s window) |
| Secure storage in Android Keystore | no official plugin: custom Kotlin plugin |
| FCM token and push | no official plugin: custom Kotlin plugin |
| `FLAG_SECURE` at runtime | no official plugin: custom Kotlin plugin |
| Icon and name via `activity-alias` | no official plugin: custom Kotlin plugin |

**SQLCipher (Epic 1.3).** `rusqlite` with bundled SQLCipher and vendored OpenSSL cross-compiles for `aarch64` and `x86_64` Android in CI. Opening the DB and reading 365 rows takes 4 to 9 ms on the emulator (~20 ms under QEMU), and a wrong key is rejected. Storing the key in Keystore waits on the Keystore plugin.

## 2. Research Takeaways (Flo, Clue)

- Both lead with a cycle calendar and a "what's next" prediction, and log 70 to 100+ symptoms and moods.
- Both offer life-stage modes: period, trying to conceive, pregnancy, perimenopause.
- Both offer doctor-ready summaries, partner sharing, and an anonymous or discreet mode (Flo).
- Clue lets users **exclude a cycle** from analysis so one atypical cycle (postpartum, missed logging) does not skew predictions. Users praise it, so we include it.
- Common complaints: paywalling formerly free features, aggressive upsell pop-ups, and losing offline access to records. Our free model and offline read-only cache address these directly.
- Clue shows a limited number of future cycle predictions for free users. We show all of them.

## 3. Feature Requirements

### 3.1 Cycle & period logging (P0)
- Log period start/end, flow intensity (spotting, light, medium, heavy), and backfill past periods.
- Calendar month view with period, predicted period, fertile window and ovulation day overlays.
- Home screen: current cycle day, phase, days until next period (with a range, e.g. "in 3 to 5 days").

### 3.2 Symptoms, mood & notes (P0)
- Curated catalog of symptoms and moods (target 70+), grouped by category (pain, discharge, mood, energy, sleep, digestion, skin, sex and contraception, other).
- Free-text note per day, plus custom user-defined tags.
- Catalog is **server-driven and versioned** so entries can be added without an app release.

### 3.3 Ovulation & fertile window (P0)
- Estimated ovulation day and 6-day fertile window (ovulation −5 to +1), shown as a range with a confidence indicator.
- Refined by BBT shifts and ovulation (LH) test results when logged (§6).

### 3.4 BBT & ovulation tests (P1)
- Log daily basal body temperature (°C/°F setting) and LH test results (negative, positive, peak).
- Temperature chart with the cover-line and detected shift overlaid.
- Optional extras: cervical mucus and pregnancy-test results.

### 3.5 Pregnancy mode (P1)
- Switching to pregnancy pauses cycle predictions.
- Features: due date (from LMP or manual), week-by-week progress, symptom logging, appointment reminders.
- Postpartum and "ended pregnancy" transitions flag the affected period as excluded by default.

### 3.6 Life-stage modes (P1)
- Modes: **Period tracking**, **Trying to conceive**, **Pregnancy**, **Perimenopause**.
- Each mode changes the home screen, the default tracked fields and the insights shown.
- Mode history is stored with dates so analytics respect past stages.

### 3.7 Cycle exclusion (P1)
- Users can exclude any cycle from predictions and statistics. The cycle remains visible in history, marked excluded.
- Suggested automatically for outliers (cycle shorter than 18 days or longer than 60 days) and after pregnancy.

### 3.8 Reminders & push notifications (P0)
- Types: period approaching, fertile window start, ovulation, log BBT, log symptoms, custom daily reminder, birth-control reminder, appointment reminder.
- Delivery is server-scheduled push (APNs and FCM) with local-notification fallback for the next 7 days of predicted events so reminders still fire offline.
- **Discreet notification text** (see §3.10).

### 3.9 Insights, charts & doctor export (P1)
- Insights: average and variability of cycle and period length, flow trends, symptom frequency by cycle phase, regularity score, cycle-length history chart.
- Insight cards must be rule-based and cite their data ("Your last 6 cycles averaged 29 days").
- **Doctor PDF export**: cycle history, averages, symptom summary, BBT chart. It is generated **on device** by the Rust core (e.g. `printpdf`) from the cached data, so it also works offline.

### 3.10 Discreet / anonymous mode (P1)
- App lock with PIN and biometrics (`tauri-plugin-biometric`), configurable auto-lock timeout.
- Neutral notification text (e.g. "Reminder") and a hidden-content option for the app switcher snapshot.
- Alternate app icon and name (iOS alternate icons, Android `activity-alias`). This needs a small custom native plugin, so it is flagged as a risk (§12).
- Passcode is never sent to the server.

### 3.11 Partner sharing (P1)
- User generates a single-use **invite link** (`cyqle://invite/<token>`, expires in 48h). Opening it takes the partner straight to partner sign-in and skips personal cycle setup.
- Default shared scope: `period_dates` and `predictions`. Optional opt-in scopes: `edit_periods` (requires `period_dates`, lets the partner add and correct period start/end dates with owner undo history), `fertile_window`, and `pregnancy` (week of pregnancy and estimated due date during pregnancy mode). Symptoms, mood, notes, flow, BBT, and test results are **never** shared.
- Connected partners see each other's name and picture (flower avatar or square photo; `birth_date` stays private) in a shared couple card, and each user can edit their own name and photo directly from connected settings.
- Owner can see who has access, change scopes, acknowledge daily check-ins, undo partner date edits, and revoke instantly. Partners need a full account (same passwordless auth).
- Partner home is a dedicated lightweight screen with shared month calendar, period date editor (when granted), support tips, daily check-in with optional local 9 AM reminder, edit history, and disconnect control.

### 3.12 Account & privacy controls (P0)
- Export all data (JSON), delete account (hard delete within 30 days, immediate soft-lock), view and revoke sessions and sharing.
- Consent screens for notifications and data processing, and a plain-language privacy explanation (including that the server can technically decrypt data, see §8).

## 4. Architecture

```
┌──────────────────────────── Mobile (iOS/Android) ────────────────────────────┐
│  SvelteKit UI (SPA)  ⇄  Tauri IPC  ⇄  Rust core (src-tauri)                   │
│                                        ├─ api client (reqwest, token refresh)  │
│                                        ├─ encrypted cache (SQLCipher)          │
│                                        ├─ cycle-engine (shared crate)          │
│                                        ├─ PDF export, local notifications      │
│                                        └─ plugins: biometric, deep-link,       │
│                                           notification, secure storage         │
└───────────────────────────────────┬───────────────────────────────────────────┘
                                    │ HTTPS (TLS 1.3), JWT access + refresh
┌───────────────────────────────────▼───────────────────────────────────────────┐
│ Cloudflare                                                                     │
│  Edge Worker (routing, WAF, rate limiting, Turnstile)                          │
│    └─ Rust API (Axum + sqlx) ── Hyperdrive ──► Postgres                       │
│  Queues + Cron Triggers → notification dispatcher (APNs / FCM)                 │
│  Secrets Store: master key, APNs/FCM creds, OAuth secrets                      │
│  R2: encrypted export bundles (short TTL) and backups                          │
└────────────────────────────────────────────────────────────────────────────────┘
```

### 4.1 Monorepo layout
```
/apps/mobile        Tauri 2 app (src-tauri/ + SvelteKit UI)
/crates/cycle-engine  prediction logic, pure Rust, no I/O (used by app + API tests)
/crates/api-types   shared request/response types (serde)
/services/api       Axum API
/services/notifier  scheduled push dispatcher
/infra              wrangler config, migrations, CI
```

### 4.2 Role of the Tauri Rust core
- Owns all network access, token storage (Keychain/Keystore) and the encrypted local cache. The webview never holds long-lived secrets.
- Runs `cycle-engine` locally so predictions are available offline and the UI is instant. The server runs the same crate for notifications and validation, so both sides agree.
- Exposes typed commands to the UI (`get_calendar`, `log_day`, `export_pdf`, ...). SvelteKit uses `adapter-static` with SSR disabled.

### 4.3 Cloudflare hosting: key risk
Cloudflare has no managed Postgres, and sqlx/Axum do not run directly in a Workers WASM runtime. Recommended approach:

1. **Preferred:** Rust API (Axum + sqlx) in **Cloudflare Containers**, fronted by a Worker, connecting to an external managed Postgres (e.g. Neon) through **Hyperdrive**.
2. **Fallback:** `workers-rs` with a Postgres client over Workers sockets via Hyperdrive.
3. **Fallback:** Move to D1 (SQLite). This conflicts with the Postgres decision, so decide before building.

Run a 1 to 2 day **spike** to confirm the chosen path (cold starts, connection pooling, limits, pricing) before milestone 1 completes. Verify current Containers/Hyperdrive status and limits at that time.

## 5. Data Model (Postgres)

Sensitive columns (`*_enc`) are encrypted at the field level (§8).

```
users(id uuid pk, email_hash, email_enc, apple_sub, google_sub, created_at,
      deleted_at, dek_wrapped bytea, key_version int, locale, timezone, units jsonb)
sessions(id, user_id, refresh_hash, device_id, platform, last_seen, expires_at, revoked_at)
devices(id, user_id, push_token_enc, platform, discreet_notifications bool)
life_stages(id, user_id, mode enum(period, ttc, pregnancy, perimenopause), started_on, ended_on)
cycles(id, user_id, start_date, end_date, excluded bool, exclude_reason, auto_flagged bool)
day_logs(id, user_id, date, flow enum, data_enc bytea, updated_at, version)
   -- data_enc holds symptoms, mood, notes, sex, mucus: encrypted JSON
bbt_logs(id, user_id, date, temp_enc, time_enc, disturbed_enc)
test_logs(id, user_id, date, type enum(lh, pregnancy), result_enc)
pregnancies(id, user_id, lmp_date, due_date, outcome enum, ended_on)
reminders(id, user_id, type, schedule jsonb, enabled, discreet_text)
share_invites(id, owner_id, token_hash, scopes text[], expires_at, redeemed_by, redeemed_at)
share_grants(id, owner_id, partner_id, scopes text[], created_at, revoked_at, check_in_at, acknowledged_at)
partner_edits(id, owner_id, grant_id, cycle_id, previous_start, previous_end, start_date, end_date, applied_version, created_at, undone_at)
audit_log(id, user_id, event, ip_hash, at)      -- minimal, no health data
symptom_catalog(id, key, category, i18n jsonb, version)   -- server-driven catalog
```

Notes:
- Dates stored as local calendar dates (`date`), never UTC timestamps, so a log means the same day on any device.
- `day_logs` use an incrementing `version` for optimistic concurrency. With online-only writes, conflicts are rare (two devices), and last-write-wins with a version check plus a user prompt is enough.
- Row-level security on `user_id` as defense in depth.

## 6. Prediction Engine (`cycle-engine`)

Pure, deterministic and unit-tested Rust crate with golden test fixtures.

### 6.1 Inputs
Ordered list of non-excluded completed cycles (start to next start), period lengths, optional BBT and LH data, current life stage.

### 6.2 Cycle-length estimate
1. Drop excluded cycles and cycles with length < 18 or > 60 days (flag for the user).
2. Take the most recent N = 12 cycles.
3. Weighted mean with exponential decay (weight = 0.85^age_in_cycles), so recent cycles matter more.
4. Weighted standard deviation σ.
5. Fewer than 3 valid cycles: fall back to population default (28 days, σ = 4) blended with the user's data, and show "low confidence".

### 6.3 Next period prediction and confidence range
- Predicted start = last period start + weighted mean (rounded).
- Range = ± max(1, round(1.0 × σ)) days (about 68% interval), with a wider "likely" band at 1.5σ for display. Cap the range at ±10 days.
- Confidence label: High (σ ≤ 2 and ≥ 6 cycles), Medium (σ ≤ 4), Low (otherwise).
- Project the next 3 cycles; confidence widens with each projection.

### 6.4 Irregularity handling
- Flag as irregular if σ > 4.5 days, or the shortest and longest of the last 6 cycles differ by more than 9 days (thresholds configurable, to be reviewed with a clinical advisor).
- Irregular mode: show wider ranges, "might start any day between X and Y", and suppress precise fertile-window claims.
- Gentle prompt to consult a clinician if cycles are consistently < 21 or > 38 days or periods are missed for 3 or more months. This is informational only, with no diagnostic language.

### 6.5 Ovulation and fertile window
- Default estimate: ovulation = next predicted period start − luteal phase length (default 14 days, user-adjustable 10 to 16).
- **BBT refinement:** detect a thermal shift with the "3-over-6" rule (3 consecutive temps above the max of the prior 6, by ≥ 0.2 °C). Confirmed ovulation is set to the day before the shift, and the user's personal luteal length is learned from confirmed cycles.
- **LH refinement:** a positive or peak LH test implies ovulation within about 24 to 36 hours.
- Fertile window = ovulation −5 to +1 days, shown as a range, with estimated vs confirmed state.
- Always show the disclaimer: not a birth-control method.

### 6.6 Modes
- Pregnancy: predictions paused, due date = LMP + 280 days (or manual override).
- Perimenopause: wider ranges, skipped-period tolerance, no fertile-window emphasis by default.
- TTC: fertile window and test logging promoted on the home screen.

### 6.7 Testing
- Property tests (range monotonicity, exclusion invariants), fixture-based tests for regular, irregular, short-history, postpartum and missed-log cases, and cross-check that the mobile and server builds return identical results.

## 7. API (REST, JSON, versioned `/v1`)

| Area | Endpoints |
|---|---|
| Auth | `POST /auth/otp/request`, `POST /auth/otp/verify`, `POST /auth/apple`, `POST /auth/google`, `POST /auth/refresh`, `POST /auth/logout` |
| Account | `GET/PATCH /me`, `POST /me/export`, `DELETE /me` |
| Cycles | `GET /cycles`, `POST /cycles`, `PATCH /cycles/{id}` (incl. `excluded`), `DELETE /cycles/{id}` |
| Day logs | `GET /logs?from&to`, `PUT /logs/{date}`, `DELETE /logs/{date}` |
| BBT / tests | `PUT /bbt/{date}`, `PUT /tests/{date}`, range `GET`s |
| Predictions | `GET /predictions` (server-computed, mirrors the on-device engine) |
| Life stages | `GET /life-stages`, `POST /life-stages` |
| Pregnancy | `POST /pregnancy`, `PATCH /pregnancy/{id}` |
| Reminders | `GET/PUT /reminders`, `POST /devices` (push token) |
| Sharing | `POST /shares/invites`, `POST /shares/redeem`, `POST /shares/activity`, `GET /shares`, `PATCH/DELETE /shares/{id}`, `GET /partner/{owner_id}/summary` |
| Catalog | `GET /catalog/symptoms?version=` |
| Sync | `GET /snapshot?since=` (full or delta read for the offline cache) |

Conventions: idempotency keys on writes, ETag/If-Match on `PUT`, cursor pagination, RFC 7807 error bodies, OpenAPI generated from `api-types`.

## 8. Security & Privacy

### 8.1 Encryption model (server-held keys)
- **Envelope encryption:** each user has a random data-encryption key (DEK), stored wrapped by a master key held in the Cloudflare Secrets Store (a managed KMS is not available, so protect and rotate the master key carefully). Sensitive fields are encrypted with AES-256-GCM (random nonce, `user_id + column` as AAD).
- Key rotation via `key_version`, with background re-wrap jobs.
- Postgres at-rest encryption from the provider as an additional layer. TLS everywhere, and certificate pinning on the mobile client is optional for v1.
- Searchable fields (e.g. email lookup) use a keyed hash (HMAC) in a separate column.
- **Honest trade-off, shown to users in plain language:** because the server holds keys, a compromise of the server and key material, or lawful compulsion on the operator, could expose data. Mitigations: minimal data, minimal logs, no third-party SDKs, a published retention policy, and a documented response process for legal requests. Revisit client-side E2EE (v2) if the threat model requires it. It would disable server-side predictions and reminders.

### 8.2 Authentication & sessions
- Email OTP (6 digits, 10-minute expiry, 5 attempts, hashed at rest) or magic link, plus Sign in with Apple and Google.
- Short-lived JWT access tokens (15 min) plus rotating refresh tokens (reuse detection, hashed in DB), stored in Keychain/Keystore via the Rust core.
- Rate limiting and Turnstile on OTP endpoints. Per-device session list and revoke.

### 8.3 Client
- Local cache in SQLCipher, key in Keychain/Keystore (biometric-gated when lock is on). Cache wiped on logout and account deletion.
- Strict Tauri capabilities and CSP: webview has no direct HTTP, and only the explicitly allowed IPC commands. No remote code loading.
- Screenshots and app-switcher preview protection when the lock is enabled (Android `FLAG_SECURE`, iOS snapshot blur).

### 8.4 Compliance and policy
- GDPR/CCPA-style rights: access, export, deletion, consent. Evaluate applicable US state health-privacy laws and platform health-data rules (Apple, Google Play health apps policies) before launch.
- Data minimization: no location, no advertising IDs, IP addresses stored only as short-lived hashes for abuse control.
- Account deletion removes primary data immediately from use and purges backups within a defined window (target 30 days).
- Privacy policy and in-app disclaimers reviewed by counsel before release.

## 9. Offline Behavior (read-only)
- On launch and foreground, the app pulls `GET /snapshot?since=` and updates the encrypted cache.
- Offline: full read access to calendar, history, insights and PDF export. All logging controls are visibly disabled, with a banner ("You're offline. Logging needs a connection").
- Predictions and the next 7 days of local notifications are computed on device from cached data.
- Reconnect triggers an automatic refresh. There is no write queue in v1 (deliberately simple). Revisit if user feedback demands offline writes.

## 10. UX & Design

- Screens: Onboarding (consent, disclaimer, life-stage and basic cycle questions), Home, Calendar, Daily log, Insights, Reminders, Pregnancy, Sharing, Settings and Privacy.
- Principles: logging in ≤ 3 taps, non-judgmental inclusive language (not gendered in UI copy), accessibility (dynamic type, VoiceOver/TalkBack, color-independent cues), dark mode, localization-ready (ICU messages, RTL).
- Discreet mode options in onboarding and settings, never shown in screenshots or store listings by default.
- No upsell pop-ups, because there is nothing to sell.

## 11. Non-Functional Requirements

| Concern | Target |
|---|---|
| Home screen cold start | < 1.5 s on mid-range devices (from cache) |
| API p95 latency | < 300 ms (read), < 500 ms (write) |
| Availability | 99.9% monthly (API) |
| Backups | Daily encrypted PITR backups, tested restores quarterly |
| Observability | Structured logs without health data, metrics, tracing, crash reporting with PII scrubbing (self-hosted or privacy-reviewed vendor) |
| Testing | Unit (engine ≥ 90% coverage), API integration tests, E2E on devices (Android emulator and iOS simulator), security review before launch |
| CI/CD | GitHub Actions, migrations via `sqlx migrate`, staged deploys (staging → prod), TestFlight and Play internal tracks |

## 12. Risks & Open Questions

1. **Cloudflare + Rust + Postgres fit** (§4.3): spike needed. Decision gate before building the API beyond auth.
2. **Tauri 2 mobile maturity:** plugin coverage for push notifications (APNs/FCM registration), alternate app icons, screenshot protection and secure storage may need custom native Swift/Kotlin plugins. Prototype these first.
3. **Server-held keys** (§8.1): accepted trade-off, but it weighs heavily for reproductive health data. Confirm with legal/privacy review and the target markets' expectations.
4. **Free with no monetization:** infrastructure and compliance costs (push, email OTP, backups, legal review) need a funding plan.
5. **Clinical review:** prediction thresholds (§6) and health copy should be reviewed by a qualified clinician before launch.
6. **Email delivery provider** for OTP (e.g. a transactional email service) is not yet chosen.
7. **App store policies:** both stores have specific rules for health/reproductive data and account deletion. Plan review time.
8. **Partner accounts:** do partners need full accounts, or can a lighter token-based web view suffice?

## 13. Milestones

| # | Milestone | Scope |
|---|---|---|
| 0 | Spikes (1 to 2 wks) | Cloudflare/Rust/Postgres path, Tauri mobile plugins (push, biometric, deep link), SQLCipher cache |
| 1 | Foundation (3 wks) | Monorepo, CI, auth (OTP, Apple, Google), user/session model, field encryption, basic app shell |
| 2 | Core tracking (3 wks) | Cycles, day logs, calendar, symptom catalog, `cycle-engine` v1, predictions UI |
| 3 | Fertility & health (3 wks) | BBT, LH tests, ovulation refinement, cycle exclusion, insights and charts |
| 4 | Modes & reminders (3 wks) | Life-stage modes, pregnancy mode, push and local notifications, discreet notifications |
| 5 | Sharing, export, privacy (3 wks) | Partner invites and view, PDF export, app lock, alternate icon, data export and deletion |
| 6 | Hardening & launch (3 wks) | Offline cache polish, accessibility, load and security testing, store submissions, legal review |

Approximate total: 19 to 21 weeks for a small team (1 to 2 full-stack Rust/Svelte engineers plus design and part-time legal and clinical review).

## 14. Success Metrics
- Onboarding completion rate, share of users who log within the first 3 days
- 30-day retention and weekly logging frequency
- Prediction accuracy: share of periods starting within the predicted range (target ≥ 80% for regular users after 6 cycles)
- Crash-free sessions ≥ 99.5%
- Zero health-data incidents, and account deletion completed within the stated window