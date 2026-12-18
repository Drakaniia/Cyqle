# Cyqle Operations Runbooks

Updated: 2026-12-18 (Roadmap Epic 7.4, Track T3, spec §8.1 & §11).

## 1. Incident Response (Availability & Errors)

**Trigger:** `.github/workflows/uptime-alert.yml` opens an `availability` issue, or Cloudflare Worker logs show 5xx spikes.

1. **Triage (first 5 minutes):**
   - Check Cloudflare Workers dashboard (`cyqle-api` logs; filter `level: "error"`). Logs are structured JSON with `request_id`, `route`, `status`, `duration_ms` and contain no health data.
   - Check Neon console (`cyqle` project, `main` branch) for compute quota (100 CU-hours/month free cap) or connection saturation.
   - Check Hyperdrive status and Worker rate-limiter bindings.
2. **Mitigate:**
   - **Bad deploy:** Roll back Worker via `wrangler rollback --env production` in `services/api`. Never run destructive down-migrations on prod without a fresh backup.
   - **Neon scale-to-zero / transient 503:** Verify `/v1/health` recovers on retry; if Neon free CU-hours are exhausted, upgrade Neon compute tier (see §5).
   - **Abuse / traffic spike:** Tighten `AUTH_LIMITER` / `API_LIMITER` in `services/api/wrangler.toml` and redeploy.
3. **Post-incident:** Record root cause, duration, and follow-up action in the incident issue before closing.

## 2. Master-Key Rotation Drill (Spec §8.1, Epic 7.3)

Field ciphertexts do not change during rotation—only `users.dek_wrapped` is re-wrapped under the new master key.

1. Generate a new 32-byte key: `openssl rand -base64 32`.
2. Copy the current `MASTER_KEY` into `MASTER_KEY_PREV` on both `cyqle-api` and `cyqle-notifier` (`wrangler secret put MASTER_KEY_PREV --env production`).
3. Set `KEY_VERSION_PREV` to the old version (e.g., `1`) and `KEY_VERSION` to the next version (e.g., `2`) in both `wrangler.toml` files, then update `MASTER_KEY` to the new key.
4. Deploy `cyqle-api` and `cyqle-notifier`. The notifier cron (`*/15 * * * *`) runs `api::key_rotation::rewrap_stale_deks` (100 users per tick).
5. Verify completion in Neon: `select count(*) from users where key_version != 2;` returns `0`.
6. Remove `MASTER_KEY_PREV` (`wrangler secret delete MASTER_KEY_PREV --env production`) and `KEY_VERSION_PREV`, then redeploy.

## 3. Backup & Restore Drill (Epic 7.4)

- Daily encrypted dumps run via `.github/workflows/backup-db.yml` and land in R2 bucket `cyqle-backups/db/cyqle-prod-YYYY-MM-DD.dump.enc` (AES-256-CBC + PBKDF2-SHA256, 200k iterations).
- **Automated drill:** Trigger `backup-db.yml` via `workflow_dispatch` with `restore_drill: true`. It decrypts the dump and restores it into an ephemeral Postgres 17 container.
- **Emergency restore to a new Neon branch:**
  1. Create a fresh Neon branch from an empty state.
  2. Download the target `.dump.enc` from R2 (`wrangler r2 object get ...`).
  3. Decrypt with `openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass env:BACKUP_KEY -in dump.enc -out dump.plain`.
  4. Restore with `pg_restore --dbname="$NEW_BRANCH_URL" --no-owner --no-privileges dump.plain`.
  5. Shred `dump.plain`, point Hyperdrive at the new branch, and verify `/v1/health`.

## 4. Legal & Law-Enforcement Requests (Spec §8.1)

Because Cyqle uses server-held encryption keys (disclosed to users in-app and in the privacy policy), a compromised server or valid legal order could expose stored data.

1. **Verify authority & scope:** Require valid, binding legal process (subpoena, court order, or warrant) issued by a competent jurisdiction. Reject informal or overbroad requests.
2. **Data minimization:** Export only the specific user and date range compelled by the order—never bulk database dumps.
3. **Deleted accounts:** Accounts soft-deleted via `DELETE /v1/me` are hard-deleted within 30 days by the notifier purge job and cannot be recovered once purged (except within encrypted disaster-recovery backups until they age out).
4. **User notice:** Notify the affected user prior to disclosure unless legally prohibited by a valid non-disclosure order.
5. **Log the request:** Record receipt date, legal basis, and response in a private compliance log (no health data).

## 5. Free-Tier Headroom & Upgrade Triggers (Track T3)

| Service | Free Limit | First Bottleneck Estimate | First Paid Upgrade |
|---|---|---|---|
| **Cloudflare Workers** | 100k req/day, 10 ms CPU/req | ~2,000–3,000 DAU (or CPU spikes on large `/snapshot` decrypts) | Workers Paid ($5/mo, 30 s CPU, 10M req/mo) |
| **Cloudflare Queues** | 10k ops/day | ~3,000 users with daily reminders | Included in Workers Paid ($5/mo) |
| **Neon Postgres** | 100 CU-h/mo, 1 GB storage | ~1,500–2,500 active users (continuous wakeups from 15-min notifier cron) | Neon Launch (~$19/mo) |
| **Cloudflare R2** | 10 GB storage, 1M Class A ops | Well above 10k users for exports + daily backups | Pay-as-you-go ($0.015/GB-mo) |
