# Period Tracker: Roadmap (v1)

Source: `spec.md` v0.1 with the decisions locked on 2026-12-17 (§1.3). Updated: 2026-12-18.

This roadmap gives order and dependencies only. It has no dates or durations. References like (§6.2) point to `spec.md`.

## How to read this

- Phases run in order. A phase starts when the exit criteria of the phases it depends on are met.
- Cross-cutting tracks (legal, clinical, design, security, funding) run alongside the phases. Each track has a deadline phase.
- Each epic lists its tasks as a checklist and ends with **Done when**: the acceptance criteria.
- `[x]` is done, `[ ]` is open. **Gate Gn** is a decision that blocks later work (see "Decision gates").

## Changes from the spec's milestone plan (§13)

1. **Engine first.** The `cycle-engine` slice is built and tested (§1.3, "First build slice").
2. **Spikes after the engine, before any API code.** The Cloudflare gate blocks the API beyond auth (§12.1).
3. **Android first.** Phases 1 to 7 target Android only. iOS-only work moves to Phase 8: APNs, Sign in with Apple, Keychain, alternate icons, snapshot blur, TestFlight and App Store.
4. **Sign in with Apple moves to Phase 8.** The Android launch does not need it. App Store review requires it on iOS when Google sign-in is offered.
5. **Android ships before iOS.** Phase 7 ends with a Play Store production release.

## Phase overview

| # | Phase | Goal | Depends on | Status |
|---|---|---|---|---|
| 0 | Engine slice | Monorepo, CI and `cycle-engine` v1 (§6) | – | Done |
| 1 | Spikes | Prove the hosting path and the Android plugins | 0 | Not started |
| 2 | Foundation | API skeleton, auth, field encryption, Android app shell | 1 (G1, G2) | Not started |
| 3 | Core tracking | Periods, day logs, catalog, predictions, offline cache, Home and Calendar | 2 | Not started |
| 4 | Fertility & health | BBT, LH tests, cycle exclusion, insights and charts | 3 | Not started |
| 5 | Modes & reminders | Life stages, pregnancy, push and local notifications | 3 | Not started |
| 6 | Sharing, export, privacy | Partner view, PDF export, app lock, discreet mode, data rights | 4, 5 | Not started |
| 7 | Hardening & Android launch | Performance, accessibility, security, ops, Play Store | 6 | Not started |
| 8 | iOS | Platform parity and App Store release | 7 (build infra can start after 2) | Not started |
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
  P7 --> P8[8 iOS]
  P2 -.build infra.-> P8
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
- [ ] Deploy Axum with one sqlx query to Cloudflare Containers behind a Worker, connected to Neon through Hyperdrive.
- [ ] Measure cold start, p95 latency from a phone network, and connection pooling under concurrent requests.
- [ ] Read a secret from the Secrets Store inside the container (the master key path for §8.1).
- [ ] Prove the notifier path: Cron Trigger → Queue → consumer that can reach the container or run its own code.
- [ ] Record current limits and pricing for Containers, Hyperdrive and Neon.
- [ ] Prove `sqlx migrate` runs against Neon from CI.

**Done when:** G1 is decided (preferred path, the `workers-rs` fallback, or D1) and recorded with its numbers.

### Epic 1.2: Tauri Android spike → Gate G2
- [ ] Tauri 2 with SvelteKit (`adapter-static`, SSR off) builds and runs on an Android emulator and one physical device.
- [ ] For each capability, record "works with the official plugin", "needs a custom Kotlin plugin" or "blocked":
  - [ ] Biometric prompt (`tauri-plugin-biometric`).
  - [ ] Deep links and verified App Links (for partner invites).
  - [ ] Scheduled local notifications.
  - [ ] Secure storage backed by Android Keystore.
  - [ ] FCM token registration and receiving push.
  - [ ] `FLAG_SECURE` toggled at runtime.
  - [ ] Icon and name switch via `activity-alias`.
- [ ] Call `cycle-engine` from a Tauri command and render the result in Svelte. This proves the shared crate runs on device.

**Done when:** G2 is decided: a plugin plan listing each custom native plugin to build.

### Epic 1.3: Encrypted cache spike
- [ ] `rusqlite` with bundled SQLCipher cross-compiles for Android.
- [ ] Generate the cache key, store it in Keystore, and open the DB on launch.
- [ ] Measure the time to open the DB and read one year of data. This feeds the < 1.5 s cold-start target (§11).

**Exit criteria (Phase 1):** G1 and G2 decided and recorded. SQLCipher works on Android.

---

## Phase 2: Foundation (§4, §5, §7, §8.1, §8.2)

### Epic 2.1: Monorepo scaffold (§4.1)
- [ ] Create `crates/api-types`, `services/api`, `services/notifier` (stub), `apps/mobile` and `infra/` (wrangler config, migrations).
- [ ] CI: API integration tests against a Postgres service container, `svelte-check` and lint, and an Android debug build job.
- [ ] Generate OpenAPI from `api-types` (§7).
- [ ] Set up staging and prod environments (Neon branches, Worker environments), with deploys to staging on merge.

### Epic 2.2: Database baseline (§5)
- [ ] Migrations for `users`, `sessions`, `devices` and `audit_log`.
- [ ] Row-level security on `user_id` as defense in depth.
- [ ] Store dates as `date`, never timestamps. Store the user timezone on `users`.

### Epic 2.3: Field encryption (§8.1)
- [ ] Generate a per-user DEK, wrapped by the master key from the Secrets Store. Store `dek_wrapped` and `key_version`.
- [ ] AES-256-GCM helper with a random nonce and `user_id + column` as AAD.
- [ ] HMAC email lookup column (`email_hash`).
- [ ] Design the key rotation and background re-wrap job. Implement it in Phase 7.

**Done when:** round-trip tests pass, a wrong-AAD decrypt fails, and a DB dump shows no plaintext email or health fields.

### Epic 2.4: Auth (§8.2) → needs Gate G3
- [ ] G3: choose the transactional email provider (§12.6).
- [ ] `POST /auth/otp/request` and `/verify`: 6 digits, 10-minute expiry, 5 attempts, hashed at rest.
- [ ] `POST /auth/google`.
- [ ] JWT access tokens (15 min) and rotating refresh tokens with reuse detection, hashed in the DB.
- [ ] `POST /auth/refresh` and `/logout`. Session list and per-device revoke.
- [ ] API conventions: RFC 7807 errors, idempotency keys on writes, ETag/If-Match support, cursor pagination (§7).
- [ ] `GET/PATCH /me` (locale, timezone, units).

### Epic 2.5: Edge Worker (§4)
- [ ] Routing to the API, WAF rules and rate limiting.
- [ ] Turnstile verification on the OTP endpoints.

### Epic 2.6: Android app shell (§4.2, §8.3)
- [ ] The Rust core owns all HTTP (`reqwest`), token refresh, and token storage in Keystore.
- [ ] Typed IPC commands. Strict Tauri capabilities and CSP: the webview gets no direct HTTP and no remote code.
- [ ] Sign-in screens (OTP and Google).
- [ ] Onboarding skeleton: consent, the "not a contraceptive" disclaimer, and life-stage choice (§1.2, §3.12).

### Epic 2.7: Observability baseline (§11)
- [ ] Structured logs that never contain health data, plus metrics and tracing.
- [ ] Gate G4: crash reporting choice (self-hosted or a privacy-reviewed vendor) with PII scrubbing.

**Exit criteria (Phase 2):** a user signs in on Android against staging, the session survives an app restart, token refresh works, and an encrypted field round-trips in staging.

---

## Phase 3: Core tracking (§3.1, §3.2, §6, §9)

### Epic 3.1: Cycles API
- [ ] `cycles` migration. `GET/POST/PATCH/DELETE /cycles`.
- [ ] Validation: no overlapping periods, end ≥ start, no future starts. Backfill allowed.

### Epic 3.2: Day logs API
- [ ] `day_logs` migration with `flow` and encrypted `data_enc` (symptoms, mood, notes, sex, mucus).
- [ ] `GET /logs?from&to`, plus `PUT /logs/{date}` and `DELETE /logs/{date}` with an If-Match `version` check.
- [ ] Conflict response that the app turns into a user prompt (§5 notes).

### Epic 3.3: Symptom catalog (§3.2)
- [ ] `symptom_catalog` migration and a seed of 70+ entries across the §3.2 categories, with `i18n` keys.
- [ ] `GET /catalog/symptoms?version=`. The app caches the catalog and refreshes it by version.
- [ ] Custom user tags, stored inside `data_enc`.

### Epic 3.4: Predictions API
- [ ] Map DB rows to the engine `Input` and serve `GET /predictions`.
- [ ] Test: for each golden fixture, the API result equals a direct engine call (§6.7).

### Epic 3.5: Snapshot and offline cache (§9)
- [ ] `GET /snapshot?since=` returns a full or delta read, including deletions (tombstones).
- [ ] The app pulls on launch and on foreground, writes to the SQLCipher cache, and reads every screen from the cache.
- [ ] Offline: logging controls are disabled and a banner shows. Reconnect triggers a refresh.

### Epic 3.6: Core UI (§3.1, §10)
- [ ] Onboarding cycle questions (last period start, typical length) create the first period.
- [ ] Home: cycle day, phase, next period as a range ("in 3 to 5 days"), and the late state.
- [ ] Calendar month view with period, predicted, fertile and ovulation overlays, using color-independent cues.
- [ ] Daily log: flow in ≤ 3 taps, symptoms and mood from the catalog, free-text note.
- [ ] Dark mode, and ICU message strings from the start.

**Exit criteria (Phase 3):** on Android, a user logs periods and symptoms and sees predictions. In airplane mode the calendar and history are readable. Cold start from cache is measured against < 1.5 s.

---

## Phase 4: Fertility & health (§3.3, §3.4, §3.7, §3.9)

### Epic 4.1: BBT (§3.4)
- [ ] `bbt_logs` migration (encrypted temp, time, disturbed). `PUT /bbt/{date}` and range `GET`.
- [ ] °C/°F setting stored in `users.units`. The API always stores °C.
- [ ] Temperature chart with the cover line and the detected shift.

### Epic 4.2: Ovulation and pregnancy tests (§3.4)
- [ ] `test_logs` migration. `PUT /tests/{date}` and range `GET`. LH results: negative, positive, peak.
- [ ] Pregnancy test results and cervical mucus in the daily log.

### Epic 4.3: Ovulation and fertile window UI (§3.3, §6.5)
- [ ] Show estimated vs confirmed state and the ovulation source (calendar, LH, BBT).
- [ ] In irregular mode show "possible fertile days" with no single ovulation date.
- [ ] The disclaimer is always visible on the fertile-window UI.
- [ ] Manual luteal-length setting (10 to 16).

### Epic 4.4: Cycle exclusion (§3.7)
- [ ] `PATCH /cycles/{id}` with `excluded` and `exclude_reason`.
- [ ] Suggest exclusion for engine-flagged outliers (`auto_flagged`). Offer the "this was real" override.
- [ ] Excluded cycles stay in history, marked as excluded.

### Epic 4.5: Insights and charts (§3.9)
- [ ] Rule-based insight cards that cite their data ("Your last 6 cycles averaged 29 days").
- [ ] Cycle-length history chart, regularity score, flow trends, and symptom frequency by cycle phase.
- [ ] Insight copy goes to the clinical review track (T2).

**Exit criteria (Phase 4):** a BBT shift and an LH positive each move the ovulation estimate on device and on the server identically. Exclusion changes predictions. Insights render from real data.

---

## Phase 5: Modes & reminders (§3.5, §3.6, §3.8)

### Epic 5.1: Life-stage modes (§3.6)
- [ ] `life_stages` migration. `GET/POST /life-stages` with dated history.
- [ ] The mode switch changes the Home layout, the default tracked fields and the insights shown.
- [ ] TTC: promote the fertile window and test logging on Home. Perimenopause: no fertile-window emphasis by default.

### Epic 5.2: Pregnancy mode (§3.5)
- [ ] `pregnancies` migration. `POST /pregnancy` and `PATCH /pregnancy/{id}`.
- [ ] Due date from LMP or manual entry, plus week-by-week progress. Content goes to clinical review.
- [ ] Postpartum and ended-pregnancy transitions exclude the affected cycle by default.

### Epic 5.3: Reminders API (§3.8)
- [ ] `reminders` migration. `GET/PUT /reminders`.
- [ ] `POST /devices` stores the encrypted FCM token, platform and the discreet flag.
- [ ] Reminder types: period approaching, fertile window, ovulation, log BBT, log symptoms, custom daily, birth control, appointment.

### Epic 5.4: Notifier service
- [ ] `services/notifier` on the path proven by G1: Cron Trigger → Queue → dispatcher → FCM HTTP v1.
- [ ] Compute due reminders with the engine server-side, in each user's timezone.
- [ ] Use discreet text when enabled. Notification payloads never carry health data.
- [ ] Retries, a dead-letter queue, and cleanup of invalid tokens.

### Epic 5.5: Local fallback (§3.8, §9)
- [ ] Schedule the next 7 days of predicted events as local notifications from the cache.
- [ ] Define a dedupe rule so push and local notifications never fire twice for one event.

### Epic 5.6: Notification consent
- [ ] Android 13+ `POST_NOTIFICATIONS` prompt behind an in-app consent screen.

**Exit criteria (Phase 5):** reminders arrive by push when online and by local notification when offline, with no duplicates. Pregnancy mode pauses predictions, and ending a pregnancy excludes the right cycle.

---

## Phase 6: Sharing, export, privacy (§3.10, §3.11, §3.12)

### Epic 6.1: Partner sharing (§3.11) → needs Gate G5
- [ ] G5: do partners need a full account, or is a token-based view enough? (§12.8)
- [ ] `share_invites` and `share_grants` migrations.
- [ ] `POST /shares/invites`: single-use link that expires in 48 h, with only the token hash stored.
- [ ] `POST /shares/redeem`, `GET /shares`, `PATCH/DELETE /shares/{id}`, `GET /partner/{owner_id}/summary`.
- [ ] Enforce scopes server-side. Test that symptoms, notes and BBT are never returned.
- [ ] Owner screen: who has access, scope changes, instant revoke. A separate lightweight partner screen.

### Epic 6.2: Doctor PDF export (§3.9)
- [ ] Generate the PDF on device with `printpdf` from the cache: cycle history, averages, symptom summary, BBT chart.
- [ ] Works offline. Shares through the Android share sheet.

### Epic 6.3: App lock (§3.10, §8.3)
- [ ] PIN and biometric lock with a configurable auto-lock timeout. The PIN never leaves the device.
- [ ] Gate the SQLCipher key behind biometrics when the lock is on.
- [ ] Turn on `FLAG_SECURE` when the lock is on.

### Epic 6.4: Discreet mode (§3.10)
- [ ] Alternate icon and app name via `activity-alias`, using the plugin from G2.
- [ ] Discreet options in onboarding and settings.

### Epic 6.5: Data rights (§3.12, §8.4)
- [ ] `POST /me/export`: JSON bundle, encrypted in R2 with a short TTL.
- [ ] `DELETE /me`: immediate soft-lock, then a hard-delete job within 30 days and backup purge within the stated window.
- [ ] Sessions view and revoke in the UI. Wipe the cache on logout and on deletion.
- [ ] Plain-language privacy screen, including the server-held-keys trade-off (§8.1).

**Exit criteria (Phase 6):** a partner sees only the granted scopes, and revoke takes effect on their next request. The PDF exports offline. Account deletion soft-locks at once and the purge job is tested.

---

## Phase 7: Hardening & Android launch (§11, §8.4)

### Epic 7.1: Quality
- [ ] Polish the offline cache: stale-data indicators and edge cases from Phase 3.
- [ ] Accessibility: TalkBack, dynamic type, color-independent cues, contrast in light and dark modes.
- [ ] Localization readiness: ICU coverage and an RTL layout check.
- [ ] E2E tests on the Android emulator in CI.

### Epic 7.2: Performance
- [ ] Home cold start < 1.5 s on a mid-range device.
- [ ] Load test: API p95 < 300 ms for reads and < 500 ms for writes.

### Epic 7.3: Security
- [ ] Threat-model review and an external security review (§11).
- [ ] `cargo audit` / `cargo deny` and npm audit in CI.
- [ ] Master-key rotation and DEK re-wrap job, plus a rotation drill (§8.1).
- [ ] Decide whether to add certificate pinning (optional in v1).

### Epic 7.4: Operations (§11)
- [ ] Staged deploys (staging → prod) and migrations through `sqlx migrate`.
- [ ] Daily encrypted PITR backups and a first restore drill.
- [ ] Alerting on the 99.9% availability target.
- [ ] Written runbooks for incident response and legal requests (§8.1).

### Epic 7.5: Play Store release (§12.7)
- [ ] Health apps declaration and the Data safety form.
- [ ] Web-accessible account deletion link (a Play requirement), and the privacy policy hosted.
- [ ] Internal → closed → production tracks. Check the closed-testing rules that apply to the developer account.

**Exit criteria (Phase 7):** all §11 targets are met. Tracks T1 and T2 are signed off. The app is live on the Play Store.

---

## Phase 8: iOS

### Epic 8.1: Build infrastructure (can start any time after Phase 2)
- [ ] macOS CI runner or a Mac. Apple developer account, signing and provisioning.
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

---

## Cross-cutting tracks

| Track | Scope | Start | Must finish before |
|---|---|---|---|
| T1 Legal & privacy | Privacy policy, disclaimers, the server-held-keys trade-off (§12.3), GDPR/CCPA rights, US state health-privacy laws, Play and App Store health-data policies (§8.4, §12.7) | Phase 2 | Phase 7 launch |
| T2 Clinical review | Engine thresholds (§12.5), clinician-prompt wording, insight copy, pregnancy week-by-week content | Phase 3 | Phase 7 launch |
| T3 Funding | Cost model from the G1 numbers: Containers, Neon, email, backups, legal review (§12.4) | After G1 | Phase 7 launch |
| T4 Design | Screens from §10, design system, inclusive non-gendered copy, discreet-mode visuals | Phase 2 | Each phase's UI epics |
| T5 Security | Threat model at Phase 2, review of each new trust boundary (auth, sharing, export), external review in Phase 7 | Phase 2 | Phase 7 launch |

## Decision gates

| Gate | Decision | Decide in | Blocks |
|---|---|---|---|
| G1 | Hosting path: Containers + Hyperdrive, `workers-rs`, or D1 (§4.3) | Phase 1 | All API work beyond auth, notifier design |
| G2 | Android plugin plan: which capabilities need custom Kotlin plugins (§12.2) | Phase 1 | Phase 2 app shell, 5.3, 6.3, 6.4 |
| G3 | Transactional email provider (§12.6) | Phase 2 | Epic 2.4 OTP |
| G4 | Crash reporting: self-hosted or vendor (§11) | Phase 2 | Phase 7 |
| G5 | Partner accounts: full account or token view (§12.8) | Start of Phase 6 | Epic 6.1 |
| – | Life-stage history in the engine (Epic 0.3): decided, dated `Input.stages` | Before Phase 5 | Epic 5.1 |
| – | Clinical sign-off on thresholds (T2) | Before Phase 7 | Launch |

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
