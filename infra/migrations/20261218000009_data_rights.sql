-- Phase 6 data rights (roadmap Epic 6.5, spec §3.12, §8.4).
--
-- `export_bundles` tracks short-TTL encrypted export objects stored in R2.
-- `users_deleted_at_idx` supports the 30-day hard-delete purge job.

create table export_bundles (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    r2_key text not null unique,
    expires_at timestamptz not null,
    created_at timestamptz not null default now()
);
create index export_bundles_user_idx on export_bundles (user_id, created_at desc);
create index export_bundles_expires_idx on export_bundles (expires_at);

alter table export_bundles enable row level security;
create policy own_exports on export_bundles for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
grant select, insert, delete on export_bundles to cyqle_app;

create index users_deleted_at_idx on users (deleted_at) where deleted_at is not null;
