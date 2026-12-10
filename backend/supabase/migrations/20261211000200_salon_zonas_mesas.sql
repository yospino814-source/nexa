-- Administración real del salón: zonas por sede, puestos por mesa y baja segura.

alter table public.restaurant_tables
  add column if not exists zone text not null default 'Salón',
  add column if not exists seats integer not null default 4 check (seats between 1 and 30),
  add column if not exists active boolean not null default true;

-- Permitir reutilizar el código de una mesa archivada sin romper el historial de órdenes.
alter table public.restaurant_tables
  drop constraint if exists restaurant_tables_tenant_id_branch_id_code_key;

create unique index if not exists restaurant_tables_active_code_uq
  on public.restaurant_tables (tenant_id, branch_id, code)
  where active;

create table if not exists public.salon_zones (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  name text not null check (length(trim(name)) between 1 and 40),
  created_at timestamptz not null default now(),
  unique (branch_id, name),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade
);
create index if not exists salon_zones_branch_idx on public.salon_zones (tenant_id, branch_id);

alter table public.salon_zones enable row level security;

create policy salon_zones_isolation on public.salon_zones for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));

grant select, insert, update, delete on public.salon_zones to authenticated;
