-- NEXI Business Graph (Grafo de Contexto del Negocio por cliente y sede).
-- Almacena un mapa estructural y de relaciones (perfil operativo, sedes,
-- categorías, productos clave, proveedores->productos, afinidades de canasta y
-- ventanas pico) en PostgreSQL con aislamiento estricto RLS.
--
-- Nunca congela cifras de ventas del día como fuente de verdad: sirve para
-- contexto inmediato, reducción de rondas de herramientas y prompt caching.

create table public.nexi_business_graphs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid,
  scope_key text not null check (length(trim(scope_key)) between 1 and 64),
  version integer not null default 1 check (version >= 1),
  graph_json jsonb not null default '{}'::jsonb,
  prompt_summary text not null default '' check (length(prompt_summary) <= 4000),
  node_count integer not null default 0 check (node_count >= 0),
  edge_count integer not null default 0 check (edge_count >= 0),
  generated_at timestamptz not null default now(),
  expires_at timestamptz not null default (now() + interval '6 hours'),
  unique (tenant_id, scope_key),
  foreign key (tenant_id, branch_id)
    references public.branches (tenant_id, id) on delete cascade
);

create index nexi_business_graphs_tenant_expires_idx
  on public.nexi_business_graphs (tenant_id, expires_at desc);

alter table public.nexi_business_graphs enable row level security;

create policy nexi_business_graphs_isolation on public.nexi_business_graphs
  for all to authenticated
  using (
    tenant_id = public.current_tenant_id()
    and (branch_id is null or public.in_scope(tenant_id, branch_id))
  )
  with check (
    tenant_id = public.current_tenant_id()
    and (branch_id is null or public.in_scope(tenant_id, branch_id))
  );

grant select, insert, update, delete on public.nexi_business_graphs to authenticated;
