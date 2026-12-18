-- Auth (roadmap Epic 2.4, spec §8.2): email OTP codes and the ETag version on users.

-- One pending code per email. Codes are keyed hashes, never plaintext. A new code needs 60 s
-- since the last one and at most 10 per rolling day, so guesses stay at 5 per code and 50 a day.
-- The row stays after sign-in (expired) so those counters survive.
create table otp_codes (
    email_hash bytea primary key,
    code_hash bytea not null,
    expires_at timestamptz not null,
    attempts int not null default 0,
    created_at timestamptz not null default now(),
    window_start timestamptz not null default now(),
    sends int not null default 1
);
-- Only the owner role (sign-in path) touches codes. RLS on with no policy denies cyqle_app.
alter table otp_codes enable row level security;

-- `version` is the ETag of GET /me; PATCH /me needs it in If-Match.
alter table users add column version int not null default 1;
