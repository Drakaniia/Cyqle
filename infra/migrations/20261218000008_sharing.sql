-- Phase 6 partner sharing (roadmap Epic 6.1, spec §3.11, §5, gate G5).
--
-- Partners use a full account in the app (gate G5). Invite links are single-use,
-- expire in 48 hours, and store only the keyed HMAC hash of the token.

create table share_invites (
    id uuid primary key default gen_random_uuid(),
    owner_id uuid not null references users (id) on delete cascade,
    token_hash bytea not null unique,
    scopes text[] not null check (cardinality(scopes) > 0),
    expires_at timestamptz not null,
    redeemed_by uuid references users (id) on delete set null,
    redeemed_at timestamptz,
    created_at timestamptz not null default now()
);
create index share_invites_owner_idx on share_invites (owner_id, created_at desc);

create table share_grants (
    id uuid primary key default gen_random_uuid(),
    owner_id uuid not null references users (id) on delete cascade,
    partner_id uuid not null references users (id) on delete cascade,
    scopes text[] not null check (cardinality(scopes) > 0),
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    revoked_at timestamptz,
    check (owner_id <> partner_id)
);
create unique index share_grants_active_pair on share_grants (owner_id, partner_id)
    where revoked_at is null;
create index share_grants_owner_idx on share_grants (owner_id) where revoked_at is null;
create index share_grants_partner_idx on share_grants (partner_id) where revoked_at is null;

alter table share_invites enable row level security;
create policy own_invites on share_invites for all to cyqle_app
    using (owner_id = app_user_id()) with check (owner_id = app_user_id());
grant select, insert, update on share_invites to cyqle_app;

alter table share_grants enable row level security;
create policy participant_grants on share_grants for select to cyqle_app
    using (owner_id = app_user_id() or partner_id = app_user_id());
create policy owner_manage_grants on share_grants for update to cyqle_app
    using (owner_id = app_user_id() or partner_id = app_user_id())
    with check (owner_id = app_user_id() or partner_id = app_user_id());
grant select, update on share_grants to cyqle_app;
