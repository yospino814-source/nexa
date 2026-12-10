-- Módulo Domicilios P0 (MVP operativo):
-- configuración por sede, zonas y tarifas, domiciliarios y turnos,
-- entregas con máquina de estados y bloqueo optimista, eventos append-only,
-- pruebas de entrega, recaudos contraentrega (COD) y cierres de liquidación.
--
-- Compatible con PostgreSQL 17 estándar (sin requerir PostGIS en P0;
-- las zonas guardan polígonos opcionales en jsonb para migrar a mapa en P1).

-- ------------------------------------------------------------------ 1. Rol y permisos

insert into public.tbl_tipos_maestra (tima_nombre, tima_codigo, padre_id)
select 'Domiciliario', 'DOMICILIARIO', h.tima_id
  from public.tbl_tipos_maestra h
 where h.padre_id is null and h.tima_codigo = 'ROL'
on conflict (padre_id, tima_codigo) do nothing;

insert into public.permissions (code, module, description) values
  ('delivery:read',     'delivery', 'Ver entregas, zonas, tarifas y domiciliarios'),
  ('delivery:manage',   'delivery', 'Configurar domicilios, zonas, tarifas y domiciliarios'),
  ('delivery:dispatch', 'delivery', 'Crear entregas, asignar domiciliarios y gestionar despacho'),
  ('delivery:courier',  'delivery', 'Operar turno propio y entregar pedidos asignados'),
  ('delivery:cash',     'delivery', 'Registrar recaudos contraentrega y cerrar liquidaciones')
on conflict (code) do update
  set description = excluded.description,
      module      = excluded.module;

with rol as (
  select tima_id, tima_codigo
    from public.tbl_tipos_maestra
   where padre_id = (
     select tima_id from public.tbl_tipos_maestra
      where padre_id is null and tima_codigo = 'ROL'
   )
)
insert into public.role_permissions (role_id, permission_code)
select rol.tima_id, v.code
  from rol
  join (values
    ('ADMIN_CAJA',   'delivery:read'),
    ('ADMIN_CAJA',   'delivery:manage'),
    ('ADMIN_CAJA',   'delivery:dispatch'),
    ('ADMIN_CAJA',   'delivery:courier'),
    ('ADMIN_CAJA',   'delivery:cash'),
    ('SUPERVISOR',   'delivery:read'),
    ('SUPERVISOR',   'delivery:manage'),
    ('SUPERVISOR',   'delivery:dispatch'),
    ('SUPERVISOR',   'delivery:courier'),
    ('SUPERVISOR',   'delivery:cash'),
    ('CAJERO',       'delivery:read'),
    ('CAJERO',       'delivery:dispatch'),
    ('CAJERO',       'delivery:cash'),
    ('DOMICILIARIO', 'delivery:courier')
  ) v(rol, code) on v.rol = rol.tima_codigo
on conflict do nothing;

-- ------------------------------------------------------------------ 2. Configuración por sede

create table public.delivery_settings (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  enabled boolean not null default true,
  dispatch_mode text not null default 'MANUAL'
    check (dispatch_mode in ('MANUAL', 'SUGGESTED', 'AUTOMATIC')),
  fleet_mode text not null default 'OWN'
    check (fleet_mode in ('OWN', 'EXTERNAL', 'MIXED')),
  require_proof text not null default 'NONE'
    check (require_proof in ('NONE', 'NOTE', 'OTP')),
  max_open_deliveries integer not null default 3 check (max_open_deliveries between 1 and 50),
  default_fee numeric(12,2) not null default 0 check (default_fee >= 0),
  free_delivery_from numeric(12,2) check (free_delivery_from is null or free_delivery_from >= 0),
  opens_at time not null default '08:00',
  closes_at time not null default '22:00',
  next_job_number integer not null default 1 check (next_job_number > 0),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, branch_id),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade
);

-- ------------------------------------------------------------------ 3. Zonas y tarifas

create table public.delivery_zones (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  name text not null check (length(trim(name)) between 1 and 80),
  active boolean not null default true,
  priority integer not null default 100,
  fee numeric(12,2) not null default 0 check (fee >= 0),
  min_order numeric(12,2) not null default 0 check (min_order >= 0),
  free_from numeric(12,2) check (free_from is null or free_from >= 0),
  eta_min integer not null default 20 check (eta_min >= 0),
  eta_max integer not null default 45 check (eta_max >= eta_min),
  neighborhoods text[] not null default '{}',
  coverage_geojson jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (branch_id, name),
  unique (tenant_id, id),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade
);
create index delivery_zones_branch_active_idx
  on public.delivery_zones (tenant_id, branch_id, active, priority);

-- ------------------------------------------------------------------ 4. Domiciliarios y turnos

create table public.delivery_couriers (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  user_id uuid references public.users(id) on delete set null,
  display_name text not null check (length(trim(display_name)) between 1 and 80),
  phone text check (phone is null or length(trim(phone)) between 5 and 30),
  vehicle_type text not null default 'MOTORCYCLE'
    check (vehicle_type in ('MOTORCYCLE', 'BICYCLE', 'CAR', 'WALKING', 'OTHER')),
  vehicle_plate text check (vehicle_plate is null or length(trim(vehicle_plate)) <= 20),
  commission_pct numeric(5,2) not null default 0 check (commission_pct between 0 and 100),
  commission_fixed numeric(12,2) not null default 0 check (commission_fixed >= 0),
  active boolean not null default true,
  allowed_branch_ids uuid[] not null default '{}',
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id)
);
create unique index delivery_couriers_tenant_user_uq
  on public.delivery_couriers (tenant_id, user_id) where user_id is not null;
create index delivery_couriers_tenant_active_idx
  on public.delivery_couriers (tenant_id, active);

create table public.delivery_courier_shifts (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  courier_id uuid not null,
  status text not null default 'ACTIVE'
    check (status in ('ACTIVE', 'PAUSED', 'CLOSED')),
  started_at timestamptz not null default now(),
  ended_at timestamptz,
  close_reason text,
  created_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, courier_id) references public.delivery_couriers (tenant_id, id) on delete cascade
);
create unique index delivery_courier_shifts_open_uq
  on public.delivery_courier_shifts (tenant_id, courier_id) where status in ('ACTIVE', 'PAUSED');
create index delivery_courier_shifts_branch_idx
  on public.delivery_courier_shifts (tenant_id, branch_id, status);

-- ------------------------------------------------------------------ 5. Entregas (jobs), asignaciones y eventos

create table public.delivery_jobs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  code text not null,
  source_order_id uuid,
  source_channel text not null default 'MANUAL'
    check (source_channel in ('POS', 'WHATSAPP', 'PHONE', 'WEB', 'MANUAL')),
  status text not null default 'WAITING_FOR_ASSIGNMENT'
    check (status in (
      'CREATED', 'WAITING_FOR_ASSIGNMENT', 'ASSIGNED', 'ACCEPTED', 'PICKED_UP',
      'IN_TRANSIT', 'ARRIVED', 'DELIVERED', 'DELIVERY_FAILED', 'RETURNING',
      'RETURNED_TO_STORE', 'ON_HOLD', 'CANCELLED'
    )),
  delivery_type text not null default 'IMMEDIATE'
    check (delivery_type in ('IMMEDIATE', 'SCHEDULED', 'PICKUP')),
  customer_name text not null check (length(trim(customer_name)) between 1 and 120),
  customer_phone text check (customer_phone is null or length(trim(customer_phone)) <= 30),
  address_text text not null check (length(trim(address_text)) between 1 and 280),
  neighborhood text,
  address_reference text,
  zone_id uuid,
  order_total numeric(12,2) not null default 0 check (order_total >= 0),
  delivery_fee numeric(12,2) not null default 0 check (delivery_fee >= 0),
  cod_expected numeric(12,2) not null default 0 check (cod_expected >= 0),
  assigned_courier_id uuid,
  otp_code text check (otp_code is null or length(otp_code) between 4 and 8),
  instructions text,
  idempotency_key text not null,
  version integer not null default 1 check (version > 0),
  created_by uuid references public.users(id) on delete set null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  delivered_at timestamptz,
  unique (branch_id, code),
  unique (tenant_id, id),
  unique (tenant_id, idempotency_key),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, zone_id) references public.delivery_zones (tenant_id, id) on delete set null (zone_id),
  foreign key (tenant_id, assigned_courier_id) references public.delivery_couriers (tenant_id, id) on delete set null (assigned_courier_id)
);
create unique index delivery_jobs_source_order_uq
  on public.delivery_jobs (tenant_id, source_order_id) where source_order_id is not null;
create index delivery_jobs_board_idx
  on public.delivery_jobs (tenant_id, branch_id, status, created_at desc);
create index delivery_jobs_courier_idx
  on public.delivery_jobs (tenant_id, assigned_courier_id, status);

create table public.delivery_assignments (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  delivery_job_id uuid not null,
  courier_id uuid not null,
  assigned_by_user_id uuid references public.users(id) on delete set null,
  assignment_mode text not null default 'MANUAL'
    check (assignment_mode in ('MANUAL', 'SUGGESTED', 'AUTOMATIC')),
  status text not null default 'OFFERED'
    check (status in ('OFFERED', 'ACCEPTED', 'REJECTED', 'REVOKED', 'COMPLETED')),
  note text,
  assigned_at timestamptz not null default now(),
  responded_at timestamptz,
  ended_at timestamptz,
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, delivery_job_id) references public.delivery_jobs (tenant_id, id) on delete cascade,
  foreign key (tenant_id, courier_id) references public.delivery_couriers (tenant_id, id) on delete cascade
);
create index delivery_assignments_job_idx
  on public.delivery_assignments (tenant_id, delivery_job_id, assigned_at desc);

create table public.delivery_status_events (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  delivery_job_id uuid not null,
  from_status text,
  to_status text not null,
  actor_user_id uuid references public.users(id) on delete set null,
  reason_code text,
  note text,
  occurred_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, delivery_job_id) references public.delivery_jobs (tenant_id, id) on delete cascade
);
create index delivery_status_events_job_idx
  on public.delivery_status_events (tenant_id, delivery_job_id, occurred_at asc);

create table public.delivery_proofs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  delivery_job_id uuid not null,
  proof_type text not null check (proof_type in ('OTP', 'NOTE', 'PHOTO', 'SIGNATURE')),
  otp_verified boolean,
  note text,
  object_key text,
  captured_by_user_id uuid references public.users(id) on delete set null,
  captured_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, delivery_job_id) references public.delivery_jobs (tenant_id, id) on delete cascade
);
create index delivery_proofs_job_idx
  on public.delivery_proofs (tenant_id, delivery_job_id, captured_at asc);

-- ------------------------------------------------------------------ 6. Recaudo contraentrega (COD) y cierres

create table public.delivery_cash_movements (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  courier_id uuid not null,
  delivery_job_id uuid,
  movement_type text not null check (movement_type in (
    'COLLECTED_FROM_CUSTOMER', 'CHANGE_GIVEN', 'TIP_COLLECTED',
    'CASH_HANDED_TO_REGISTER', 'ADJUSTMENT'
  )),
  amount numeric(12,2) not null,
  reference text,
  recorded_by_user_id uuid references public.users(id) on delete set null,
  settlement_id uuid,
  occurred_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, courier_id) references public.delivery_couriers (tenant_id, id) on delete cascade,
  foreign key (tenant_id, delivery_job_id) references public.delivery_jobs (tenant_id, id) on delete set null (delivery_job_id)
);
create index delivery_cash_movements_courier_idx
  on public.delivery_cash_movements (tenant_id, courier_id, settlement_id, occurred_at desc);

create table public.delivery_settlements (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  courier_id uuid not null,
  shift_id uuid references public.delivery_courier_shifts(id) on delete set null,
  status text not null default 'CLOSED' check (status in ('OPEN', 'CLOSED')),
  jobs_delivered integer not null default 0 check (jobs_delivered >= 0),
  expected_cash numeric(12,2) not null default 0,
  counted_cash numeric(12,2) not null default 0,
  commission_total numeric(12,2) not null default 0,
  tips_total numeric(12,2) not null default 0,
  difference numeric(12,2) not null default 0,
  closed_by_user_id uuid references public.users(id) on delete set null,
  closed_at timestamptz not null default now(),
  note text,
  created_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade,
  foreign key (tenant_id, courier_id) references public.delivery_couriers (tenant_id, id) on delete cascade
);
create index delivery_settlements_branch_idx
  on public.delivery_settlements (tenant_id, branch_id, created_at desc);

alter table public.delivery_cash_movements
  add constraint delivery_cash_movements_settlement_fk
  foreign key (settlement_id) references public.delivery_settlements(id) on delete set null;

-- ------------------------------------------------------------------ 7. RLS y permisos de esquema

alter table public.delivery_settings enable row level security;
alter table public.delivery_zones enable row level security;
alter table public.delivery_couriers enable row level security;
alter table public.delivery_courier_shifts enable row level security;
alter table public.delivery_jobs enable row level security;
alter table public.delivery_assignments enable row level security;
alter table public.delivery_status_events enable row level security;
alter table public.delivery_proofs enable row level security;
alter table public.delivery_cash_movements enable row level security;
alter table public.delivery_settlements enable row level security;

create policy delivery_settings_isolation on public.delivery_settings for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_zones_isolation on public.delivery_zones for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_couriers_isolation on public.delivery_couriers for all to authenticated
  using (tenant_id = public.current_tenant_id()) with check (tenant_id = public.current_tenant_id());
create policy delivery_courier_shifts_isolation on public.delivery_courier_shifts for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_jobs_isolation on public.delivery_jobs for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_assignments_isolation on public.delivery_assignments for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_status_events_isolation on public.delivery_status_events for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_proofs_isolation on public.delivery_proofs for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_cash_movements_isolation on public.delivery_cash_movements for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy delivery_settlements_isolation on public.delivery_settlements for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));

grant select, insert, update, delete on
  public.delivery_settings,
  public.delivery_zones,
  public.delivery_couriers,
  public.delivery_courier_shifts,
  public.delivery_jobs,
  public.delivery_assignments,
  public.delivery_status_events,
  public.delivery_proofs,
  public.delivery_cash_movements,
  public.delivery_settlements
to authenticated;
