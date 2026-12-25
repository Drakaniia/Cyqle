-- Optional personal details are sealed together with the account's data key.
alter table users add column profile_enc bytea;
