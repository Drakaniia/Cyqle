-- Phase 4 fertility & health (roadmap Epics 4.1 to 4.3, spec §3.3, §3.4, §5, §6.5).
--
-- Manual luteal-length override (10 to 16 days) on `users`, plus `bbt_logs` and `test_logs`
-- with field-level encryption (`*_enc`), RLS, soft deletes, and `change_seq` triggers for sync.

alter table users add column luteal_length int
    check (luteal_length between 10 and 16);

-- Basal body temperature logs (Epic 4.1). Always stored in °C inside `temp_enc`.
create table bbt_logs (
    user_id uuid not null references users (id) on delete cascade,
    date date not null,
    temp_enc bytea,
    time_enc bytea,
    disturbed_enc bytea,
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    updated_at timestamptz not null default now(),
    primary key (user_id, date)
);
create index bbt_logs_user_rev on bbt_logs (user_id, rev);
create trigger bbt_logs_rev before insert or update on bbt_logs
    for each row execute function bump_rev();

-- Ovulation (LH) and pregnancy test logs (Epic 4.2). One entry per test type per day.
create table test_logs (
    user_id uuid not null references users (id) on delete cascade,
    date date not null,
    test_type text not null check (test_type in ('lh', 'pregnancy')),
    result_enc bytea,
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    updated_at timestamptz not null default now(),
    primary key (user_id, date, test_type)
);
create index test_logs_user_rev on test_logs (user_id, rev);
create trigger test_logs_rev before insert or update on test_logs
    for each row execute function bump_rev();

alter table bbt_logs enable row level security;
alter table test_logs enable row level security;
create policy own_rows on bbt_logs for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
create policy own_rows on test_logs for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
-- Soft deletes only: no delete grant on synced tables.
grant select, insert, update on bbt_logs, test_logs to cyqle_app;
