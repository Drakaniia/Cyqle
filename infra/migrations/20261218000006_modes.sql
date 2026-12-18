-- Phase 5 modes & pregnancy (roadmap Epics 5.1, 5.2, spec §3.5, §3.6, §5).
--
-- Dated life-stage history (`life_stages`) and pregnancy records (`pregnancies`), with RLS,
-- soft deletes, optimistic concurrency (`version`), and `change_seq` triggers for `/snapshot`.

create table life_stages (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    mode text not null check (mode in ('period', 'ttc', 'pregnancy', 'perimenopause')),
    started_on date not null,
    ended_on date check (ended_on is null or ended_on >= started_on),
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    updated_at timestamptz not null default now()
);
create index life_stages_user_started on life_stages (user_id, started_on desc)
    where deleted_at is null;
create index life_stages_user_rev on life_stages (user_id, rev);
create trigger life_stages_rev before insert or update on life_stages
    for each row execute function bump_rev();

create table pregnancies (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    life_stage_id uuid references life_stages (id) on delete set null,
    lmp_date date not null,
    due_date date not null check (due_date > lmp_date),
    due_override date check (due_override is null or due_override > lmp_date),
    outcome text not null default 'ongoing'
        check (outcome in ('ongoing', 'birth', 'loss', 'ended')),
    ended_on date check (ended_on is null or ended_on >= lmp_date),
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    updated_at timestamptz not null default now()
);
create unique index pregnancies_one_ongoing on pregnancies (user_id)
    where outcome = 'ongoing' and deleted_at is null;
create index pregnancies_user_rev on pregnancies (user_id, rev);
create trigger pregnancies_rev before insert or update on pregnancies
    for each row execute function bump_rev();

alter table life_stages enable row level security;
alter table pregnancies enable row level security;
create policy own_rows on life_stages for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
create policy own_rows on pregnancies for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
-- Soft deletes only: no delete grant on synced tables.
grant select, insert, update on life_stages, pregnancies to cyqle_app;
