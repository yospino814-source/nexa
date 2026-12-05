-- Captura de facturas de proveedor (entrega 1).
-- Ver docs/diseno/captura-facturas-y-alertas.md y captura-facturas-contrato.md.
--
-- Un documento (foto, PDF o XML de la DIAN) se lee, se cruza con el catálogo
-- y queda POR_REVISAR. Al confirmarlo se crea, aprueba y recibe la compra en
-- una sola transacción, y se guarda la memoria del proveedor.

-- ------------------------------------------------------------------ estados
insert into public.tbl_tipos_maestra (tima_nombre, tima_codigo, padre_id)
select 'ESTADOS DE DOCUMENTO DE PROVEEDOR', 'DOC_PROVEEDOR', null
where not exists (
  select 1 from public.tbl_tipos_maestra where padre_id is null and tima_codigo = 'DOC_PROVEEDOR'
);

insert into public.tbl_tipos_maestra (tima_nombre, tima_codigo, padre_id)
select c.n, c.c, h.tima_id
  from (values ('Procesando', 'PROCESANDO'),
               ('Por revisar', 'POR_REVISAR'),
               ('Confirmado', 'CONFIRMADO'),
               ('Fallido', 'FALLIDO'),
               ('Descartado', 'DESCARTADO')) c(n, c)
 cross join (select tima_id from public.tbl_tipos_maestra
              where padre_id is null and tima_codigo = 'DOC_PROVEEDOR') h
on conflict (padre_id, tima_codigo) do nothing;

-- ------------------------------------------------------------- documentos
create table public.supplier_documents (
  id uuid primary key,
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  supplier_id uuid,
  source text not null check (source in ('FOTO', 'PDF', 'XML')),
  status_id integer not null references public.tbl_tipos_maestra(tima_id),
  file_sha256 text not null check (file_sha256 ~ '^[0-9a-f]{64}$'),
  cufe text,
  supplier_nit text,
  supplier_dv text,
  supplier_name_raw text,
  invoice_number text,
  issue_date date,
  subtotal numeric(14,2),
  tax_total numeric(14,2),
  total numeric(14,2),
  prices_include_tax boolean not null default false,
  extraction jsonb,
  model text,
  warnings text[] not null default '{}',
  error text,
  duplicate_of uuid,
  purchase_id uuid,
  attempts integer not null default 0,
  processing_since timestamptz,
  claimed_at timestamptz,
  created_by uuid not null,
  confirmed_by uuid,
  confirmed_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id),
  foreign key (tenant_id, supplier_id) references public.suppliers (tenant_id, id),
  foreign key (tenant_id, purchase_id) references public.purchase_receipts (tenant_id, id)
);

-- Duplicados: la misma huella, el mismo CUFE, o el mismo proveedor con el
-- mismo número ya confirmado.
create unique index supplier_documents_sha_uq
  on public.supplier_documents (tenant_id, file_sha256);
create unique index supplier_documents_cufe_uq
  on public.supplier_documents (tenant_id, cufe) where cufe is not null;
create unique index supplier_documents_confirmed_number_uq
  on public.supplier_documents (tenant_id, supplier_id, invoice_number)
  where purchase_id is not null and supplier_id is not null and invoice_number is not null;
create index supplier_documents_branch_idx
  on public.supplier_documents (branch_id, created_at desc);
create index supplier_documents_processing_idx
  on public.supplier_documents (processing_since) where claimed_at is null;

create table public.supplier_document_files (
  document_id uuid not null,
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  -- 0 = XML de origen (no se muestra); 1..n = páginas visibles.
  page integer not null check (page between 0 and 20),
  name text,
  mime text not null check (mime in ('image/jpeg', 'image/png', 'image/webp',
                                     'application/pdf', 'application/xml')),
  data bytea not null check (octet_length(data) between 1 and 8388608),
  created_at timestamptz not null default now(),
  primary key (document_id, page),
  foreign key (tenant_id, document_id) references public.supplier_documents (tenant_id, id) on delete cascade,
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id)
);

create table public.supplier_document_lines (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid not null,
  document_id uuid not null,
  line_no integer not null check (line_no > 0),
  raw_code text,
  raw_barcode text,
  raw_description text not null,
  qty numeric(14,4) not null check (qty >= 0),
  unit_raw text,
  pack_factor numeric(14,4) not null default 1 check (pack_factor > 0),
  unit_cost numeric(14,4),
  discount numeric(14,2) not null default 0,
  tax_rate numeric(5,2),
  icl_amount numeric(14,2) not null default 0,
  line_total numeric(14,2),
  product_id uuid,
  match_method text check (match_method in ('BARRAS', 'CODIGO_PROVEEDOR', 'MEMORIA', 'PARECIDO', 'MANUAL', 'NUEVO')),
  match_score numeric(4,2),
  suggestions jsonb not null default '[]',
  low_confidence text[] not null default '{}',
  unique (document_id, line_no),
  foreign key (tenant_id, document_id) references public.supplier_documents (tenant_id, id) on delete cascade,
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id),
  foreign key (tenant_id, product_id) references public.products (tenant_id, id) on delete set null (product_id)
);
create index supplier_document_lines_doc_idx on public.supplier_document_lines (document_id, line_no);

alter table public.supplier_documents enable row level security;
alter table public.supplier_document_files enable row level security;
alter table public.supplier_document_lines enable row level security;

create policy supplier_documents_isolation on public.supplier_documents for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy supplier_document_files_isolation on public.supplier_document_files for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));
create policy supplier_document_lines_isolation on public.supplier_document_lines for all to authenticated
  using (public.in_scope(tenant_id, branch_id)) with check (public.in_scope(tenant_id, branch_id));

grant select, insert, update, delete on public.supplier_documents, public.supplier_document_files,
  public.supplier_document_lines to authenticated;

-- ------------------------------------------------- memoria del proveedor
alter table public.supplier_products
  add column if not exists pack_factor numeric(14,4) not null default 1 check (pack_factor > 0),
  add column if not exists description_norm text,
  add column if not exists times_confirmed integer not null default 0;

create index if not exists supplier_products_code_idx
  on public.supplier_products (supplier_id, supplier_code) where supplier_code is not null;
create index if not exists supplier_products_desc_idx
  on public.supplier_products (supplier_id, description_norm) where description_norm is not null;

-- ------------------------------------------------- parecido por nombre
create schema if not exists extensions;
grant usage on schema extensions to authenticated;
create extension if not exists pg_trgm with schema extensions;
create index if not exists products_name_trgm_idx
  on public.products using gin (name extensions.gin_trgm_ops);

-- ------------------------------------------------- lectura en segundo plano
-- El proceso de lectura no tiene usuario: esta función le entrega los
-- documentos en PROCESANDO de todos los negocios y los aparta (claimed_at)
-- para que dos copias del backend no lean el mismo. Si el servidor se cae a
-- mitad de camino, el documento se muestra FALLIDO a los 3 minutos y se
-- puede reintentar.
create or replace function private.supplier_documents_claim(p_limit integer)
returns table (id uuid, tenant_id uuid, branch_id uuid)
language sql
volatile
security definer
set search_path = ''
as $$
  with due as (
    select d.id
      from public.supplier_documents d
     where d.status_id = public.tipo_id('DOC_PROVEEDOR', 'PROCESANDO')
       and d.claimed_at is null
       and d.processing_since > now() - interval '3 minutes'
     order by d.processing_since
     limit greatest(1, least(p_limit, 10))
     for update of d skip locked
  )
  update public.supplier_documents d
     set claimed_at = now(), attempts = d.attempts + 1
    from due
   where d.id = due.id
  returning d.id, d.tenant_id, d.branch_id
$$;
revoke all on function private.supplier_documents_claim(integer) from public, anon;
grant execute on function private.supplier_documents_claim(integer) to authenticated;
