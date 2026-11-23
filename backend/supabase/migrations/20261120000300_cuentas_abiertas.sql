-- M23 Cuentas abiertas

insert into public.permissions (code, module, description) values
  ('pos:collect_open', 'pos', 'Cobrar cuentas abiertas de mesas o de clientes'),
  ('pos:resolve_unpaid', 'pos', 'Decidir qué hacer con una cuenta que el cliente no pagó')
on conflict (code) do update set description = excluded.description, module = excluded.module;

with rol as (
  select tima_id, tima_codigo from public.tbl_tipos_maestra
   where padre_id = (select tima_id from public.tbl_tipos_maestra where padre_id is null and tima_codigo = 'ROL')
)
insert into public.role_permissions (role_id, permission_code)
select rol.tima_id, v.code
  from rol
  join (values
    ('ADMIN_CAJA', 'pos:collect_open'),
    ('ADMIN_CAJA', 'pos:resolve_unpaid'),
    ('SUPERVISOR', 'pos:collect_open'),
    ('CAJERO',     'pos:collect_open'),
    ('MESERO',     'pos:collect_open')
  ) v(rol, code) on v.rol = rol.tima_codigo
on conflict do nothing;

create table public.open_accounts (
  id uuid primary key,  -- lo genera el cliente; es también el id de la venta al cobrar
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  table_id uuid,
  account_name text check (account_name is null or length(trim(account_name)) between 1 and 60),
  customer_id uuid references public.customers(id),
  status text not null default 'ABIERTA'
    check (status in ('ABIERTA','NO_PAGO','COBRADA','CORTESIA','PERDIDA','ANULADA')),
  opened_by uuid not null references public.users(id),
  opened_at timestamptz not null default now(),
  collected_by uuid references public.users(id),
  collected_at timestamptz,
  reported_by uuid references public.users(id),
  reported_at timestamptz,
  unpaid_reason text,
  resolved_by uuid references public.users(id),
  resolved_at timestamptz,
  resolution_note text,
  loss_amount numeric(14,2),
  closed_at timestamptz,
  unique (tenant_id, id),
  check (table_id is not null or account_name is not null),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id),
  foreign key (tenant_id, table_id) references public.restaurant_tables (tenant_id, id)
);
create index open_accounts_branch_idx on public.open_accounts (tenant_id, branch_id, status);
-- Una sola cuenta viva por mesa.
create unique index open_accounts_table_live_idx on public.open_accounts (tenant_id, table_id)
  where table_id is not null and status in ('ABIERTA','NO_PAGO');

create table public.open_account_lines (
  id uuid primary key,  -- lo genera el cliente: reintentar no duplica
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  account_id uuid not null,
  product_id uuid not null,
  qty numeric(14,4) not null check (qty > 0),
  notes text,
  added_by uuid not null references public.users(id),
  added_at timestamptz not null default now(),
  removed_by uuid references public.users(id),
  removed_at timestamptz,
  foreign key (tenant_id, account_id) references public.open_accounts (tenant_id, id) on delete cascade,
  foreign key (tenant_id, product_id) references public.products (tenant_id, id),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id)
);
create index open_account_lines_account_idx on public.open_account_lines (account_id);

alter table public.open_accounts enable row level security;
alter table public.open_account_lines enable row level security;

create policy open_accounts_scope on public.open_accounts for all
  using (public.in_scope(tenant_id, branch_id))
  with check (public.in_scope(tenant_id, branch_id));
create policy open_account_lines_scope on public.open_account_lines for all
  using (public.in_scope(tenant_id, branch_id))
  with check (public.in_scope(tenant_id, branch_id));

grant select, insert, update, delete on public.open_accounts to authenticated;
grant select, insert, update, delete on public.open_account_lines to authenticated;
