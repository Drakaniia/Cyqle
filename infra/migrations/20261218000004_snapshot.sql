-- Phase 3 sync and onboarding (roadmap Epics 3.5, 3.6).
--
-- The typical cycle length from onboarding. The engine pads sparse history with it in place of
-- the 28-day default, on the device and in `GET /v1/predictions` alike.
alter table users add column typical_cycle_length int
    check (typical_cycle_length between 18 and 60);
