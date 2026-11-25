# Guion manual de pruebas por rol contra Supabase (M20.3)

Usar la contraseña general de prueba configurada en Supabase para las cuentas listadas en `backend/docs/notas_proyecto/05_Registro_Datos_de_Prueba.md`.

| Paso | Rol | Qué hace (textos exactos) | Qué debe pasar | Qué NO debe pasar |
|---|---|---|---|---|
| 1 | `DUENO` | Ingresa con `dueno@nexa.app`, revisa menú lateral y entra a `Ajustes` (`/configuracion/negocio`). En la tarjeta **Mi PIN** crea su PIN (4–6 números) con **Crear PIN / Cambiar PIN**. | Entra a `/panel`. Ve todo el menú habilitado y guarda su PIN correctamente. | No debe fallar al guardar ni quedar visible el PIN en texto plano. |
| 2 | `DUENO` | Entra a `Marketing` (`/marketing/promociones`) -> **Nueva promoción** -> crea promoción en borrador y luego pulsa **Activar** llenando **Termina el** con fecha futura. | La promoción pasa a estado **Activa** con `approved_by` registrado. | No debe permitir activar sin fecha **Termina el** ni con fecha pasada. |
| 3 | `ADMIN_CAJA` | Ingresa con `caja@nexa.app`. Abre `/marketing/promociones`, crea o edita una promoción. | Ve el botón **Pedir aprobación** y la etiqueta **Esperando al dueño**. No ve márgenes ni costos en `Panel` o `Ventas`. | No debe ver **Activar** ni poder acceder a `/configuracion/negocio`. |
| 4 | `CAJERO` | Ingresa con `cajero@nexa.app`. Inicia en `/pos`. En `/caja` pulsa **Abrir turno con ...**. Vende un producto, selecciona línea y pulsa el botón `%` (`F6`) para aplicar descuento manual. | Se abre el diálogo **Autorización del dueño** pidiendo el PIN del dueño. Con PIN erróneo muestra error (y bloquea al 5.º intento); con PIN correcto aplica y completa la venta. | No debe llegar a `/panel` ni a `/configuracion` escribiendo la URL a mano. En cierre de caja ciego no ve el esperado. |
| 5 | `CAJERO` | En `Ventas` (`/ordenes`), selecciona la venta recién hecha y pulsa **Devolver** (`Devolver productos`). | La solicitud queda en estado `PENDIENTE` (si `refund_requires_approval` está activo). | No debe sacar dinero de caja hasta que sea aprobada. |
| 6 | `SUPERVISOR` | Ingresa con `supervisor@nexa.app` (sin turno propio). Abre `Ventas` -> pestaña de devoluciones y aprueba la devolución pendiente del cajero. | La devolución pasa a `APROBADA` y descuenta el dinero del turno abierto del **cajero**. | No debe crear un movimiento de caja a nombre del supervisor ni entrar a `/configuracion`. |
| 7 | `BODEGA` | Ingresa con `bodega@nexa.app`. Inicia en `/inventario`. Recibe una compra aprobada y crea un ajuste de inventario. | El ajuste queda pendiente si supera el umbral. | No debe llegar a `/pos`, `/ventas` ni aprobar sus propios ajustes elevados. |
| 8 | `MESERO` | Ingresa con `mesero@nexa.app`. Inicia en `/cuentas`. Pulsa **Nueva cuenta**, elige mesa (si `uses_tables` está encendido), agrega productos y cobra o reporta no pago. | Opera `/cuentas` sin ver "Tu rol todavía no tiene pantallas". Si cobra con una caja abierta única, el pago entra a esa caja. | No debe ver el indicador de caja del topbar ni resolver cuentas `NO_PAGO`. |
| 9 | `DUENO` | Entra a `Ajustes` -> **Registro de auditoría** (`/configuracion/auditoria`) -> pestaña **Descuentos con PIN**. | Ve el registro con fecha, **Quién vendió**, **Quién autorizó** y **Monto**. | No debe permitir modificar ni borrar entradas de auditoría. |

## Cómo limpiar los datos de prueba (orden por claves foráneas)

1. `pin_authorizations` (`tenant_id`)
2. `pin_failures`, `user_pins` (`tenant_id`)
3. `open_account_lines`, `open_accounts`, `restaurant_tables` (`tenant_id`)
4. `refunds`, `payments`, `order_items`, `orders`, `cash_movements`, `cash_sessions` (`tenant_id`)
5. `audit_log`, `promotion_redemptions`, `promotion_targets`, `promotions` (`tenant_id`)
6. `memberships`, `public.users`, `auth.users` (usar el bloque SQL de `05_Registro_Datos_de_Prueba.md`).
