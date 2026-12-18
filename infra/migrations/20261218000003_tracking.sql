-- Phase 3 core tracking (roadmap Epics 3.1 to 3.3, spec §3.1, §3.2, §5, §7, §9).
--
-- Change tracking for `GET /snapshot?since=` (Epic 3.5): every write to a synced table takes the
-- next value of one global sequence into `rev`. Deletes are soft (`deleted_at`), so a delta read
-- is `where rev > $since` and returns tombstones too.

create sequence change_seq;
grant usage on sequence change_seq to cyqle_app;

create function bump_rev() returns trigger
language plpgsql as $$
begin
    new.rev := nextval('change_seq');
    new.updated_at := now();
    return new;
end
$$;

-- Periods (Epic 3.1). A row is one logged period; its cycle runs until the next row's start.
-- Overlap and future-date checks run in `cycles.rs` under a lock on the user row, since an open
-- period (no end) counts as running until the user's local today.
create table cycles (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    start_date date not null,
    end_date date,
    excluded boolean not null default false,
    exclude_reason text check (exclude_reason in
        ('pregnancy', 'postpartum', 'illness', 'medication', 'stress', 'other')),
    -- The user confirmed an engine-flagged outlier is real (spec §6, "this was real").
    keep_outlier boolean not null default false,
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    check (end_date is null or end_date >= start_date)
);
create index cycles_user_start on cycles (user_id, start_date) where deleted_at is null;
create index cycles_user_rev on cycles (user_id, rev);
create trigger cycles_rev before insert or update on cycles
    for each row execute function bump_rev();

-- Day logs (Epic 3.2). `flow` stays plain for period views; everything else is in `data_enc`:
-- AES-256-GCM JSON of catalog entries, custom tags, note, sex and mucus (spec §5, §8.1).
create table day_logs (
    user_id uuid not null references users (id) on delete cascade,
    date date not null,
    flow text check (flow in ('spotting', 'light', 'medium', 'heavy')),
    data_enc bytea,
    version int not null default 1,
    rev bigint not null,
    deleted_at timestamptz,
    updated_at timestamptz not null default now(),
    primary key (user_id, date)
);
create index day_logs_user_rev on day_logs (user_id, rev);
create trigger day_logs_rev before insert or update on day_logs
    for each row execute function bump_rev();

-- Replayed responses for `Idempotency-Key` (spec §7). The body is encrypted with the user's DEK
-- since it can hold health data. Rows older than 24 hours are ignored and purged on the next store.
create table idempotency_keys (
    user_id uuid not null references users (id) on delete cascade,
    key text not null check (length(key) between 1 and 128),
    request_hash bytea not null,
    status int not null,
    etag int,
    body_enc bytea not null,
    created_at timestamptz not null default now(),
    primary key (user_id, key)
);

alter table cycles enable row level security;
alter table day_logs enable row level security;
alter table idempotency_keys enable row level security;
create policy own_rows on cycles for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
create policy own_rows on day_logs for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
create policy own_rows on idempotency_keys for all to cyqle_app
    using (user_id = app_user_id()) with check (user_id = app_user_id());
-- Soft deletes only: no delete grant on synced tables.
grant select, insert, update on cycles, day_logs to cyqle_app;
grant select, insert, update, delete on idempotency_keys to cyqle_app;

-- Symptom and mood catalog (Epic 3.3, spec §3.2). Shared, not user data. The catalog version is
-- the highest `added_in`/`retired_in`; bump it when adding or retiring entries. Retired entries
-- stay so old logs still render. The app's i18n key is `symptom.<key>`.
create table symptom_catalog (
    key text primary key check (key ~ '^[a-z][a-z0-9_]*$'),
    category text not null check (category in
        ('pain', 'discharge', 'mood', 'energy', 'sleep', 'digestion', 'skin',
         'sex_contraception', 'other')),
    sort int not null,
    added_in int not null default 1,
    retired_in int
);
grant select on symptom_catalog to cyqle_app;

insert into symptom_catalog (key, category, sort)
select e.key, c.category, e.ord::int
from (values
    ('pain', array['cramps', 'headache', 'migraine', 'back_pain', 'breast_tenderness',
        'pelvic_pain', 'ovulation_pain', 'joint_pain', 'muscle_aches', 'leg_pain',
        'abdominal_pain', 'painful_sex']),
    ('discharge', array['discharge_light', 'discharge_heavy', 'discharge_unusual_color',
        'discharge_unusual_odor', 'spotting_between', 'clots']),
    ('mood', array['happy', 'calm', 'confident', 'motivated', 'sensitive', 'sad', 'anxious',
        'irritable', 'angry', 'stressed', 'low', 'mood_swings', 'overwhelmed', 'numb']),
    ('energy', array['energy_high', 'energy_normal', 'energy_low', 'fatigue', 'exhausted',
        'restless']),
    ('sleep', array['slept_well', 'insomnia', 'restless_sleep', 'waking_often', 'vivid_dreams',
        'night_sweats', 'oversleeping']),
    ('digestion', array['bloating', 'nausea', 'vomiting', 'constipation', 'diarrhea', 'gas',
        'heartburn', 'cravings', 'increased_appetite', 'decreased_appetite']),
    ('skin', array['acne', 'oily_skin', 'dry_skin', 'hot_flashes', 'hair_loss', 'itching',
        'rash']),
    ('sex_contraception', array['high_libido', 'low_libido', 'masturbation', 'orgasm',
        'took_pill', 'missed_pill', 'condom', 'emergency_contraception']),
    ('other', array['dizziness', 'fever', 'chills', 'cold_symptoms', 'frequent_urination',
        'water_retention', 'weight_change', 'medication_taken'])
) as c(category, keys)
cross join lateral unnest(c.keys) with ordinality as e(key, ord);
