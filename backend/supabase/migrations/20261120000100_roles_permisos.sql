-- M21 Roles y permisos

insert into public.permissions (code, module, description) values
  ('costs:read', 'reports', 'Ver costos de compra y costo de ventas'),
  ('margins:read', 'reports', 'Ver márgenes y utilidad'),
  ('cash:see_expected', 'cash', 'Ver el efectivo esperado y la diferencia al cerrar caja')
on conflict (code) do update set description = excluded.description, module = excluded.module;

-- Permisos que se agregan
with rol as (
  select tima_id, tima_codigo from public.tbl_tipos_maestra
   where padre_id = (select tima_id from public.tbl_tipos_maestra where padre_id is null and tima_codigo = 'ROL')
)
insert into public.role_permissions (role_id, permission_code)
select rol.tima_id, v.code
  from rol
  join (values
    ('CAJERO',     'purchases:receive'),
    ('SUPERVISOR', 'purchases:receive'),
    ('SUPERVISOR', 'inventory:adjust_approve'),
    ('SUPERVISOR', 'cash:see_expected'),
    ('ADMIN_CAJA', 'cash:see_expected')
  ) v(rol, code) on v.rol = rol.tima_codigo
on conflict do nothing;

-- Permisos que se retiran
with rol as (
  select tima_id, tima_codigo from public.tbl_tipos_maestra
   where padre_id = (select tima_id from public.tbl_tipos_maestra where padre_id is null and tima_codigo = 'ROL')
)
delete from public.role_permissions rp
 using rol, (values
    ('CAJERO',     'pos:discount'),
    ('CAJERO',     'pos:custom_item'),
    ('SUPERVISOR', 'pos:discount'),
    ('ADMIN_CAJA', 'pos:discount'),
    ('ADMIN_CAJA', 'costs:read'),
    ('ADMIN_CAJA', 'margins:read'),
    ('BODEGA',     'inventory:adjust_approve')
 ) v(rol, code)
 where rp.role_id = rol.tima_id and rol.tima_codigo = v.rol and rp.permission_code = v.code;
