-- Integridad transaccional y trazabilidad 1-a-1 entre payable_payments y cash_movements.
-- 20261216000300_cash_payables_integrity.sql
-- Compatible con datos históricos existentes: enlaza de forma no destructiva los
-- movimientos de caja ya registrados y refuerza restricciones de unicidad e integridad.

-- 1. Clave única compuesta en cash_movements para FK multi-tenant desde payable_payments.
do $$
begin
  if not exists (
    select 1 from pg_constraint
     where conname = 'cash_movements_tenant_id_id_key'
       and conrelid = 'public.cash_movements'::regclass
  ) then
    alter table public.cash_movements
      add constraint cash_movements_tenant_id_id_key unique (tenant_id, id);
  end if;
end $$;

-- 2. Columna cash_movement_id en payable_payments para trazabilidad 1-a-1.
alter table public.payable_payments
  add column if not exists cash_movement_id uuid;

do $$
begin
  if not exists (
    select 1 from pg_constraint
     where conname = 'payable_payments_cash_movement_fkey'
       and conrelid = 'public.payable_payments'::regclass
  ) then
    alter table public.payable_payments
      add constraint payable_payments_cash_movement_fkey
      foreign key (tenant_id, cash_movement_id)
      references public.cash_movements (tenant_id, id);
  end if;
end $$;

-- 3. Backfill seguro y determinista de cash_movement_id para pagos históricos en EFECTIVO
--    que se registraron antes de esta migración con ref_type = 'PAYABLE'.
with ranked_payments as (
  select
    id,
    tenant_id,
    payable_id,
    cash_session_id,
    amount,
    row_number() over (
      partition by tenant_id, payable_id, cash_session_id, amount
      order by paid_at asc, id asc
    ) as rn
  from public.payable_payments
  where method = 'EFECTIVO'
    and cash_session_id is not null
    and cash_movement_id is null
),
ranked_movements as (
  select
    m.id,
    m.tenant_id,
    m.ref_id as payable_id,
    m.cash_session_id,
    m.amount,
    row_number() over (
      partition by m.tenant_id, m.ref_id, m.cash_session_id, m.amount
      order by m.created_at asc, m.id asc
    ) as rn
  from public.cash_movements m
  where m.ref_type = 'PAYABLE'
    and m.ref_id is not null
    and not exists (
      select 1 from public.payable_payments pp
       where pp.tenant_id = m.tenant_id
         and pp.cash_movement_id = m.id
    )
)
update public.payable_payments pp
   set cash_movement_id = rm.id
  from ranked_payments rp
  join ranked_movements rm
    on rm.tenant_id = rp.tenant_id
   and rm.payable_id = rp.payable_id
   and rm.cash_session_id = rp.cash_session_id
   and rm.amount = rp.amount
   and rm.rn = rp.rn
 where pp.id = rp.id
   and pp.cash_movement_id is null;

-- 4. Unicidad 1-a-1: un movimiento de caja solo puede vincularse a un pago CxP,
--    y un pago CxP (ref_type = 'PAYABLE_PAYMENT') solo puede generar un movimiento de caja.
create unique index if not exists uq_payable_payments_cash_movement
  on public.payable_payments (tenant_id, cash_movement_id)
  where cash_movement_id is not null;

create unique index if not exists uq_cash_movements_payable_payment
  on public.cash_movements (tenant_id, ref_type, ref_id)
  where ref_type = 'PAYABLE_PAYMENT' and ref_id is not null;

-- 5. Integridad en payable_payments:
--    - Todo pago en EFECTIVO requiere cash_session_id.
--    - Todo pago no-efectivo (TRANSFERENCIA / CHEQUE) no puede vincular sesión ni movimiento de caja.
do $$
begin
  if not exists (
    select 1 from pg_constraint
     where conname = 'payable_payments_cash_requires_session'
       and conrelid = 'public.payable_payments'::regclass
  ) then
    alter table public.payable_payments
      add constraint payable_payments_cash_requires_session
      check (method <> 'EFECTIVO' or cash_session_id is not null);
  end if;

  if not exists (
    select 1 from pg_constraint
     where conname = 'payable_payments_non_cash_no_session'
       and conrelid = 'public.payable_payments'::regclass
  ) then
    alter table public.payable_payments
      add constraint payable_payments_non_cash_no_session
      check (method = 'EFECTIVO' or (cash_session_id is null and cash_movement_id is null));
  end if;
end $$;
