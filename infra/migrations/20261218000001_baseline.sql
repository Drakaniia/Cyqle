-- Phase 2 baseline (roadmap Epic 2.2, spec §5): users, sessions, devices, audit_log.
-- Health and calendar data use `date` columns, never timestamps (spec §5 notes).

-- Row-level security applies to `cyqle_app`. The API switches to it per transaction with
-- `set local role cyqle_app` and sets `app.user_id`. The owner role bypasses the policies
-- for cross-user paths (sign-in lookup, notifier).
do $$
begin
    if not exists (select from pg_roles where rolname = 'cyqle_app') then
        create role cyqle_app nologin;
    end if;
end
$$;
grant cyqle_app to current_user;

-- The signed-in user for this transaction, or null when none is set.
create function app_user_id() returns uuid
    language sql stable
    as $$ select nullif(current_setting('app.user_id', true), '')::uuid $$;

create table users (
    id uuid primary key,
    email_hash bytea unique,          -- HMAC of the normalized email (spec §8.1)
    email_enc bytea,
    apple_sub text unique,
    google_sub text unique,
    dek_wrapped bytea not null,
    key_version int not null,
    locale text not null default 'en',
    timezone text not null default 'UTC',  -- IANA name; reminders run in this zone
    units jsonb not null default '{"temperature": "c"}',
    created_at timestamptz not null default now(),
    deleted_at timestamptz
);

create table devices (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    platform text not null check (platform in ('android', 'ios')),
    push_token_enc bytea,
    discreet_notifications boolean not null default false,
    created_at timestamptz not null default now()
);
create index devices_user_id on devices (user_id);

create table sessions (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    device_id uuid references devices (id) on delete set null,
    platform text not null check (platform in ('android', 'ios')),
    refresh_hash bytea not null unique,
    created_at timestamptz not null default now(),
    last_seen timestamptz not null default now(),
    expires_at timestamptz not null,
    revoked_at timestamptz
);
create index sessions_user_id on sessions (user_id);

-- Minimal and free of health data (spec §5). IPs only as short-lived hashes (spec §8.4).
create table audit_log (
    id bigint generated always as identity primary key,
    user_id uuid references users (id) on delete set null,
    event text not null,
    ip_hash bytea,
    at timestamptz not null default now()
);
create index audit_log_user_id on audit_log (user_id);

alter table users enable row level security;
alter table devices enable row level security;
alter table sessions enable row level security;
alter table audit_log enable row level security;

create policy own_row on users for all to cyqle_app
    using (id = app_user_id()) with check (id = app_user_id());
create policy own_rows on devices for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
create policy own_rows on sessions for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
create policy own_rows on audit_log for insert to cyqle_app
    with check (user_id = app_user_id());

grant select, update on users to cyqle_app;
grant select, insert, update, delete on devices, sessions to cyqle_app;
grant insert on audit_log to cyqle_app;
