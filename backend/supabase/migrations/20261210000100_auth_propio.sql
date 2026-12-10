-- Auth propia de Nexa (sin Supabase Auth): credenciales, tokens de un solo uso
-- (verificar correo, restablecer clave) y refresh tokens rotativos.
--
-- Todo vive en el esquema `private` y solo se toca con las funciones de abajo
-- (security definer): el rol de la API nunca lee hashes ni tokens directamente.

-- Usuario de la transacción fijado por el backend (`set_config('app.user_id', ..., true)`).
create or replace function private.current_user_id()
returns uuid
language sql
stable
as $$
  select coalesce(
    nullif(current_setting('app.user_id', true), ''),
    nullif(current_setting('request.jwt.claim.sub', true), ''),
    (nullif(current_setting('request.jwt.claims', true), '')::jsonb ->> 'sub')
  )::uuid
$$;
revoke all on function private.current_user_id() from public;
grant execute on function private.current_user_id() to authenticated, anon;

-- Todas las políticas RLS históricas que citan `auth.uid()` leen `app.user_id`.
create or replace function auth.uid()
returns uuid
language sql
stable
as $$
  select private.current_user_id()
$$;
grant execute on function auth.uid() to authenticated, anon;

-- Un correo = una cuenta, sin importar mayúsculas.
create unique index if not exists auth_users_email_lower_uq on auth.users (lower(email));

create table private.user_credentials (
  user_id uuid primary key references public.users(id) on delete cascade,
  password_hash text not null,
  updated_at timestamptz not null default now()
);

-- Tokens de un solo uso. Se guarda el hash (sha256), nunca el token.
create table private.auth_tokens (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.users(id) on delete cascade,
  kind text not null check (kind in ('VERIFY', 'RESET')),
  token_hash text not null unique,
  expires_at timestamptz not null,
  used_at timestamptz,
  created_at timestamptz not null default now()
);
create index auth_tokens_user_idx on private.auth_tokens (user_id, kind);

-- Refresh tokens: opacos, rotativos y agrupados por familia. Si un token ya
-- usado vuelve a presentarse, se revoca toda la familia (robo de token).
create table private.refresh_tokens (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.users(id) on delete cascade,
  family_id uuid not null,
  token_hash text not null unique,
  remember boolean not null default true,
  expires_at timestamptz not null,
  revoked_at timestamptz,
  created_at timestamptz not null default now()
);
create index refresh_tokens_family_idx on private.refresh_tokens (family_id);
create index refresh_tokens_user_idx on private.refresh_tokens (user_id);

alter table private.user_credentials enable row level security;
alter table private.auth_tokens enable row level security;
alter table private.refresh_tokens enable row level security;
revoke all on private.user_credentials, private.auth_tokens, private.refresh_tokens
  from public, anon, authenticated;

-- Registro: crea la cuenta (identidad, perfil y credencial) de una sola vez.
create or replace function private.auth_register(
  p_email text, p_full_name text, p_hash text, p_confirmed boolean
)
returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_email text := lower(trim(p_email));
  v_id uuid := gen_random_uuid();
begin
  if exists (select 1 from auth.users u where lower(u.email) = v_email) then
    raise exception 'EMAIL_TAKEN' using errcode = '23505';
  end if;
  insert into auth.users (id, email, email_confirmed_at)
  values (v_id, v_email, case when p_confirmed then now() end);
  insert into public.users (id, full_name, email)
  values (v_id, trim(p_full_name), v_email);
  insert into private.user_credentials (user_id, password_hash)
  values (v_id, p_hash);
  return v_id;
end;
$$;

-- Datos para validar un login.
create or replace function private.auth_credentials(p_email text)
returns table (out_user_id uuid, out_hash text, out_confirmed boolean, out_full_name text)
language sql
stable
security definer
set search_path = ''
as $$
  select u.id, c.password_hash, u.email_confirmed_at is not null, p.full_name
    from auth.users u
    join private.user_credentials c on c.user_id = u.id
    join public.users p on p.id = u.id
   where lower(u.email) = lower(trim(p_email))
$$;

-- Perfil mínimo del usuario de la sesión.
create or replace function private.auth_profile(p_user uuid)
returns table (out_email text, out_full_name text)
language sql
stable
security definer
set search_path = ''
as $$
  select u.email, p.full_name
    from auth.users u join public.users p on p.id = u.id
   where u.id = p_user
$$;

-- Usuario por correo (para enviar enlaces sin revelar si existe).
create or replace function private.auth_user_by_email(p_email text)
returns table (out_user_id uuid, out_full_name text, out_confirmed boolean)
language sql
stable
security definer
set search_path = ''
as $$
  select u.id, p.full_name, u.email_confirmed_at is not null
    from auth.users u join public.users p on p.id = u.id
   where lower(u.email) = lower(trim(p_email))
$$;

-- Emite un token de un solo uso; deja sin efecto los anteriores del mismo tipo.
create or replace function private.auth_issue_token(
  p_user uuid, p_kind text, p_hash text, p_ttl_minutes integer
)
returns void
language plpgsql
security definer
set search_path = ''
as $$
begin
  update private.auth_tokens
     set used_at = now()
   where user_id = p_user and kind = p_kind and used_at is null;
  insert into private.auth_tokens (user_id, kind, token_hash, expires_at)
  values (p_user, p_kind, p_hash, now() + make_interval(mins => p_ttl_minutes));
  delete from private.auth_tokens where expires_at < now() - interval '7 days';
end;
$$;

-- Confirma el correo con el token. Devuelve el usuario o null si no sirve.
create or replace function private.auth_verify_email(p_hash text)
returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_user uuid;
begin
  update private.auth_tokens
     set used_at = now()
   where token_hash = p_hash and kind = 'VERIFY'
     and used_at is null and expires_at > now()
  returning user_id into v_user;
  if v_user is null then
    return null;
  end if;
  update auth.users
     set email_confirmed_at = coalesce(email_confirmed_at, now())
   where id = v_user;
  return v_user;
end;
$$;

-- Cambia la clave con el token. Cerrar el enlace también confirma el correo
-- (llegó a la bandeja del dueño) y cierra todas las sesiones abiertas.
create or replace function private.auth_reset_password(p_hash text, p_new_hash text)
returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_user uuid;
begin
  update private.auth_tokens
     set used_at = now()
   where token_hash = p_hash and kind = 'RESET'
     and used_at is null and expires_at > now()
  returning user_id into v_user;
  if v_user is null then
    return null;
  end if;
  update private.user_credentials
     set password_hash = p_new_hash, updated_at = now()
   where user_id = v_user;
  update auth.users
     set email_confirmed_at = coalesce(email_confirmed_at, now())
   where id = v_user;
  update private.refresh_tokens
     set revoked_at = coalesce(revoked_at, now())
   where user_id = v_user;
  return v_user;
end;
$$;

-- Abre una sesión nueva (familia nueva de refresh tokens).
create or replace function private.auth_refresh_issue(
  p_user uuid, p_hash text, p_ttl_seconds integer, p_remember boolean
)
returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_family uuid := gen_random_uuid();
begin
  insert into private.refresh_tokens (user_id, family_id, token_hash, remember, expires_at)
  values (p_user, v_family, p_hash, p_remember, now() + make_interval(secs => p_ttl_seconds));
  delete from private.refresh_tokens where expires_at < now() - interval '7 days';
  return v_family;
end;
$$;

-- Rota el refresh token: el viejo queda usado y nace uno nuevo de la misma
-- familia y con la misma duración. Estados: OK, INVALID, EXPIRED, REUSED.
create or replace function private.auth_refresh_rotate(p_old_hash text, p_new_hash text)
returns table (out_user_id uuid, out_status text, out_remember boolean, out_ttl_seconds integer)
language plpgsql
security definer
set search_path = ''
as $$
declare
  r private.refresh_tokens%rowtype;
  v_ttl integer;
begin
  select * into r from private.refresh_tokens t where t.token_hash = p_old_hash for update;
  if not found then
    return query select null::uuid, 'INVALID'::text, false, 0;
    return;
  end if;
  v_ttl := greatest(1, extract(epoch from (r.expires_at - r.created_at))::integer);
  if r.revoked_at is not null then
    -- Un token ya rotado volvió a presentarse: se cierra toda la familia.
    update private.refresh_tokens
       set revoked_at = coalesce(revoked_at, now())
     where family_id = r.family_id;
    return query select r.user_id, 'REUSED'::text, r.remember, v_ttl;
    return;
  end if;
  if r.expires_at <= now() then
    return query select r.user_id, 'EXPIRED'::text, r.remember, v_ttl;
    return;
  end if;
  update private.refresh_tokens set revoked_at = now() where id = r.id;
  insert into private.refresh_tokens (user_id, family_id, token_hash, remember, expires_at)
  values (r.user_id, r.family_id, p_new_hash, r.remember, now() + make_interval(secs => v_ttl));
  return query select r.user_id, 'OK'::text, r.remember, v_ttl;
end;
$$;

-- Cierra la sesión (toda la familia del token).
create or replace function private.auth_refresh_revoke(p_hash text)
returns void
language sql
security definer
set search_path = ''
as $$
  update private.refresh_tokens
     set revoked_at = coalesce(revoked_at, now())
   where family_id in (select family_id from private.refresh_tokens where token_hash = p_hash)
$$;

revoke all on function
  private.auth_register(text, text, text, boolean),
  private.auth_credentials(text),
  private.auth_profile(uuid),
  private.auth_user_by_email(text),
  private.auth_issue_token(uuid, text, text, integer),
  private.auth_verify_email(text),
  private.auth_reset_password(text, text),
  private.auth_refresh_issue(uuid, text, integer, boolean),
  private.auth_refresh_rotate(text, text),
  private.auth_refresh_revoke(text)
  from public, anon;
grant execute on function
  private.auth_register(text, text, text, boolean),
  private.auth_credentials(text),
  private.auth_profile(uuid),
  private.auth_user_by_email(text),
  private.auth_issue_token(uuid, text, text, integer),
  private.auth_verify_email(text),
  private.auth_reset_password(text, text),
  private.auth_refresh_issue(uuid, text, integer, boolean),
  private.auth_refresh_rotate(text, text),
  private.auth_refresh_revoke(text)
  to authenticated;
