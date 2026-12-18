-- Tarea 5 DIAN: cola idempotente y con reintentos para entrega electrónica por correo
-- (fiscal_deliveries) y función de reclamo seguro para el worker de notificaciones.

alter table public.fiscal_deliveries
  add column if not exists next_attempt_at timestamptz not null default now();

create unique index if not exists uq_fiscal_deliveries_document
  on public.fiscal_deliveries (fiscal_document_id);

drop index if exists public.fiscal_deliveries_queue_idx;
create index if not exists fiscal_deliveries_queue_idx
  on public.fiscal_deliveries (next_attempt_at, created_at)
  where status = 'PENDIENTE';

create or replace function private.fiscal_claim_deliveries(p_limit integer default 20)
returns table (
  id uuid,
  tenant_id uuid,
  fiscal_document_id uuid,
  recipient_email text,
  attempts integer
)
language sql
volatile
security definer
set search_path = public, pg_temp
as $$
  with due as (
    select d.id
      from public.fiscal_deliveries d
     where d.status = 'PENDIENTE'
       and d.next_attempt_at <= now()
       and d.attempts < 6
     order by d.next_attempt_at asc, d.created_at asc
     limit greatest(1, least(p_limit, 50))
     for update of d skip locked
  )
  update public.fiscal_deliveries d
     set next_attempt_at = now() + interval '5 minutes',
         updated_at = now()
    from due
   where d.id = due.id
  returning d.id, d.tenant_id, d.fiscal_document_id, d.recipient_email, d.attempts
$$;

revoke all on function private.fiscal_claim_deliveries(integer) from public, anon;
grant execute on function private.fiscal_claim_deliveries(integer) to authenticated;
