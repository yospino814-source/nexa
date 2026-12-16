-- Etapa 0 + Etapa 1: Fundamentos del motor fiscal directo DIAN (FEV 01 y DEE POS 20).
-- Migración aditiva: conserva intactos todos los documentos fiscales históricos (ACEPTADO) y consecutivos.

-- T-24 (parte BD) DIFERIDO a T-08: el worker (process_due) ejecuta private.fiscal_claim_due con el pool
-- de la aplicacion (rol authenticated). Revocarlo sin darle al worker su propia conexion lo rompe.

-- ============================================================================
-- T-01: Emisores fiscales por negocio (software DIAN, ambiente y datos RUT)
-- ============================================================================
create table if not exists public.fiscal_issuers (
  tenant_id uuid primary key references public.tenants(id) on delete cascade,
  software_id text,
  software_pin_enc bytea,
  software_pin_nonce bytea,
  test_set_id text,
  emission_mode text not null default 'DISABLED'
    check (emission_mode in ('DISABLED', 'HABILITACION', 'PRODUCCION')),
  -- Responsabilidades fiscales DIAN Tabla 13.2.6.1 (ej. {'O-48'} o {'R-99-PN'})
  fiscal_responsibilities text[] not null default array['R-99-PN']::text[],
  -- Código municipio DANE (5 dígitos, ej. '11001') y departamento (2 dígitos, ej. '11')
  municipality_code text check (municipality_code is null or municipality_code ~ '^[0-9]{5}$'),
  department_code text check (department_code is null or department_code ~ '^[0-9]{2}$'),
  commercial_registry text,
  address text,
  email text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

alter table public.fiscal_issuers enable row level security;
drop policy if exists fiscal_issuers_isolation on public.fiscal_issuers;
create policy fiscal_issuers_isolation on public.fiscal_issuers for all to authenticated
  using (tenant_id = public.current_tenant_id())
  with check (tenant_id = public.current_tenant_id());
grant select, insert, update, delete on public.fiscal_issuers to authenticated;

-- ============================================================================
-- T-01 + T-14: Resoluciones de numeración DIAN (FEV 01, DEE POS 20, Contingencias)
-- ============================================================================
create table if not exists public.fiscal_resolutions (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  doc_type text not null
    check (doc_type in ('FEV_01', 'DEE_POS_20', 'CONTINGENCIA_03', 'CONTINGENCIA_04')),
  resolution_number text not null check (resolution_number ~ '^[0-9]+$'),
  prefix text not null check (prefix ~ '^[A-Z0-9]{1,4}$'),
  range_from bigint not null check (range_from > 0),
  range_to bigint not null check (range_to >= range_from),
  valid_from date not null,
  valid_until date not null check (valid_until >= valid_from),
  -- Clave técnica DIAN (requerida para FEV_01; nula en DEE_POS_20)
  technical_key text,
  active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete cascade
);

create index if not exists fiscal_resolutions_branch_doc_idx
  on public.fiscal_resolutions (branch_id, doc_type) where active;

alter table public.fiscal_resolutions enable row level security;
drop policy if exists fiscal_resolutions_isolation on public.fiscal_resolutions;
create policy fiscal_resolutions_isolation on public.fiscal_resolutions for all to authenticated
  using (public.in_scope(tenant_id, branch_id))
  with check (public.in_scope(tenant_id, branch_id));
grant select, insert, update, delete on public.fiscal_resolutions to authenticated;

-- ============================================================================
-- T-01 + T-06: Bóveda cifrada de certificados digitales .p12/.pfx por emisor
-- ============================================================================
create table if not exists public.fiscal_certificates (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  environment text not null check (environment in ('HABILITACION', 'PRODUCCION')),
  p12_ciphertext bytea not null,
  passphrase_enc bytea not null,
  nonce bytea not null,
  thumbprint_sha256 text not null check (thumbprint_sha256 ~ '^[0-9a-fA-F]{64}$'),
  subject_cn text not null,
  issuer_cn text,
  valid_from timestamptz not null,
  valid_until timestamptz not null check (valid_until > valid_from),
  active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create unique index if not exists fiscal_certificates_active_env_idx
  on public.fiscal_certificates (tenant_id, environment) where active;

alter table public.fiscal_certificates enable row level security;
drop policy if exists fiscal_certificates_isolation on public.fiscal_certificates;
create policy fiscal_certificates_isolation on public.fiscal_certificates for all to authenticated
  using (tenant_id = public.current_tenant_id())
  with check (tenant_id = public.current_tenant_id());
grant select, insert, update, delete on public.fiscal_certificates to authenticated;

-- ============================================================================
-- T-01: Bitácora inmutable de intentos de transmisión SOAP ante la DIAN
-- ============================================================================
create table if not exists public.fiscal_transmission_attempts (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  fiscal_document_id uuid not null references public.fiscal_documents(id) on delete cascade,
  soap_action text not null,
  track_id text,
  http_status integer,
  dian_status_code text,
  dian_status_message text,
  response_xml_sha256 text,
  created_at timestamptz not null default now()
);

create index if not exists fiscal_transmission_attempts_doc_idx
  on public.fiscal_transmission_attempts (fiscal_document_id, created_at desc);

alter table public.fiscal_transmission_attempts enable row level security;
drop policy if exists fiscal_transmission_attempts_isolation on public.fiscal_transmission_attempts;
create policy fiscal_transmission_attempts_isolation on public.fiscal_transmission_attempts for all to authenticated
  using (tenant_id = public.current_tenant_id())
  with check (tenant_id = public.current_tenant_id());
grant select, insert on public.fiscal_transmission_attempts to authenticated;

-- ============================================================================
-- T-02 + T-14: Snapshot fiscal inmutable y código de documento DIAN
-- ============================================================================
alter table public.fiscal_documents
  add column if not exists snapshot_json jsonb,
  add column if not exists snapshot_version smallint not null default 1,
  add column if not exists dian_doc_code text
    check (dian_doc_code is null or dian_doc_code in ('01', '20', '91', '92', '94', '03', '04', 'INTERNAL'));

-- ============================================================================
-- T-03: Código tributario DIAN (Tabla 13.2.2) en productos y líneas de venta
-- ============================================================================
alter table public.products
  add column if not exists tax_code text not null default '01'
    check (tax_code in ('01', '02', '03', '04', '22', 'ZZ'));

alter table public.order_items
  add column if not exists tax_code text not null default '01'
    check (tax_code in ('01', '02', '03', '04', '22', 'ZZ'));