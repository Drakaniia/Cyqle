-- Phase 5 reminders & push devices (roadmap Epics 5.3, 5.4, spec §3.8, §5).
--
-- `reminders` carries RLS, soft deletes, optimistic concurrency (`version`), and `change_seq`
-- triggers for `/snapshot` so the app can schedule 7-day local fallback alarms offline.
-- `reminder_deliveries` prevents duplicate push dispatches across 15-minute cron ticks.

create table reminders (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    reminder_type text not null check (reminder_type in (
        'period_approaching',
        'fertile_window',
        'ovulation',
        'log_bbt',
        'log_symptoms',
        'custom_daily',
        'birth_control',
        'appointment'
    )),
    schedule jsonb not null,
    enabled boolean not null default true,
    discreet_text boolean not null default false,
    label_enc bytea,
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    updated_at timestamptz not null default now()
);
create index reminders_user_rev on reminders (user_id, rev);
create index reminders_enabled_idx on reminders (user_id)
    where enabled = true and deleted_at is null;
create trigger reminders_rev before insert or update on reminders
    for each row execute function bump_rev();

alter table reminders enable row level security;
create policy own_rows on reminders for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
-- Soft deletes only: no delete grant on synced tables.
grant select, insert, update on reminders to cyqle_app;

-- Extend `devices` for push-token updates and invalid-token cleanup (Epics 5.3, 5.4).
alter table devices
    add column updated_at timestamptz not null default now(),
    add column invalidated_at timestamptz;

-- Tracks dispatched push notifications so cron ticks never send the same event twice.
-- Accessed by the notifier worker running as the table owner role.
create table reminder_deliveries (
    user_id uuid not null references users (id) on delete cascade,
    reminder_id uuid not null references reminders (id) on delete cascade,
    event_date date not null,
    sent_at timestamptz not null default now(),
    primary key (user_id, reminder_id, event_date)
);
