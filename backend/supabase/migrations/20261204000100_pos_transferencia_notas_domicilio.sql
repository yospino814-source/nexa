-- POS del diseño definitivo:
-- 1. Medio de pago TRANSFERENCIA (aparte de QR = "Nequi / QR").
-- 2. Observaciones por pedido y por línea: se usan las columnas `notes` que
--    ya tienen `orders` y `order_items`; el backend limita a 280 caracteres.
-- 3. Domicilios cobrados en el POS: `whatsapp_orders` pasa a servir a los dos
--    canales (WHATSAPP y POS) para que el tablero de domicilios los muestre
--    juntos.

-- 1. Transferencia bancaria (Bancolombia, Davivienda, etc.).
insert into public.tbl_tipos_maestra (tima_nombre, tima_codigo, padre_id)
select 'Transferencia', 'TRANSFERENCIA', h.tima_id from public.tbl_tipos_maestra h
where h.padre_id is null and h.tima_codigo = 'PAGO'
on conflict (padre_id, tima_codigo) do nothing;

-- 3. Pedidos de domicilio de los dos canales.
alter table public.whatsapp_orders
  add column if not exists channel text not null default 'WHATSAPP',
  -- Teléfono que anotó el cajero en el POS (texto libre; WhatsApp usa wa_phone).
  add column if not exists contact_phone text,
  -- Observación del pedido (la misma de la venta en el POS).
  add column if not exists note text;

alter table public.whatsapp_orders
  alter column conversation_id drop not null,
  alter column wa_phone drop not null;

alter table public.whatsapp_orders
  add constraint whatsapp_orders_channel_check check (channel in ('WHATSAPP', 'POS')),
  -- Un pedido de WhatsApp siempre viene de una conversación y un número.
  add constraint whatsapp_orders_channel_origin_check check (
    channel <> 'WHATSAPP' or (conversation_id is not null and wa_phone is not null)),
  -- Un pedido del POS ya está cobrado y amarrado a su venta.
  add constraint whatsapp_orders_pos_sale_check check (
    channel <> 'POS' or (sale_id is not null and payment_method = 'POS' and payment_status = 'PAGADO')),
  add constraint whatsapp_orders_contact_phone_check check (
    contact_phone is null or length(contact_phone) between 1 and 30),
  add constraint whatsapp_orders_note_check check (note is null or length(note) <= 280);

-- 'POS' = ya cobrado en el POS con la venta `sale_id`.
alter table public.whatsapp_orders drop constraint if exists whatsapp_orders_payment_method_check;
alter table public.whatsapp_orders
  add constraint whatsapp_orders_payment_method_check
  check (payment_method in ('LINK', 'EFECTIVO', 'DATAFONO', 'POS'));

-- Una venta del POS genera a lo sumo un domicilio (los reintentos no duplican).
create unique index if not exists whatsapp_orders_pos_sale_idx
  on public.whatsapp_orders (sale_id) where channel = 'POS';
