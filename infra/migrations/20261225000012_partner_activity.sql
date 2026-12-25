-- One outstanding support check-in per connection.
alter table share_grants add column check_in_at timestamptz,
    add column acknowledged_at timestamptz;

create table partner_edits (
    id uuid primary key default gen_random_uuid(),
    owner_id uuid not null references users(id) on delete cascade,
    grant_id uuid references share_grants(id) on delete set null,
    cycle_id uuid not null references cycles(id) on delete cascade,
    previous_start date,
    previous_end date,
    start_date date not null,
    end_date date,
    applied_version int not null,
    created_at timestamptz not null default now(),
    undone_at timestamptz
);
create index partner_edits_owner_idx on partner_edits(owner_id, created_at desc);
alter table partner_edits enable row level security;
create policy own_partner_edits on partner_edits for all to cyqle_app
    using (owner_id = app_user_id()) with check (owner_id = app_user_id());
grant select, insert, update on partner_edits to cyqle_app;
