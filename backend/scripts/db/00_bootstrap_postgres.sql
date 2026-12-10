-- Arranque base para PostgreSQL 17 propio (VPS y pruebas locales).
-- Crea los roles de mínimo privilegio y la tabla de identidades que referencian
-- las migraciones históricas antes de aplicar `supabase/migrations/*.sql`.
-- Es idempotente: se puede correr en una base vacía o ya inicializada.

do $$
begin
  if not exists (select 1 from pg_roles where rolname = 'anon') then
    create role anon nologin;
  end if;
  if not exists (select 1 from pg_roles where rolname = 'authenticated') then
    create role authenticated nologin;
  end if;
  if not exists (select 1 from pg_roles where rolname = 'service_role') then
    create role service_role nologin bypassrls;
  end if;
  if not exists (select 1 from pg_roles where rolname = 'supabase_auth_admin') then
    create role supabase_auth_admin nologin;
  end if;
end $$;

create schema if not exists auth;
grant usage on schema auth to authenticated, anon, supabase_auth_admin;
grant usage on schema public to supabase_auth_admin;

create table if not exists auth.users (
  id uuid primary key,
  email text,
  email_confirmed_at timestamptz
);

-- Lee el usuario actual fijado por el backend (`app.user_id`), con respaldo en
-- `request.jwt.claims` para compatibilidad con pruebas heredadas.
create or replace function auth.uid() returns uuid language sql stable as $$
  select coalesce(
    nullif(current_setting('app.user_id', true), ''),
    nullif(current_setting('request.jwt.claim.sub', true), ''),
    (nullif(current_setting('request.jwt.claims', true), '')::jsonb ->> 'sub')
  )::uuid
$$;
grant execute on function auth.uid() to authenticated, anon;
