-- Tarea 1 DIAN: permisos de fiscal_artifacts, unicidad de resoluciones activas,
-- sincronización de document_sequences con tipos DIAN (FEV_01 / DEE_POS_20 / CONTINGENCIA)
-- y actualización de private.fiscal_claim_due para leer fiscal_issuers.emission_mode y lease_expires_at.

-- 1. Permitir UPSERT (ON CONFLICT DO UPDATE) en fiscal_artifacts desde el pool de aplicación.
grant update on public.fiscal_artifacts to authenticated;

-- 2. Garantizar a lo sumo una resolución activa por (branch_id, doc_type) bajo concurrencia.
drop index if exists public.fiscal_resolutions_branch_doc_idx;
create unique index if not exists uq_fiscal_resolutions_active_branch_doc
  on public.fiscal_resolutions (branch_id, doc_type)
  where active;

-- 3. Extender document_sequences con tipos DIAN y límites inferiores de rango/vigencia.
alter table public.document_sequences
  add column if not exists range_from bigint check (range_from is null or range_from >= 1),
  add column if not exists valid_from date;

alter table public.document_sequences
  drop constraint if exists document_sequences_doc_type_check;
alter table public.document_sequences
  add constraint document_sequences_doc_type_check
  check (doc_type in (
    'POS', 'VENTA', 'DEVOLUCION', 'COMPRA', 'SEPARADO',
    'COTIZACION', 'ACUERDO_PAGO', 'TRASLADO', 'GASTO', 'RUTA',
    'FEV_01', 'DEE_POS_20', 'CONTINGENCIA_03', 'CONTINGENCIA_04'
  ));

-- 4. Actualizar private.fiscal_claim_due para reclamar documentos de emisores con
--    fiscal_issuers.emission_mode IN ('HABILITACION', 'PRODUCCION') (además de modo SIMULADO en pruebas)
--    y respetar/actualizar lease_expires_at.
create or replace function private.fiscal_claim_due(p_limit integer)
returns table (id uuid, tenant_id uuid, branch_id uuid)
language sql
volatile
security definer
set search_path = ''
as $$
  with due as (
    select f.id
      from public.fiscal_documents f
     where f.status_id in (public.tipo_id('DOCF', 'PENDIENTE'), public.tipo_id('DOCF', 'EN_PROCESO'))
       and f.next_attempt_at <= now()
       and (f.lease_expires_at is null or f.lease_expires_at <= now())
       and f.attempts < 12
       and (
         exists (
           select 1
             from public.fiscal_issuers fi
            where fi.tenant_id = f.tenant_id
              and fi.emission_mode in ('HABILITACION', 'PRODUCCION')
         )
         or exists (
           select 1
             from public.fiscal_settings s
            where s.branch_id = f.branch_id
              and s.enabled
         )
       )
     order by f.next_attempt_at
     limit greatest(1, least(p_limit, 50))
     for update of f skip locked
  )
  update public.fiscal_documents f
     set next_attempt_at = now() + interval '2 minutes',
         lease_expires_at = now() + interval '2 minutes'
    from due
   where f.id = due.id
  returning f.id, f.tenant_id, f.branch_id
$$;
revoke all on function private.fiscal_claim_due(integer) from public, anon;
grant execute on function private.fiscal_claim_due(integer) to authenticated;
