-- Neon Auth (Better Auth) user link.
-- Maps Neon Auth JWT `sub` claims to existing `users` rows while keeping encrypted email and RLS.
alter table users add column if not exists neon_auth_user_id text unique;
