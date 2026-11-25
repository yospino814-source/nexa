# Matriz de pruebas por rol (M20.1 actualizado con M21–M24)

El menú se filtra con `canOpen` en `frontend/lib/route-permissions.ts` sobre `frontend/lib/nav-items.ts`, y el inicio de cada rol se define con `homeFor(role)` en `frontend/lib/stores/session.ts`.

Como el proyecto frontend no utiliza corredor de pruebas propio (Jest/Vitest), esta tabla fija el comportamiento esperado sin agregar dependencias:

| Rol | Ítems visibles en menú (`label`) | Inicio (`homeFor`) | Reglas y restricciones adicionales |
|---|---|---|---|
| `DUENO` | `Panel`, `POS`, `Pedidos`, `Inventario`, `Compras`, `Ventas`, `Clientes`, `Cartera`*, `Marketing`, `Ajustes` | `/panel` | Acceso total (incluye `/configuracion/bodegas` si `uses_warehouses = true` y `/cartera` si `uses_credit = true`). |
| `ADMIN_CAJA` | `Panel`, `POS`, `Pedidos`, `Inventario`, `Compras`, `Ventas`, `Clientes`, `Cartera`*, `Marketing` | `/panel` | No tiene `settings:write` ni `users:manage`, ni `costs:read`, `margins:read`, `pos:discount`, `promotions:approve`. Ve `/marketing` con `promotions:propose`. |
| `SUPERVISOR` | `Panel`, `POS`, `Pedidos`, `Inventario`, `Compras`, `Ventas`, `Clientes`, `Cartera`*, `Marketing` | `/panel` | Ve `/marketing` por `promotions:propose` (M22); ve cuentas abiertas `/cuentas` y aprueba devoluciones/ajustes. No entra a `/configuracion`. |
| `CAJERO` | `POS`, `Pedidos`, `Ventas`, `Clientes`, `Cartera`* | `/pos` | También accede a `/cuentas` (`pos:order`). Bloqueado en `/panel`, `/inventario`, `/compras`, `/marketing`, `/configuracion`. |
| `BODEGA` | `Inventario`, `Compras` | `/inventario` | Bloqueado en `/pos`, `/ventas`, `/panel`, `/clientes`, `/marketing`, `/configuracion`. |
| `MESERO` | Sin menú lateral de administración; opera `/cuentas` | `/cuentas` | Tiene `pos:order` y `pos:collect_open` (M23). Bloqueado en `/panel`, `/pos`, `/caja`, `/configuracion`. |
| `COCINA` / `REPARTIDOR` | Ninguno (pantalla "Tu rol todavía no tiene pantallas") | `/panel` | Roles pausados para la salida; no se permiten invitar en `/configuracion/usuarios`. |

*\* `Cartera` solo aparece si la sucursal tiene `features.uses_credit = true`. `/configuracion/bodegas` solo se abre si `features.uses_warehouses = true`.*
