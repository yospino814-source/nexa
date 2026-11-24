-- M22 Descuentos y PIN del dueño

insert into public.permissions (code, module, description) values
  ('promotions:propose', 'pos', 'Crear y editar promociones en borrador'),
  ('promotions:approve', 'pos', 'Activar y pausar promociones')
on conflict (code) do update set description = excluded.description, module = excluded.module;

with rol as (
  select tima_id, tima_codigo from public.tbl_tipos_maestra
   where padre_id = (select tima_id from public.tbl_tipos_maestra where padre_id is null and tima_codigo = 'ROL')
)
insert into public.role_permissions (role_id, permission_code)
select rol.tima_id, v.code
  from rol
  join (values
    ('ADMIN_CAJA', 'promotions:propose'),
    ('SUPERVISOR', 'promotions:propose')
  ) v(rol, code) on v.rol = rol.tima_codigo
on conflict do nothing;

-- El Admin recibió todos los permisos en la fase 0; este no se le deja.
with rol as (
  select tima_id from public.tbl_tipos_maestra
   where padre_id = (select tima_id from public.tbl_tipos_maestra where padre_id is null and tima_codigo = 'ROL')
     and tima_codigo = 'ADMIN_CAJA'
)
delete from public.role_permissions rp using rol
 where rp.role_id = rol.tima_id and rp.permission_code = 'promotions:approve';

create table public.user_pins (
  user_id uuid primary key references public.users(id) on delete cascade,
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  pin_hash text not null,
  updated_at timestamptz not null default now()
);

create table public.pin_failures (
  user_id uuid primary key references public.users(id) on delete cascade,
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  failed integer not null default 0,
  locked_until timestamptz
);

alter table public.user_pins enable row level security;
alter table public.pin_failures enable row level security;

-- Nadie lee el hash desde el cliente: ninguna política para authenticated.
-- El backend los usa a través de funciones security definer en el esquema private.

create table public.pin_authorizations (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  order_id uuid,
  requested_by uuid not null references public.users(id),
  authorized_by uuid not null references public.users(id),
  kind text not null check (kind in ('DESCUENTO')),
  amount numeric(14,2) not null check (amount >= 0),
  detail jsonb not null default '{}'::jsonb,
  created_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id)
);
create index pin_authorizations_tenant_idx on public.pin_authorizations (tenant_id, created_at desc);

alter table public.pin_authorizations enable row level security;
create policy pin_authorizations_read on public.pin_authorizations
  for select to authenticated
  using (tenant_id = public.current_tenant_id());
grant select on public.pin_authorizations to authenticated;
-- Sin política de insert/update/delete: solo el backend escribe vía esquema private.

alter table public.promotions
  add column approved_by uuid references public.users(id),
  add column approved_at timestamptz;

-- Funciones privadas del backend para leer/escribir hashes de PIN y registrar intentos
-- manteniendo RLS totalmente cerrado para consultas directas de authenticated.
create or replace function private.get_user_pin_hash(p_user_id uuid)
returns text
language sql
stable
security definer
set search_path = ''
as $$
  select pin_hash from public.user_pins where user_id = p_user_id
$$;
revoke all on function private.get_user_pin_hash(uuid) from public, anon;
grant execute on function private.get_user_pin_hash(uuid) to authenticated;

create or replace function private.upsert_user_pin(p_user_id uuid, p_tenant_id uuid, p_pin_hash text)
returns void
language sql
security definer
set search_path = ''
as $$
  insert into public.user_pins (user_id, tenant_id, pin_hash, updated_at)
  values (p_user_id, p_tenant_id, p_pin_hash, now())
  on conflict (user_id)
  do update set tenant_id = excluded.tenant_id, pin_hash = excluded.pin_hash, updated_at = now()
$$;
revoke all on function private.upsert_user_pin(uuid, uuid, text) from public, anon;
grant execute on function private.upsert_user_pin(uuid, uuid, text) to authenticated;

create or replace function private.list_owner_pin_hashes(p_tenant_id uuid)
returns table (user_id uuid, pin_hash text)
language sql
stable
security definer
set search_path = ''
as $$
  select distinct up.user_id, up.pin_hash
    from public.user_pins up
    join public.memberships m
      on m.user_id = up.user_id
     and m.tenant_id = up.tenant_id
   where up.tenant_id = p_tenant_id
     and m.active
     and m.role_id = public.tipo_id('ROL', 'DUENO')
$$;
revoke all on function private.list_owner_pin_hashes(uuid) from public, anon;
grant execute on function private.list_owner_pin_hashes(uuid) to authenticated;

create or replace function private.get_pin_failure(p_user_id uuid)
returns table (failed integer, locked_until timestamptz)
language sql
stable
security definer
set search_path = ''
as $$
  select pf.failed, pf.locked_until
    from public.pin_failures pf
   where pf.user_id = p_user_id
$$;
revoke all on function private.get_pin_failure(uuid) from public, anon;
grant execute on function private.get_pin_failure(uuid) to authenticated;

create or replace function private.record_pin_failure(p_user_id uuid, p_tenant_id uuid)
returns void
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_failed integer := 0;
  v_locked timestamptz;
  v_next integer;
begin
  select pf.failed, pf.locked_until
    into v_failed, v_locked
    from public.pin_failures pf
   where pf.user_id = p_user_id
   for update;

  if not found then
    insert into public.pin_failures (user_id, tenant_id, failed, locked_until)
    values (p_user_id, p_tenant_id, 1, null);
    return;
  end if;

  if v_locked is not null and v_locked <= now() then
    v_next := 1;
  else
    v_next := coalesce(v_failed, 0) + 1;
  end if;

  if v_next >= 5 then
    update public.pin_failures
       set failed = 0,
           locked_until = now() + interval '15 minutes'
     where user_id = p_user_id;
  else
    update public.pin_failures
       set failed = v_next,
           locked_until = null
     where user_id = p_user_id;
  end if;
end;
$$;
revoke all on function private.record_pin_failure(uuid, uuid) from public, anon;
grant execute on function private.record_pin_failure(uuid, uuid) to authenticated;

create or replace function private.clear_pin_failure(p_user_id uuid)
returns void
language sql
security definer
set search_path = ''
as $$
  delete from public.pin_failures where user_id = p_user_id
$$;
revoke all on function private.clear_pin_failure(uuid) from public, anon;
grant execute on function private.clear_pin_failure(uuid) to authenticated;

create or replace function private.insert_pin_authorization(
  p_tenant_id uuid,
  p_branch_id uuid,
  p_order_id uuid,
  p_requested_by uuid,
  p_authorized_by uuid,
  p_kind text,
  p_amount numeric,
  p_detail jsonb
)
returns uuid
language sql
security definer
set search_path = ''
as $$
  insert into public.pin_authorizations (
    tenant_id, branch_id, order_id, requested_by, authorized_by, kind, amount, detail
  )
  values (
    p_tenant_id, p_branch_id, p_order_id, p_requested_by, p_authorized_by, p_kind, p_amount, coalesce(p_detail, '{}'::jsonb)
  )
  returning id
$$;
revoke all on function private.insert_pin_authorization(uuid, uuid, uuid, uuid, uuid, text, numeric, jsonb) from public, anon;
grant execute on function private.insert_pin_authorization(uuid, uuid, uuid, uuid, uuid, text, numeric, jsonb) to authenticated;
