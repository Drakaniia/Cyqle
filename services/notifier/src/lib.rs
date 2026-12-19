//! Reminder dispatcher (spec §3.8, Epic 5.4).
//!
//! Cron Trigger (`scheduled`) computes due reminders in each user's timezone using `cycle-engine`
//! and enqueues them onto `REMINDER_QUEUE`. The Queue consumer (`queue`) decrypts each user's
//! device push token and dispatches via FCM HTTP v1 (or log-only fallback until Firebase is
//! configured), invalidating unregistered tokens and retrying transient errors into the DLQ.

pub mod fcm;
pub mod schedule;

#[cfg(target_arch = "wasm32")]
mod worker_entry {
    use crate::fcm::{PushMessage, PushOutcome, QueueMessage, classify_fcm_response, fcm_v1_body};
    use crate::schedule::{due_events, render_copy};
    use api::crypto::ServerKeys;
    use api_types::{Reminder, ReminderSchedule, ReminderType};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use chrono::NaiveDate;
    use cycle_engine::predict;
    use tokio_postgres::types::Type;
    use tokio_postgres::{Client, NoTls};
    use uuid::Uuid;
    use worker::{
        Env, Fetch, Headers, Hyperdrive, MessageBatch, MessageExt, Method, Request, RequestInit,
        ScheduleContext, ScheduledEvent, Socket, console_error, console_log,
    };

    const WINDOW_MINUTES: u32 = 15;
    const TOKEN_COLUMN: &str = "devices.push_token";

    #[worker::event(scheduled)]
    async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
        if let Err(e) = run_tick(&env).await {
            console_error!("notifier tick {} failed: {e}", event.cron());
        }
    }

    #[worker::event(queue)]
    async fn queue(
        batch: MessageBatch<QueueMessage>,
        env: Env,
        _ctx: worker::Context,
    ) -> worker::Result<()> {
        let mut client = match connect(&env).await {
            Ok(c) => c,
            Err(e) => {
                console_error!("notifier queue db connect failed: {e}");
                batch.retry_all();
                return Ok(());
            }
        };
        let keys = match keys(&env) {
            Ok(k) => k,
            Err(e) => {
                console_error!("notifier keys failed: {e}");
                batch.retry_all();
                return Ok(());
            }
        };
        let fcm_cfg = fcm_config(&env);

        for msg in batch.messages()? {
            let body = msg.body();
            match dispatch_one(&mut client, &keys, fcm_cfg.as_ref(), body).await {
                Ok(()) => msg.ack(),
                Err(e) => {
                    console_error!("notifier dispatch retry: {e}");
                    msg.retry();
                }
            }
        }
        Ok(())
    }

    async fn run_tick(env: &Env) -> Result<(), String> {
        let mut client = connect(env).await?;
        let keys = keys(env)?;
        let queue = env
            .queue("REMINDER_QUEUE")
            .map_err(|e| format!("queue binding: {e}"))?;

        // Daily account-deletion purge sweep (Epic 6.5, spec §8.4): hard-deletes accounts
        // soft-locked for >= 30 days and clears expired export_bundles metadata.
        match api::data_rights::purge_deleted_accounts(
            &client,
            api::data_rights::PURGE_RETENTION_DAYS,
        )
        .await
        {
            Ok(0) => {}
            Ok(n) => console_log!("purged {n} soft-deleted accounts"),
            Err(e) => console_error!("account purge sweep failed: {e:?}"),
        }

        // Master-key rotation DEK re-wrap sweep (Epic 7.3, spec §8.1): when MASTER_KEY_PREV is
        // configured, re-wrap a batch of users per tick onto the current master key.
        if keys.has_previous() {
            match api::key_rotation::rewrap_stale_deks(&client, &keys, 100).await {
                Ok(r) => {
                    if r.rotated > 0 {
                        console_log!(
                            "rewrapped {} user DEKs to key_version={}",
                            r.rotated,
                            keys.version()
                        );
                    }
                    if r.skipped > 0 {
                        console_error!(
                            "DEK re-wrap skipped {} users no loaded key can unwrap",
                            r.skipped
                        );
                    }
                }
                Err(e) => console_error!("DEK re-wrap sweep failed: {e:?}"),
            }
        }

        // Owner role bypasses RLS so the cron tick scans users with active reminders.
        let users = client
            .query_typed(
                "select distinct u.id, \
                 (now() at time zone u.timezone)::date, \
                 extract(hour from (now() at time zone u.timezone))::int, \
                 extract(minute from (now() at time zone u.timezone))::int \
                 from users u \
                 join reminders r on r.user_id = u.id \
                 where u.deleted_at is null and r.enabled = true and r.deleted_at is null",
                &[],
            )
            .await
            .map_err(|e| format!("list reminder users: {e}"))?;

        let mut enqueued = 0usize;
        for row in users {
            let user_id: Uuid = row.get(0);
            let local_date: NaiveDate = row.get(1);
            let hour = u32::try_from(row.get::<_, i32>(2)).unwrap_or(0);
            let minute = u32::try_from(row.get::<_, i32>(3)).unwrap_or(0);

            let tx = api::db::as_user(&mut client, user_id)
                .await
                .map_err(|e| format!("as_user: {e:?}"))?;
            let (dek, _) = api::write::read_context(&tx, &keys, user_id)
                .await
                .map_err(|e| format!("read_context: {e:?}"))?;
            let input = api::predictions::input(&tx, &dek, user_id)
                .await
                .map_err(|e| format!("predictions input: {e:?}"))?;
            let rem_rows = tx
                .query_typed(
                    "select id, reminder_type, schedule::text, enabled, discreet_text, version \
                     from reminders where user_id = $1 and enabled = true and deleted_at is null",
                    &[(&user_id, Type::UUID)],
                )
                .await
                .map_err(|e| format!("select reminders: {e}"))?;
            tx.commit().await.map_err(|e| format!("commit: {e}"))?;

            let reminders: Vec<Reminder> = rem_rows
                .iter()
                .filter_map(|r| {
                    let kind = ReminderType::parse(&r.get::<_, String>(1))?;
                    let schedule_str: String = r.get(2);
                    let schedule: ReminderSchedule = serde_json::from_str(&schedule_str).ok()?;
                    Some(Reminder {
                        id: r.get::<_, Uuid>(0).to_string(),
                        kind,
                        schedule,
                        enabled: r.get(3),
                        discreet_text: r.get(4),
                        label: None,
                        version: r.get(5),
                    })
                })
                .collect();

            let pred = predict(&input, local_date);
            for due in due_events(&reminders, &pred, local_date, hour, minute, WINDOW_MINUTES) {
                let Ok(reminder_id) = Uuid::parse_str(&due.reminder_id) else {
                    continue;
                };
                // Dedupe across 15-minute cron ticks for the same (user, reminder, date).
                let inserted = client
                    .query_typed(
                        "insert into reminder_deliveries (user_id, reminder_id, event_date) \
                         values ($1, $2, $3) on conflict do nothing returning 1",
                        &[
                            (&user_id, Type::UUID),
                            (&reminder_id, Type::UUID),
                            (&due.event_date, Type::DATE),
                        ],
                    )
                    .await
                    .map_err(|e| format!("delivery dedupe: {e}"))?;
                if inserted.is_empty() {
                    continue;
                }
                queue
                    .send(QueueMessage {
                        user_id,
                        reminder_id,
                        kind: due.kind,
                        event_date: due.event_date,
                        notification_id: due.notification_id,
                        discreet: due.discreet,
                    })
                    .await
                    .map_err(|e| format!("queue send: {e}"))?;
                enqueued += 1;
            }
        }
        console_log!("notifier tick complete: enqueued={enqueued}");
        Ok(())
    }

    async fn dispatch_one(
        client: &mut Client,
        keys: &ServerKeys,
        fcm: Option<&FcmConfig>,
        msg: &QueueMessage,
    ) -> Result<(), String> {
        let tx = api::db::as_user(client, msg.user_id)
            .await
            .map_err(|e| format!("as_user: {e:?}"))?;
        let (dek, _) = api::write::read_context(&tx, keys, msg.user_id)
            .await
            .map_err(|e| format!("read_context: {e:?}"))?;
        let devices = tx
            .query_typed(
                "select id, push_token_enc, discreet_notifications from devices \
                 where user_id = $1 and platform = 'android' \
                 and push_token_enc is not null and invalidated_at is null",
                &[(&msg.user_id, Type::UUID)],
            )
            .await
            .map_err(|e| format!("select devices: {e}"))?;
        tx.commit().await.map_err(|e| format!("commit: {e}"))?;

        for dev in devices {
            let device_id: Uuid = dev.get(0);
            let token_enc: Vec<u8> = dev.get(1);
            let device_discreet: bool = dev.get(2);
            let token_bytes = dek
                .decrypt(msg.user_id, TOKEN_COLUMN, &token_enc)
                .map_err(|e| format!("decrypt push token: {e:?}"))?;
            let token =
                String::from_utf8(token_bytes).map_err(|e| format!("push token utf8: {e}"))?;

            let (title, body) = render_copy(msg.kind, msg.discreet || device_discreet);
            let push = PushMessage {
                device_id,
                token,
                notification_id: msg.notification_id,
                kind: msg.kind,
                event_date: msg.event_date,
                title: title.into(),
                body: body.into(),
            };

            let outcome = match fcm {
                Some(cfg) => send_fcm(cfg, &push).await,
                None => {
                    console_log!(
                        "notifier log-only fallback: device={} notif_id={} type={}",
                        push.device_id,
                        push.notification_id,
                        push.kind.as_str()
                    );
                    PushOutcome::Sent
                }
            };

            match outcome {
                PushOutcome::Sent => {}
                PushOutcome::InvalidToken => {
                    client
                        .execute_typed(
                            "update devices set invalidated_at = now(), push_token_enc = null \
                             where id = $1",
                            &[(&device_id, Type::UUID)],
                        )
                        .await
                        .map_err(|e| format!("invalidate device: {e}"))?;
                }
                PushOutcome::TransientError(err) => return Err(err),
            }
        }
        Ok(())
    }

    struct FcmConfig {
        project_id: String,
        access_token: String,
    }

    fn fcm_config(env: &Env) -> Option<FcmConfig> {
        let project_id = env.secret("FCM_PROJECT_ID").ok()?.to_string();
        let access_token = env.secret("FCM_ACCESS_TOKEN").ok()?.to_string();
        if project_id.is_empty() || access_token.is_empty() {
            return None;
        }
        Some(FcmConfig {
            project_id,
            access_token,
        })
    }

    async fn send_fcm(cfg: &FcmConfig, msg: &PushMessage) -> PushOutcome {
        let url = format!(
            "https://fcm.googleapis.com/v1/projects/{}/messages:send",
            cfg.project_id
        );
        let headers = Headers::new();
        if headers
            .set("authorization", &format!("Bearer {}", cfg.access_token))
            .is_err()
            || headers.set("content-type", "application/json").is_err()
        {
            return PushOutcome::TransientError("fcm headers".into());
        }
        let body = match serde_json::to_string(&fcm_v1_body(msg)) {
            Ok(s) => s,
            Err(e) => return PushOutcome::TransientError(e.to_string()),
        };
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(body.into()));
        let req = match Request::new_with_init(&url, &init) {
            Ok(r) => r,
            Err(e) => return PushOutcome::TransientError(e.to_string()),
        };
        let mut resp = match Fetch::Request(req).send().await {
            Ok(r) => r,
            Err(e) => return PushOutcome::TransientError(e.to_string()),
        };
        let status = resp.status_code();
        let text = resp.text().await.unwrap_or_default();
        classify_fcm_response(status, &text)
    }

    async fn connect(env: &Env) -> Result<Client, String> {
        let hd: Hyperdrive = env
            .hyperdrive("HYPERDRIVE")
            .map_err(|e| format!("hyperdrive binding: {e}"))?;
        let config = hd
            .connection_string()
            .parse::<tokio_postgres::Config>()
            .map_err(|e| format!("pg config: {e}"))?;
        let socket = Socket::builder()
            .connect(hd.host(), hd.port())
            .map_err(|e| format!("pg socket: {e}"))?;
        let (client, conn) = config
            .connect_raw(socket, NoTls)
            .await
            .map_err(|e| format!("pg connect: {e}"))?;
        wasm_bindgen_futures::spawn_local(async move {
            let _ = conn.await;
        });
        Ok(client)
    }

    fn keys(env: &Env) -> Result<ServerKeys, String> {
        let version: i32 = env
            .var("KEY_VERSION")
            .ok()
            .and_then(|v| v.to_string().parse().ok())
            .unwrap_or(1);
        let master_b64 = env
            .secret("MASTER_KEY")
            .map_err(|e| format!("MASTER_KEY: {e}"))?
            .to_string();
        let hmac_b64 = env
            .secret("EMAIL_HMAC_KEY")
            .map_err(|e| format!("EMAIL_HMAC_KEY: {e}"))?
            .to_string();
        let master = STANDARD
            .decode(master_b64.trim())
            .map_err(|e| format!("MASTER_KEY b64: {e}"))?;
        let hmac = STANDARD
            .decode(hmac_b64.trim())
            .map_err(|e| format!("EMAIL_HMAC_KEY b64: {e}"))?;
        let prev_master = env
            .secret("MASTER_KEY_PREV")
            .ok()
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                STANDARD
                    .decode(s.trim())
                    .map_err(|e| format!("MASTER_KEY_PREV b64: {e}"))
            })
            .transpose()?;
        let prev_version: i32 = env
            .var("KEY_VERSION_PREV")
            .ok()
            .and_then(|v| v.to_string().parse().ok())
            .unwrap_or(version - 1);
        let previous = prev_master.as_deref().map(|b| (b, prev_version));
        ServerKeys::with_previous(&master, version, previous, &hmac)
            .map_err(|e| format!("keys: {e:?}"))
    }
}
