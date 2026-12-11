alter table public.nexi_channel_identities
  add column verification_code_hash text,
  add column verification_expires_at timestamptz,
  add column verification_attempts integer not null default 0;
