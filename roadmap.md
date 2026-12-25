# Period Tracker: Roadmap (v1)

Source: `spec.md` v0.1 with the decisions locked on 2026-12-17 (§1.3). Updated: 2026-12-19.

This roadmap gives order and dependencies only. It has no dates or durations. References like (§6.2) point to `spec.md`.

## How to read this

- Phases run in order. A phase starts when the exit criteria of the phases it depends on are met.
- Cross-cutting tracks (legal, clinical, design, security, funding) run alongside the phases. Each track has a deadline phase.
- Each epic lists its tasks as a checklist and ends with **Done when**: the acceptance criteria.
- `[x]` is done, `[ ]` is open, `[-]` moved out of v1 (to Phase 9). **Gate Gn** is a decision that blocks later work (see "Decision gates").

## Changes from the spec's milestone plan (§13)

1. **Engine first.** The `cycle-engine` slice is built and tested (§1.3, "First build slice").
2. **Spikes after the engine, before any API code.** The Cloudflare gate blocks the API beyond auth (§12.1).
3. **Android first.** Phases 1 to 7 target Android only. iOS-only work moves to Phase 8: APNs, Sign in with Apple, Keychain, alternate icons, snapshot blur, TestFlight and App Store.
4. **Sign in with Apple moves to Phase 8.** The Android launch does not need it. App Store review requires it on iOS when Google sign-in is offered.
5. **Android ships before iOS.** Phase 7 ends with a signed APK on GitHub Releases.
6. **Free tier only** (decided 2026-12-18). No paid plans or fees. This changes:
   - Hosting: Cloudflare Containers needs the paid Workers plan. The API runs as `workers-rs` (WASM) on Workers Free, reaching Neon Free through Hyperdrive. The server uses `tokio-postgres`, not sqlx. `sqlx-cli` still runs migrations from CI.
   - Secrets: plain Worker secrets (`wrangler secret put`) replace the Secrets Store.
   - Distribution: no Play Store ($25) and no App Store ($99/yr). Android ships as a signed APK on GitHub Releases. Phase 8 (iOS) is deferred.
   - Reviews: the paid external security review and legal review become self-review with free tools. The paid reviews move to the post-v1 backlog.
7. **Build and release in GitHub Actions, not locally** (decided 2026-12-18). The repo is public, so Actions minutes are free. Docker images, Android builds (APK, cross-compiles, OpenSSL/SQLCipher), releases and deploys all run in CI. Local work is editing, host tests, and installing CI-built APKs on the emulator or a phone with `adb`. Docker is not installed locally.
8. **No domain, no Firebase in v1** (decided 2026-12-19). The API stays on `workers.dev`. WAF rules and Turnstile move to Phase 9. Reminders are local-only (the 7-day schedule, refreshed when the app opens); FCM push moves to Phase 9. The notifier keeps its log-only push fallback.

### Free-tier limits that bind the design (checked 2026-12-18)

| Service | Free limit | Design impact |
|---|---|---|
| Workers | 100k requests/day, 10 ms CPU per request | Measure CPU per endpoint in G1. Engine and AES-GCM must fit. |
| Hyperdrive | 100k queries/day | Batch reads. `/snapshot` should be one or two queries. |
| Queues | 10k operations/day, 24 h retention | Notifier batches messages. Caps daily reminder volume. |
| Cron Triggers | Included | Notifier schedule. |
| Neon | 100 CU-hours/month and 1 GB storage per project, 10 branches | Staging and prod as branches. Scale-to-zero adds cold starts. |
| R2 | Free tier | Data-export bundles (6.5) and encrypted DB backups (7.4). |
| GitHub Actions | Unlimited minutes on public repos | All builds, releases, migrations, backups. |

## Phase overview

| # | Phase | Goal | Depends on | Status |
|---|---|---|---|---|
| 0 | Engine slice | Monorepo, CI and `cycle-engine` v1 (§6) | – | Done |
| 1 | Spikes | Prove the hosting path and the Android plugins | 0 | Done |
| 2 | Foundation | API skeleton, auth, field encryption, Android app shell | 1 (G1, G2) | Done except physical-device and phone-network checks |
| 3 | Core tracking | Periods, day logs, catalog, predictions, offline cache, Home and Calendar | 2 | In progress |
| 4 | Fertility & health | BBT, LH tests, cycle exclusion, insights and charts | 3 | In progress |
| 5 | Modes & reminders | Life stages, pregnancy, push and local notifications | 3 | In progress |
| 6 | Sharing, export, privacy | Partner view, PDF export, app lock, discreet mode, data rights | 4, 5 | In progress |
| 7 | Hardening & Android launch | Performance, accessibility, security, ops, APK on GitHub Releases | 6 | In progress (T1/T2 self-reviews await owner sign-off; `v1.0.0-beta.1` tag pending) |
| 8 | iOS | Platform parity and App Store release | 7, and funding for the Apple developer account | Deferred (paid) |
| 9 | Post-v1 backlog | Deferred features | 7 | – |

```mermaid
graph LR
  P0[0 Engine] --> P1[1 Spikes]
  P1 --> P2[2 Foundation]
  P2 --> P3[3 Core tracking]
  P3 --> P4[4 Fertility]
  P3 --> P5[5 Modes & reminders]
  P4 --> P6[6 Sharing/export/privacy]
  P5 --> P6
  P6 --> P7[7 Android launch]
  P7 -.deferred, paid.-> P8[8 iOS]
  P7 --> P9[9 Post-v1]
```

---

## Phase 0: Engine slice

### Epic 0.1: Repo and CI
- [x] Root Cargo workspace with the existing crates only (`crates/*`).
- [x] GitHub Actions: `cargo fmt --check`, `clippy -D warnings`, tests, `llvm-cov` ≥ 90% on the engine (§11).

### Epic 0.2: `cycle-engine` v1 (§6, §1.3)
- [x] `predict(input, today)` with `today` as an explicit input and `chrono::NaiveDate` dates.
- [x] Outlier drop (< 18 or > 60 days, > 90 in perimenopause), flagging, and the "this was real" override.
- [x] Sparse history: pad with virtual 28-day cycles, floor σ at 4, confidence Low.
- [x] Projections with ±max(1, round(σ·√k)), capped at ±10 (±15 in perimenopause), plus the 1.5σ display band.
- [x] Late period ("late by N") and re-anchoring from today.
- [x] Period duration from a 0.85^age weighted mean of the last 12 periods.
- [x] Ovulation precedence (BBT > LH > calendar) and luteal learning from BBT-confirmed cycles.
- [x] BBT 3-over-6 shift detection that skips disturbed temps.
- [x] Irregular handling with a widened, low-precision fertile window.
- [x] Clinician prompt, pregnancy due date and gestational age.
- [x] Tests: `predict.rs`, `bbt.rs`, `invariants.rs`.

### Epic 0.3: Engine follow-ups (finish before the phase noted)
- [x] Add `serde` derives behind a `serde` feature so `api-types` and Tauri IPC can carry engine types (before Phase 2).
- [x] Move the fixture cases (regular, irregular, short-history, postpartum, missed-log) into shared data files. App and API tests can then run the same golden set (§6.7, before Phase 3). Files: `crates/cycle-engine/fixtures/*.json` (`{ today, input, expected }`), checked by `tests/golden.rs`.
- [x] Expose the BBT cover line value, not only the shift date, for the temperature chart (§3.4, before Phase 4). `detect_bbt_shift` returns `BbtShift { ovulation, cover_line }`.
- [x] Add an `insights` module: average and variability of cycle and period length, regularity score, cycle-length history, and cycle-phase classification for a date. Symptom frequency by phase needs the phase function (§3.9, before Phase 4). `insights(input)` and `phase_on(input, date, today)`. Regularity (share of cycles within ±3 days of the median) and the ±1-day ovulatory phase go to clinical review (T2).
- [x] Decide how life-stage history reaches the engine (before Phase 5). Decided 2026-12-18: `Input.stages` is the dated stage list, one entry per `life_stages` row. The current mode is the stage in effect today. Each cycle is judged by the stage in effect at its start, so the 90-day perimenopause ceiling applies only to perimenopause cycles.
- [x] Add a CI job that builds and tests the engine for `aarch64-linux-android` (§6.7 cross-check, before Phase 3). `engine-android` runs `cross test` under QEMU.

**Done when:** all follow-ups are merged and coverage stays ≥ 90%. Met 2026-12-18: line coverage 100%, `engine-android` green.

---

## Phase 1: Spikes (§4.3, §12.1, §12.2)

Throwaway code is fine here. Each spike ends with a short written result appended to spec §1.3.

### Epic 1.1: Hosting spike → Gate G1
Target: `workers-rs` on Workers Free, `tokio-postgres` over Hyperdrive to Neon Free (decision 6). Deploys run from GitHub Actions with `wrangler deploy`.
- [x] Deploy a `workers-rs` Worker with one `tokio-postgres` query through Hyperdrive to Neon.
- [ ] Measure cold start (Worker and Neon scale-to-zero), p95 latency from a phone network, and behavior under concurrent requests. Done from a home network (spec §1.3). The phone network is still open.
- [x] Measure CPU time per request for a `predict()` call plus AES-256-GCM decrypt of a year of fields. It must stay under the 10 ms free limit. Result: 9 to 74 ms, over the limit (spec §1.3).
- [x] Read a Worker secret (the master key path for §8.1).
- [x] Prove the notifier path: Cron Trigger → Queue → consumer Worker, within 10k Queue operations/day.
- [x] Record the free limits actually hit, and what would force a paid plan.
- [x] Prove `sqlx migrate` runs against Neon from CI.

**Done when:** G1 is decided (free `workers-rs` + Neon path, or D1 as the fallback) and recorded with its numbers. Met 2026-12-18: `workers-rs` + Hyperdrive + Neon in `aws-ap-southeast-1` (spec §1.3).

### Epic 1.2: Tauri Android spike → Gate G2
- [ ] Tauri 2 with SvelteKit (`adapter-static`, SSR off) builds an APK in GitHub Actions. The CI-built APK installs and runs on an Android emulator and one physical device (`adb install`). Emulator done. The physical device is still open.
- [x] For each capability, record "works with the official plugin", "needs a custom Kotlin plugin" or "blocked":
  - [x] Biometric prompt (`tauri-plugin-biometric`).
  - [x] Deep links and verified App Links (for partner invites).
  - [x] Scheduled local notifications.
  - [x] Secure storage backed by Android Keystore.
  - [x] FCM token registration and receiving push.
  - [x] `FLAG_SECURE` toggled at runtime.
  - [x] Icon and name switch via `activity-alias`.
- [x] Call `cycle-engine` from a Tauri command and render the result in Svelte. This proves the shared crate runs on device.

**Done when:** G2 is decided: a plugin plan listing each custom native plugin to build. Met 2026-12-18: custom Kotlin plugins for Keystore, FCM, `FLAG_SECURE` and `activity-alias` (spec §1.3).

### Epic 1.3: Encrypted cache spike
- [x] `rusqlite` with bundled SQLCipher cross-compiles for Android in GitHub Actions. Local Windows builds fail: vendored OpenSSL needs a full Perl and GNU `make` (found 2026-12-18). Spike code: `spikes/sqlcipher/`.
- [x] Generate the cache key, store it in Keystore, and open the DB on launch. Done in 2.6 (`KeystorePlugin`).
- [x] Measure the time to open the DB and read one year of data on a device, using the CI-built binary. This feeds the < 1.5 s cold-start target (§11). Result: 4 to 9 ms on the emulator.

**Exit criteria (Phase 1):** G1 and G2 decided and recorded. SQLCipher works on Android. Met 2026-12-18. The open items above move to Phase 2: phone-network latency (2.1), the physical-device run and the Keystore cache key (2.6).

---

## Phase 2: Foundation (§4, §5, §7, §8.1, §8.2)

### Epic 2.1: Monorepo scaffold (§4.1)
- [x] Create `crates/api-types`, `services/api`, `services/notifier` (stub), `apps/mobile` and `infra/` (wrangler config, migrations). Done: `crates/api-types`, `services/api` and `services/notifier` (each with its own `wrangler.toml`, since `worker-build` runs in the crate), `infra/migrations`, and `apps/mobile` (an empty shell with a strict CSP, plus the generated Android project, which the Kotlin plugins in 2.6 extend).
- [x] CI: API integration tests against a Postgres service container, `svelte-check` and lint, and an Android debug build job. Done: the `api` job (migrations, tests, WASM clippy) and the `mobile` job (`svelte-check`, eslint, universal debug APK artifact).
- [x] Generate OpenAPI from `api-types` (§7). Done: `utoipa` schemas on `api-types` (`openapi` feature), `infra/openapi.json` verified in CI.
- [x] Set up staging and prod environments (branches of the Neon project `cyqle` in `aws-ap-southeast-1`, Worker environments), with deploys to staging on merge. Done 2026-12-18: Neon branch `main` is prod and `staging` branches from it. Each env has its own Hyperdrive config (caching off), Worker secrets and `NEON_*_DATABASE_URL` GitHub secret. `STAGING_READY` is on and `cyqle-api-staging` deploys on push to `main`. The prod deploy job lands in 7.4.
- [ ] Measure p95 latency from a phone network against staging (carried from 1.1).

### Epic 2.2: Database baseline (§5)
- [x] Migrations for `users`, `sessions`, `devices` and `audit_log`.
- [x] Row-level security on `user_id` as defense in depth. Policies apply to the `cyqle_app` role. `db::as_user` switches to it and sets `app.user_id` per transaction. Cross-user paths (sign-in lookup, notifier) run as the owner.
- [x] Store dates as `date`, never timestamps. Store the user timezone on `users`.

### Epic 2.3: Field encryption (§8.1)
- [x] Generate a per-user DEK, wrapped by the master key from a Worker secret. Store `dek_wrapped` and `key_version`. The DEK wrap also uses the user id as AAD. Loading the key from the Worker secret lands with auth (2.4).
- [x] AES-256-GCM helper with a random nonce and `user_id + column` as AAD (`services/api/src/crypto.rs`).
- [x] HMAC email lookup column (`email_hash`). Its key is a separate secret that does not rotate with the master key.
- [x] Design the key rotation and background re-wrap job. Implement it in Phase 7. Design: module doc of `crypto.rs`.

**Done when:** round-trip tests pass, a wrong-AAD decrypt fails, and a DB dump shows no plaintext email or health fields.

### Epic 2.4: Auth (§8.2) → needs Gate G3
- [x] G3: choose the transactional email provider (§12.6). Free tier only. Decided 2026-12-19: Brevo free (300 emails/day, HTTP API, single verified sender, no domain). `services/api/src/email.rs`: `EMAIL_MODE = "log"` on staging, `"brevo"` on production with the `BREVO_API_KEY` and `BREVO_SENDER` secrets. Without a domain (no SPF/DKIM), some codes may land in spam.
- [x] `POST /auth/otp/request` and `/verify`: 6 digits, 10-minute expiry, 5 attempts, hashed at rest. Also a 60 s cooldown and 10 codes a day per email. Staging writes codes to the Worker log; production sends them through Brevo.
- [x] `POST /auth/google`. Checks the ID token through Google `tokeninfo` against the web client of GCP project `Cyqle`, then links to the account with the same verified email. APKs are signed with one fixed key (`ANDROID_KEYSTORE_*` secrets) for the Android client's SHA-1.
- [x] JWT access tokens (15 min) and rotating refresh tokens with reuse detection, hashed in the DB. HS256 signed with the `JWT_KEY` secret. Reusing an old refresh token revokes the session.
- [x] `POST /auth/refresh` and `/logout`. Session list and per-device revoke (`GET /me/sessions`, `DELETE /me/sessions/{id}`).
- [x] API conventions: RFC 7807 errors, idempotency keys on writes, ETag/If-Match support, cursor pagination (§7). Idempotency keys and cursor pagination landed with 3.1: `Idempotency-Key` replays the stored reply for 24 h and a reused key with another request is 422 (`services/api/src/write.rs`). `GET /cycles` pages with an opaque `cursor`.
- [x] `GET/PATCH /me` (locale, timezone, units). Timezones are checked against Postgres `pg_timezone_names`.

### Epic 2.5: Edge Worker (§4)
- [x] Routing to the API and rate limiting: per-IP rate limits as Worker bindings (`AUTH_LIMITER` 10/min on `/v1/auth/*`, `API_LIMITER` 300/min elsewhere), checked in the API Worker itself, so there is no separate edge Worker.
- [-] WAF rules. They need a Cloudflare zone, and v1 has no domain (decision 8). Moved to Phase 9.
- [-] Turnstile verification on the OTP endpoints. Moved to Phase 9 (decision 8). The per-IP limits and the per-email cooldown and daily cap (2.4) cover abuse, and the Brevo 300/day quota bounds email cost.

### Epic 2.6: Android app shell (§4.2, §8.3)
- [x] Custom Kotlin plugins from G2: `KeystorePlugin`, and `PrivacyPlugin` for `FLAG_SECURE` (kept across restarts) and the `LauncherDefault`/`LauncherDiscreet` aliases. The discreet icon and the name "Planner" are placeholders for T4.
- [-] FCM token and push. Moved to Phase 9 (decision 8): v1 has no Firebase project. `native::fcm_token` returns `None`, so no push token is collected.
- [ ] Run the CI-built APK on a physical device. Store the SQLCipher cache key in Keystore and open the cache on launch (carried from 1.2 and 1.3). Done: the Keystore-wrapped cache key, which holds the refresh token. Open: the physical device.
- [x] The Rust core owns all HTTP (`reqwest` on rustls), token refresh, and token storage. The access token stays in memory. The refresh token lives in the SQLCipher cache under the Keystore-wrapped key.
- [x] Typed IPC commands. Strict Tauri capabilities and CSP: the webview gets no direct HTTP and no remote code. Each command has its own `allow-*` permission.
- [x] Sign-in screens (OTP and Google).
- [x] Onboarding skeleton: consent, the "not a contraceptive" disclaimer, and life-stage choice (§1.2, §3.12). The life stage stays on device until the API lands (5.1).

### Epic 2.7: Observability baseline (§11)
- [x] Structured logs that never contain health data, plus metrics and tracing. Done: `services/api/src/telemetry.rs` emits single-line JSON logs (`level`, `request_id`, `method`, `route`, `status`, `duration_ms`) and sets `x-request-id`.
- [x] Gate G4: crash reporting choice (self-hosted or a privacy-reviewed vendor's free tier) with PII scrubbing. Decided 2026-12-18: local sanitized crash log (`apps/mobile/src-tauri/src/crash.rs`) with manual share/clear in Privacy settings and zero third-party SDK.

**Exit criteria (Phase 2):** a user signs in on Android against staging, the session survives an app restart, token refresh works, and an encrypted field round-trips in staging.

---

## Phase 3: Core tracking (§3.1, §3.2, §6, §9)

### Epic 3.1: Cycles API
- [x] `cycles` migration. `GET/POST/PATCH/DELETE /cycles`. Migration `20261218000003_tracking`. Rows are soft-deleted and carry `rev` from the global `change_seq` sequence, so 3.5 reads deltas and tombstones with `rev > since`. Writes need If-Match on PATCH and DELETE.
- [x] Validation: no overlapping periods, end ≥ start, no future starts. Backfill allowed. "Future" is judged in the user's timezone. An open period occupies only its start day. Writes lock the user row, so two devices cannot race past the overlap check.

### Epic 3.2: Day logs API
- [x] `day_logs` migration with `flow` and encrypted `data_enc` (symptoms, mood, notes, sex, mucus).
- [x] `GET /logs?from&to`, plus `PUT /logs/{date}` and `DELETE /logs/{date}` with an If-Match `version` check. `If-Match: 0` means "I saw no log for this day". Ranges are capped at 400 days to stay inside the Worker CPU budget.
- [x] Conflict response that the app turns into a user prompt (§5 notes). 409 `DayLogConflict` carries the server's current log (or none).

### Epic 3.3: Symptom catalog (§3.2)
- [x] `symptom_catalog` migration and a seed of 70+ entries across the §3.2 categories, with `i18n` keys. 78 entries; key `symptom.<key>`.
- [x] `GET /catalog/symptoms?version=`. The app caches the catalog and refreshes it by version. Done: API (304 when current) and app SQLCipher cache (`sync::catalog`).
- [x] Custom user tags, stored inside `data_enc` (`DayData.tags`).

### Epic 3.4: Predictions API
- [x] Map DB rows to the engine `Input` and serve `GET /predictions`. `today` is the user's local date. BBT, LH and life stages join the input in 4.1, 4.2 and 5.1. The wire types are the engine's own (`cycle-engine` `openapi` feature).
- [x] Test: for each golden fixture, the API result equals a direct engine call (§6.7). `services/api/tests/tracking.rs` writes each fixture through the API and compares. The postpartum fixture needs life stages, so it joins in 5.1.

### Epic 3.5: Snapshot and offline cache (§9)
- [x] `GET /snapshot?since=` returns a full or delta read, including deletions (tombstones).
- [x] The app pulls on launch and on foreground, writes to the SQLCipher cache, and reads every screen from the cache.
- [x] Offline: logging controls are disabled and a banner shows. Reconnect triggers a refresh.

### Epic 3.6: Core UI (§3.1, §10)
- [x] Onboarding cycle questions (last period start, typical length) create the first period.
- [x] Home: cycle day, phase, next period as a range ("in 3 to 5 days"), and the late state.
- [x] Calendar month view with period, predicted, fertile and ovulation overlays, using color-independent cues.
- [x] Daily log: flow in ≤ 3 taps, symptoms and mood from the catalog, free-text note.
- [x] Dark mode, and ICU message strings from the start.

**Exit criteria (Phase 3):** on Android, a user logs periods and symptoms and sees predictions. In airplane mode the calendar and history are readable. Cold start from cache is measured against < 1.5 s.

---

## Phase 4: Fertility & health (§3.3, §3.4, §3.7, §3.9)

### Epic 4.1: BBT (§3.4)
- [x] `bbt_logs` migration (encrypted temp, time, disturbed). `PUT /bbt/{date}` and range `GET`. Migration `20261218000005_fertility`, `services/api/src/bbt.rs`, synced via `/snapshot` and cached in SQLCipher.
- [x] °C/°F setting stored in `users.units`. The API always stores °C.
- [x] Temperature chart with the cover line and the detected shift (`BbtChart.svelte`, custom inline SVG).

### Epic 4.2: Ovulation and pregnancy tests (§3.4)
- [x] `test_logs` migration. `PUT /tests/{date}` and range `GET`. LH results: negative, positive, peak.
- [x] Pregnancy test results and cervical mucus in the daily log (`FertilityFields.svelte`).

### Epic 4.3: Ovulation and fertile window UI (§3.3, §6.5)
- [x] Show estimated vs confirmed state and the ovulation source (calendar, LH, BBT).
- [x] In irregular mode show "possible fertile days" with no single ovulation date.
- [x] The disclaimer is always visible on the fertile-window UI (`FertileCard.svelte`).
- [x] Manual luteal-length setting (10 to 16) on `users.luteal_length` (`FertilitySettingsSheet.svelte`).

### Epic 4.4: Cycle exclusion (§3.7)
- [x] `PATCH /cycles/{id}` with `excluded` and `exclude_reason`.
- [x] Suggest exclusion for engine-flagged outliers (`auto_flagged`). Offer the "this was real" override (`CycleHistoryList.svelte`).
- [x] Excluded cycles stay in history, marked as excluded.

### Epic 4.5: Insights and charts (§3.9)
- [x] Rule-based insight cards that cite their data ("Your last 6 cycles averaged 29 days").
- [x] Cycle-length history chart, regularity score, flow trends, and symptom frequency by cycle phase (`InsightsScreen.svelte`, `CycleLengthChart.svelte`, `FlowAndSymptomCharts.svelte`).
- [x] Insight copy goes to the clinical review track (T2). Self-reviewed in `docs/review/clinical-t2.md`.

**Exit criteria (Phase 4):** a BBT shift and an LH positive each move the ovulation estimate on device and on the server identically. Exclusion changes predictions. Insights render from real data.

---

## Phase 5: Modes & reminders (§3.5, §3.6, §3.8)

### Epic 5.1: Life-stage modes (§3.6)
- [x] `life_stages` migration. `GET/POST /life-stages` with dated history. Migration `20261218000006_modes`, `services/api/src/life_stages.rs`, synced via `/snapshot` and cached in SQLCipher.
- [x] The mode switch changes the Home layout, the default tracked fields and the insights shown (`LifeStageSheet.svelte`, `HomeScreen.svelte`, `DayLogSheet.svelte`, `InsightsScreen.svelte`).
- [x] TTC: promote the fertile window and test logging on Home. Perimenopause: no fertile-window emphasis by default.

### Epic 5.2: Pregnancy mode (§3.5)
- [x] `pregnancies` migration. `POST /pregnancy` and `PATCH /pregnancy/{id}` (`services/api/src/pregnancy.rs`).
- [x] Due date from LMP or manual entry, plus week-by-week progress (`PregnancyCard.svelte`). Content goes to clinical review (T2).
- [x] Postpartum and ended-pregnancy transitions exclude the affected cycle by default.

### Epic 5.3: Reminders API (§3.8)
- [x] `reminders` migration. `GET/PUT /reminders` (`20261218000007_reminders.sql`, `services/api/src/reminders.rs`, synced via `/snapshot`).
- [x] `POST /devices` stores the encrypted FCM token, platform and the discreet flag (`services/api/src/devices.rs`).
- [x] Reminder types: period approaching, fertile window, ovulation, log BBT, log symptoms, custom daily, birth control, appointment.

### Epic 5.4: Notifier service
- [x] `services/notifier` on the path proven by G1: Cron Trigger → Queue → dispatcher → FCM HTTP v1 (behind log-only fallback until Firebase secrets are configured).
- [x] Compute due reminders with the engine server-side, in each user's timezone (`services/notifier/src/schedule.rs`).
- [x] Use discreet text when enabled. Notification payloads never carry health data.
- [x] Retries, a dead-letter queue (`cyqle-reminders-dlq`), and cleanup of invalid tokens (`devices.invalidated_at`).

### Epic 5.5: Local fallback (§3.8, §9)
- [x] Schedule the next 7 days of predicted events as local notifications from the cache (`commands/reminders.rs`, `NotificationsPlugin.kt`, `ReminderAlarmReceiver.kt`).
- [x] Define a dedupe rule so push and local notifications never fire twice for one event: deterministic 32-bit `notification_id(kind, date)` shared by `api-types`, `notifier`, and Android `ReminderAlarmReceiver.cancelAndNotify`.

### Epic 5.6: Notification consent
- [x] Android 13+ `POST_NOTIFICATIONS` prompt behind an in-app consent screen (`RemindersSheet.svelte`, `NotificationsPlugin.kt`).

**Exit criteria (Phase 5):** reminders arrive by local notification, with no duplicates (push moved to Phase 9 by decision 8; the dedupe rule stays for when it returns). Pregnancy mode pauses predictions, and ending a pregnancy excludes the right cycle.

---

## Phase 6: Sharing, export, privacy (§3.10, §3.11, §3.12)

### Epic 6.1: Partner sharing (§3.11) → needs Gate G5
- [x] G5: do partners need a full account, or is a token-based view enough? (§12.8) Decided 2026-12-18: full account in the mobile app (reuses OTP/Google auth, `cyqle://invite/<token>` deep link, separate lightweight partner view).
- [x] `share_invites` and `share_grants` migrations (`20261218000008_sharing.sql`).
- [x] `POST /shares/invites`: single-use link that expires in 48 h, with only the token hash stored (`services/api/src/sharing.rs`).
- [x] `POST /shares/redeem`, `GET /shares`, `PATCH/DELETE /shares/{id}`, `GET /partner/{owner_id}/summary`.
- [x] Partner onboarding, `edit_periods` / `pregnancy` opt-in scopes, undo history, daily check-ins, and `partner_edits` migration (`20261225000012_partner_activity.sql`, `POST /v1/shares/activity`, `services/api/src/sharing/activity.rs`).
- [x] Enforce scopes server-side. Test that symptoms, notes, BBT, and `birth_date` are never returned (`services/api/src/sharing.rs`, `services/api/tests/sharing.rs`).
- [x] Owner screen: who has access, scope changes, instant revoke, edit undo, check-in acknowledgement. Dedicated partner home with shared month calendar, support tips, check-in reminder, and mutual name/photo couple settings (`SharingSheet.svelte`, `PartnerHome.svelte`, `PartnerView.svelte`, `CoupleCard.svelte`, `PartnerIdentitySheet.svelte`, `SharedMonth.svelte`, `Support.svelte`, `EditHistory.svelte`).
- [x] Android cold and warm invite deep-link handoff skipping personal cycle setup (`MainActivity.kt`, `native.rs`, `+page.svelte`, `scripts/check-partner.mjs`).

### Epic 6.2: Doctor PDF export (§3.9)
- [x] Generate the PDF on device with `printpdf` from the cache: cycle history, averages, symptom summary, BBT chart (`crates/doctor-pdf`, `commands/export.rs`).
- [x] Works offline. Shares through the Android share sheet (`PrivacyPlugin.shareFile`, `InsightsScreen.svelte`).

### Epic 6.3: App lock (§3.10, §8.3)
- [x] PIN and biometric lock with a configurable auto-lock timeout. The PIN never leaves the device (`KeystorePlugin.kt`, `LockScreen.svelte`, `PrivacySheet.svelte`).
- [x] Gate the SQLCipher key behind biometrics when the lock is on (`KeystorePlugin.kt` `CryptoObject` + PBKDF2 PIN wrap).
- [x] Turn on `FLAG_SECURE` when the lock is on (`commands/privacy.rs`).

### Epic 6.4: Discreet mode (§3.10)
- [x] Alternate icon and app name via `activity-alias`, using the plugin from G2 (`PrivacyPlugin.kt`, `PrivacySheet.svelte`).
- [x] Discreet options in onboarding and settings (`Onboarding.svelte`, `PrivacySheet.svelte`).

### Epic 6.5: Data rights (§3.12, §8.4)
- [x] `POST /me/export`: JSON bundle, encrypted in R2 with a short TTL (`20261218000009_data_rights.sql`, `services/api/src/data_rights.rs` behind `ExportObjectStore` with inline fallback when R2 is unbound).
- [x] `DELETE /me`: immediate soft-lock, then a hard-delete job within 30 days (`services/notifier/src/lib.rs` daily cron sweep, tested in `services/api/tests/data_rights.rs`).
- [x] Sessions view and revoke in the UI. Wipe the cache on logout and on deletion (`PrivacySheet.svelte`, `commands/data_rights.rs`).
- [x] Plain-language privacy screen, including the server-held-keys trade-off (§8.1) (`PrivacySheet.svelte`).

**Exit criteria (Phase 6):** a partner sees only the granted scopes, and revoke takes effect on their next request. The PDF exports offline. Account deletion soft-locks at once and the purge job is tested.

---

## Phase 7: Hardening & Android launch (§11, §8.4)

### Epic 7.1: Quality
- [x] Polish the offline cache: stale-data indicators and edge cases from Phase 3 (`cache::LAST_SYNCED_AT`, `OfflineBanner.svelte`).
- [x] Accessibility: TalkBack, dynamic type, color-independent cues, contrast in light and dark modes (`app.css` WCAG AA contrast + focus-not-obscured + dynamic type, localized nav landmarks).
- [x] Localization readiness: ICU coverage and an RTL layout check (`shared/i18n/index.ts` `applyDocumentLocale` / `isRtlLocale`, `scripts/check-i18n.mjs` in CI).
- [x] E2E tests on the Android emulator in CI (`.github/workflows/android-e2e.yml`).

### Epic 7.2: Performance
- [x] Home cold start < 1.5 s on a mid-range device (instrumented via `performance.mark('cyqle:home-ready')` and `am start -W` in `android-e2e.yml`; physical mid-range verification on release APK).
- [x] Load test: API p95 < 300 ms for reads and < 500 ms for writes (`infra/loadtest/loadtest.mjs`).

### Epic 7.3: Security
- [x] Threat-model review and a self-run review against the OWASP MASVS checklist (§11) (`docs/security/threat-model-and-masvs.md`). The paid external review is deferred (decision 6).
- [x] `cargo audit` / `cargo deny`, npm audit and GitHub code scanning in CI (`deny.toml`, `.github/workflows/security.yml`).
- [x] Master-key rotation and DEK re-wrap job, plus a rotation drill (§8.1) (`services/api/src/crypto.rs`, `services/api/src/key_rotation.rs`, `services/notifier/src/lib.rs`, `services/api/tests/key_rotation.rs`).
- [x] Decide whether to add certificate pinning (optional in v1). Decided 2026-12-18: deferred to Phase 9 to avoid bricking sideloaded APKs on cert rotation.

### Epic 7.4: Operations (§11)
- [x] Staged deploys (staging → prod) and migrations through `sqlx migrate` (`.github/workflows/deploy-prod.yml`).
- [x] Daily encrypted backups and a first restore drill (`.github/workflows/backup-db.yml` writing encrypted `pg_dump` to R2 + automated ephemeral Postgres restore drill).
- [x] Alerting on the 99.9% availability target (`.github/workflows/uptime-alert.yml` probing `/v1/health` every 15 min, opening/closing GitHub incident issues + optional webhook).
- [x] Written runbooks for incident response and legal requests (§8.1) (`docs/ops/runbooks.md`).

### Epic 7.5: GitHub Releases (decision 6)
- [x] Release workflow: on a version tag, GitHub Actions builds a signed release APK and attaches it to a GitHub Release (`.github/workflows/release.yml` + `SHA256SUMS.txt`).
- [x] Privacy policy and a web account-deletion page hosted on GitHub Pages (`docs/pages/`, `.github/workflows/pages.yml`).
- [x] Install instructions for sideloading, including the checksum to verify (`docs/install.md`).
- [x] Pre-release (beta) → release tags (tags containing `-` publish as GitHub Pre-releases in `release.yml`).
- [ ] Tag `v1.0.0-beta.1` after the owner signs off T1 and T2 (decided 2026-12-19: self-review, beta first).

**Exit criteria (Phase 7):** all §11 targets are met. Tracks T1 and T2 are signed off. A signed APK is published on GitHub Releases.

---

## Phase 8: iOS (deferred: needs the $99/yr Apple developer account)

Kept for when funding exists (decision 6). Nothing here starts under free-only.

### Epic 8.1: Build infrastructure
- [ ] macOS runner in GitHub Actions. Apple developer account, signing and provisioning.
- [ ] Tauri iOS build running on the simulator.

### Epic 8.2: Platform parity
- [ ] APNs in the notifier, keyed on `devices.platform`.
- [ ] `POST /auth/apple` (Sign in with Apple), and fill `users.apple_sub`.
- [ ] Keychain secure storage and Face ID / Touch ID lock.
- [ ] Universal links for partner invites.
- [ ] Alternate app icons (custom Swift plugin) and app-switcher snapshot blur.
- [ ] Local notifications and the 7-day fallback.

### Epic 8.3: QA
- [ ] E2E tests on the iOS simulator. VoiceOver and Dynamic Type passes.

### Epic 8.4: App Store release
- [ ] Privacy nutrition labels and health-data review notes.
- [ ] In-app account deletion (already built in 6.5).
- [ ] TestFlight → App Store.

**Exit criteria (Phase 8):** feature parity with Android, and the app is live on the App Store.

---

## Phase 9: Post-v1 backlog

- Apple Health and Health Connect integration (v1.1, §1.2).
- Offline write queue, if user feedback asks for it (§9).
- Client-side E2EE (v2). It would disable server-side predictions and reminders (§8.1).
- Magic-link sign-in, if v1 ships OTP only.
- Certificate pinning, if it was deferred in 7.3.
- FCM server push (needs a free Firebase project), and the notifier's FCM path switched on (decision 8).
- A domain: WAF rules, Turnstile on the OTP endpoints, and SPF/DKIM for sign-in email (decision 8).
- Paid items deferred by decision 6, once funded: Play Store release ($25 once, with the Health apps declaration and Data safety form), iOS (Phase 8), external security review, legal review, and a clinician review of T2.

---

## Cross-cutting tracks

| Track | Scope | Start | Must finish before |
|---|---|---|---|
| T1 Legal & privacy | Privacy policy from templates, disclaimers, the server-held-keys trade-off (§12.3), GDPR/CCPA rights, US state health-privacy laws (§8.4). Self-reviewed in `docs/review/legal-t1.md`; paid legal review deferred (decision 6) | Phase 2 | Phase 7 launch |
| T2 Clinical review | Engine thresholds (§12.5), clinician-prompt wording, insight copy, pregnancy week-by-week content. Self-reviewed in `docs/review/clinical-t2.md`; a clinician review stays in Phase 9 | Phase 3 | Phase 7 launch |
| T3 Funding | Free-tier headroom from the G1 numbers: which limit is hit first and at how many users, and what the first paid step costs (§12.4) | After G1 | Phase 7 launch |
| T4 Design | Screens from §10, design system, inclusive non-gendered copy, discreet-mode visuals | Phase 2 | Each phase's UI epics |
| T5 Security | Threat model at Phase 2, review of each new trust boundary (auth, sharing, export), self-run MASVS review in Phase 7 | Phase 2 | Phase 7 launch |

## Decision gates

| Gate | Decision | Decide in | Blocks |
|---|---|---|---|
| G1 | Hosting path on the free tier: `workers-rs` + Hyperdrive + Neon, or D1 as the fallback (§4.3, decision 6). Decided 2026-12-18: `workers-rs` + Neon `aws-ap-southeast-1` | Phase 1 | All API work beyond auth, notifier design |
| G2 | Android plugin plan: which capabilities need custom Kotlin plugins (§12.2). Decided 2026-12-18: 4 custom plugins, built in 2.6 | Phase 1 | Phase 2 app shell, 5.3, 6.3, 6.4 |
| G3 | Transactional email provider (§12.6). Decided 2026-12-19: Brevo free | Phase 2 | Epic 2.4 OTP |
| G4 | Crash reporting: self-hosted or vendor (§11). Decided 2026-12-18: local sanitized crash log + manual share/export (zero third-party SDK) | Phase 2 | Phase 7 |
| G5 | Partner accounts: full account or token view (§12.8). Decided 2026-12-18: full account in the mobile app | Start of Phase 6 | Epic 6.1 |
| – | Life-stage history in the engine (Epic 0.3): decided, dated `Input.stages` | Before Phase 5 | Epic 5.1 |
| – | Clinical sign-off on thresholds (T2). Self-review drafted 2026-12-19; owner sign-off pending | Before Phase 7 | Launch |

## Spec traceability

| Spec section | Phase / epic |
|---|---|
| §3.1 Cycle & period logging | 3.1, 3.6 |
| §3.2 Symptoms, mood & notes | 3.2, 3.3, 3.6 |
| §3.3 Ovulation & fertile window | 0.2, 4.3 |
| §3.4 BBT & ovulation tests | 4.1, 4.2 |
| §3.5 Pregnancy mode | 5.2 |
| §3.6 Life-stage modes | 0.3, 5.1 |
| §3.7 Cycle exclusion | 0.2, 4.4 |
| §3.8 Reminders & push | 5.3, 5.4, 5.5, 8.2 |
| §3.9 Insights & doctor export | 0.3, 4.5, 6.2 |
| §3.10 Discreet mode | 5.4, 6.3, 6.4, 8.2 |
| §3.11 Partner sharing | 6.1, 8.2 |
| §3.12 Account & privacy controls | 2.6, 6.5 |
| §4 Architecture | 1.1, 1.2, 2.1, 2.5, 2.6 |
| §5 Data model | 2.2, 3.1 to 3.3, 4.1, 4.2, 5.1 to 5.3, 6.1 |
| §6 Prediction engine | 0.2, 0.3, 3.4 |
| §7 API | 2.4, 3.x, 4.x, 5.x, 6.x |
| §8 Security & privacy | 2.3, 2.4, 2.6, 6.3, 6.5, 7.3, T1, T5 |
| §9 Offline | 3.5, 5.5, 7.1 |
| §10 UX & design | 3.6, 7.1, T4 |
| §11 Non-functional | 0.1, 2.7, 7.2, 7.4 |
| §12 Risks | G1 to G5, T1 to T3 |
