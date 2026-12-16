-- Etapa 3: Lease idempotente con TrackId (T-08), contingencias DIAN 03/04 (T-18),
-- conservación documental local/VPS con SHA-256 y cola de entrega por correo (T-09).

-- T-08 + T-18: Campos de estado SOAP, TrackId, lease y contingencia en fiscal_documents
alter table public.fiscal_documents
  add column if not exists track_id text,
  add column if not exists dian_status_code text,
  add column if not exists dian_status_message text,
  add column if not exists lease_expires_at timestamptz,
  add column if not exists contingency_code text
    check (contingency_code is null or contingency_code in ('03', '04'));

create index if not exists fiscal_documents_track_id_idx
  on public.fiscal_documents (track_id) where track_id is not null;

-- T-09: Conservación documental verificable por SHA-256 (Art. 64 Res. 000165/2023 y Art. 632 E.T.)
create table if not exists public.fiscal_artifacts (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  fiscal_document_id uuid not null references public.fiscal_documents(id) on delete cascade,
  kind text not null
    check (kind in ('SIGNED_XML', 'APPLICATION_RESPONSE', 'ATTACHED_DOCUMENT', 'PDF', 'HTML_TICKET')),
  storage_key text not null,
  sha256 text not null check (sha256 ~ '^[0-9a-fA-F]{64}$'),
  byte_size bigint not null check (byte_size >= 0),
  created_at timestamptz not null default now(),
  unique (fiscal_document_id, kind)
);

alter table public.fiscal_artifacts enable row level security;
drop policy if exists fiscal_artifacts_isolation on public.fiscal_artifacts;
create policy fiscal_artifacts_isolation on public.fiscal_artifacts for all to authenticated
  using (tenant_id = public.current_tenant_id())
  with check (tenant_id = public.current_tenant_id());
grant select, insert on public.fiscal_artifacts to authenticated;

-- T-09: Cola de entrega electrónica al adquirente (desacoplada de la caja y reintentable)
create table if not exists public.fiscal_deliveries (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  fiscal_document_id uuid not null references public.fiscal_documents(id) on delete cascade,
  recipient_email text not null,
  status text not null default 'PENDIENTE'
    check (status in ('PENDIENTE', 'ENVIADO', 'FALLIDO')),
  attempts integer not null default 0,
  last_error text,
  sent_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index if not exists fiscal_deliveries_queue_idx
  on public.fiscal_deliveries (status, created_at) where status = 'PENDIENTE';

alter table public.fiscal_deliveries enable row level security;
drop policy if exists fiscal_deliveries_isolation on public.fiscal_deliveries;
create policy fiscal_deliveries_isolation on public.fiscal_deliveries for all to authenticated
  using (tenant_id = public.current_tenant_id())
  with check (tenant_id = public.current_tenant_id());
grant select, insert, update on public.fiscal_deliveries to authenticated;