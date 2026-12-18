-- Hosting spike schema (Epic 1.1). Throwaway: real migrations start in Phase 2 under infra/.
create table spike_users (
    id bigint primary key,
    dek_wrapped bytea not null
);

create table spike_day_logs (
    user_id bigint not null references spike_users (id) on delete cascade,
    day date not null,
    data_enc bytea not null,
    primary key (user_id, day)
);
