//! Reminder dispatcher (spec §3.8). Stub: the cron tick is wired and logged. Epic 5.4 adds the
//! Queue producer and consumer and FCM delivery, on the path proven in the hosting spike.

#[cfg(target_arch = "wasm32")]
#[worker::event(scheduled)]
async fn scheduled(
    event: worker::ScheduledEvent,
    _env: worker::Env,
    _ctx: worker::ScheduleContext,
) {
    worker::console_log!("notifier tick: {}", event.cron());
}
