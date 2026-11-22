# Nexa POS: matriz de roles y permisos (borrador 3)

Estado: **propuesta para discutir**, no aplicada al código.
Leyenda: ✓ = sí · — = no · A = necesita autorización de un rol superior.
Los códigos marcados **(nuevo)** no existen todavía en `backend/src/tenancy.rs`.

Cambios respecto al borrador 1: mesas opcionales en cualquier negocio, fiado fuera por ahora, descuentos solo aprobados por el Dueño, sin bloqueo de horario (solo registro), ítem libre separado de cantidad y peso.

Cambios del borrador 3: cuentas abiertas por mesa y por nombre, sin tope en entradas y salidas de efectivo, costos y utilidad solo para el Dueño, descuentos y promociones aprobados por el Dueño desde su celular y siempre con fecha de fin.

## 1. Roles y qué los activa

| Rol | Cuándo aparece |
|---|---|
| Dueño | Siempre |
| Administrador de caja (encargado) | Siempre |
| Cajero | Siempre |
| Repartidor | Opcional (habitual en licorera) |
| Supervisor | Opcional |
| Bodega | Opcional, solo si hay alguien dedicado a eso |
| Mesero | Si el negocio activa **"Usa mesas"** |
| Cocina | Si el negocio activa **"Usa cocina o barra"** |

"Usa mesas" es un interruptor del negocio, disponible en tienda, licorera y restaurante. No depende del tipo de negocio. Viene encendido por defecto solo en restaurante.

Plantillas simples para el primer empleado: **Yo mismo** (Dueño) · **Atiende caja** (Cajero) · **Encargado** (Admin de caja). Los demás roles quedan en "Avanzado".

## 2. Matriz por permiso

### Venta y caja

| Permiso | Código | Dueño | Admin | Superv. | Cajero | Bodega | Repart. | Mesero | Cocina |
|---|---|---|---|---|---|---|---|---|---|
| Ver catálogo y stock | `inventory:read` | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Tomar pedido, abrir cuenta o mesa | `pos:order` | ✓ | ✓ | ✓ | ✓ | — | — | ✓ | — |
| Vender y cobrar (incluye cantidad y peso) | `pos:sell` | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Cobrar una cuenta abierta (mesa o nombre) | `pos:collect_open` **(nuevo)** | ✓ | ✓ | ✓ | ✓ | — | — | ✓ | — |
| Producto que no está en el catálogo (ítem libre) | `pos:custom_item` | ✓ | ✓ | ✓ | — (se puede activar por persona) | — | — | — | — |
| Cambiar precio de lista | `pricing:edit` **(nuevo)** | ✓ | ✓ | — | — | — | — | — | — |
| Proponer un descuento o promoción | `pos:discount_propose` **(nuevo)** | ✓ | ✓ | ✓ | — | — | — | — | — |
| Aprobar un descuento o promoción, desde su celular, con fecha de fin obligatoria | `pos:discount_approve` **(nuevo)** | ✓ | — | — | — | — | — | — | — |
| Anular o devolver una venta ya cobrada | `pos:refund` | ✓ | ✓ | ✓ | A | — | — | — | — |
| Marcar plato o pedido listo | `pos:kitchen` | ✓ | ✓ | — | — | — | — | — | ✓ |
| Abrir turno | `cash:open` | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Cerrar el turno propio | `cash:close` | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Cerrar el turno de otro | `cash:close_any` **(nuevo)** | ✓ | ✓ | ✓ | — | — | — | — | — |
| Entradas y salidas de efectivo de la caja (sin tope, motivo obligatorio) | `cash:movement` | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Ver historial de turnos propios | `cash:history` | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Ver el efectivo esperado al cerrar | `cash:see_expected` **(nuevo)** | ✓ | ✓ | ✓ | — (cierre ciego) | — | — | — | — |

### Clientes

El fiado queda fuera por ahora. Los clientes se mantienen solo para facturar con nombre y NIT.

| Permiso | Código | Dueño | Admin | Superv. | Cajero | Bodega | Repart. | Mesero | Cocina |
|---|---|---|---|---|---|---|---|---|---|
| Ver clientes | `customers:read` | ✓ | ✓ | ✓ | ✓ | — | — | ✓ | — |
| Crear y editar clientes | `customers:write` | ✓ | ✓ | ✓ | ✓ | — | — | — | — |

Los permisos `credit:*` siguen en el código, pero el módulo de fiado se oculta con un interruptor del negocio y no se muestra a nadie.

### Inventario y compras

| Permiso | Código | Dueño | Admin | Superv. | Cajero | Bodega | Repart. | Mesero | Cocina |
|---|---|---|---|---|---|---|---|---|---|
| Recibir mercancía | `purchases:receive` | ✓ | ✓ | ✓ | ✓ (cambio) | ✓ | — | — | — |
| Crear orden de compra | `purchases:create` **(nuevo)** | ✓ | ✓ | — | — | — | — | — | — |
| Ajustes, mermas y conteos | `inventory:adjust` | ✓ | ✓ | ✓ | — | ✓ (propone) | — | — | — |
| Aprobar un ajuste | `inventory:adjust_approve` | ✓ | ✓ | ✓ | — | — (cambio) | — | — | — |
| Traslados entre sucursales | `inventory:transfer` | ✓ | ✓ | — | — | ✓ | — | — | — |

### Domicilios

| Permiso | Código | Dueño | Admin | Superv. | Cajero | Bodega | Repart. | Mesero | Cocina |
|---|---|---|---|---|---|---|---|---|---|
| Ver y asignar domicilios | `deliveries:manage` **(nuevo)** | ✓ | ✓ | ✓ | ✓ | — | — | — | — |
| Ver solo los propios, confirmar entrega y cobrar | `deliveries:collect` **(nuevo)** | ✓ | ✓ | ✓ | ✓ | — | ✓ | — | — |

### Información sensible y administración

| Permiso | Código | Dueño | Admin | Superv. | Cajero | Bodega | Repart. | Mesero | Cocina |
|---|---|---|---|---|---|---|---|---|---|
| Reportes de turno | `reports:read` | ✓ | ✓ | ✓ | — | — | — | — | — |
| Ver costos de compra | `costs:read` **(nuevo)** | ✓ | — | — | — | — | — | — | — |
| Ver márgenes y lo generado en el día (ventas, costo y utilidad) | `margins:read` **(nuevo)** | ✓ | — | — | — | — | — | — | — |
| Gestionar usuarios (menos al Dueño) | `users:manage` **(nuevo)** | ✓ | ✓ | — | — | — | — | — | — |
| Cambiar los permisos de los roles | `roles:manage` **(nuevo)** | ✓ | — | — | — | — | — | — | — |
| Configuración fiscal y DIAN | `settings:fiscal` **(nuevo)** | ✓ | — | — | — | — | — | — | — |

## 3. Reglas que acompañan la matriz

1. **Un rol base más permisos extra por persona.** No hay varios roles por usuario. Ejemplo: "Cajero + `pos:custom_item`".
2. **Quitar un producto del carrito antes de cobrar no es un permiso.** Lo puede hacer cualquiera que arme la venta y queda en auditoría. Una vez que el pedido se envió a cocina o barra, quitarlo exige autorización (A).
3. **Descuentos y promociones.**
   - Supervisor y Admin proponen; solo el Dueño aprueba, desde su celular, en su cuenta. El cajero no ofrece descuentos.
   - Toda aprobación lleva fecha y hora de inicio y de fin, que fija el Dueño. Pasada la fecha de fin, el descuento o la promoción se apaga solo.
   - No existen descuentos preaprobados sin vencimiento.
   - Mientras una promoción aprobada está vigente, se aplica sola en caja, sin pedir permiso en cada venta. Un descuento suelto sobre una venta concreta sí se aprueba caso por caso.
4. **Anulaciones y devoluciones.** El cajero siempre necesita autorización (A) de Supervisor, Admin o Dueño.
5. **Recibir no es ajustar.** Quien recibe suma stock de una orden de compra, no hace mermas ni ajustes.
6. **El cajero no ve costos.** Recibe contando cantidades; el costo viene de la orden de compra o lo carga un encargado.
7. **Diferencias de recepción** (lo recibido no coincide con lo pedido) quedan marcadas para que las revise un encargado.
8. **Cierre de caja ciego.** El cajero ingresa lo que contó; la diferencia la ve quien tenga `cash:see_expected`.
9. **PIN de autorización (A).** Se da en el mismo equipo, sin cambiar de sesión. Queda registrado quién autorizó, qué y cuándo.
10. **Sin tope en efectivo.** Cuanto más vende el negocio, más mueve la caja, así que no hay monto máximo. El control es el motivo obligatorio, la auditoría y un resumen diario de todas las salidas para el Dueño.
11. **Sin bloqueo de horario.** El Dueño decide cuándo vende. Una venta fuera del horario configurado se permite, pero queda marcada con quién la hizo y quién abrió el turno. Aparece en un reporte de "ventas fuera de horario".
12. **Auditoría obligatoria** en: anulaciones, productos quitados, descuentos propuestos y aprobados, entradas y salidas de efectivo, recepciones, ajustes y autorizaciones por PIN.
13. **Cuentas abiertas.** El cliente va pidiendo y se cobra al final, sin fiado. Hay dos formas: por mesa y por nombre en el mostrador.
    - **Todos ven todas las cuentas sin cobrar** del local (Cajero, Mesero, Supervisor, Admin, Dueño), para repartirse el trabajo.
    - **Cualquiera de ellos puede cobrar cualquier cuenta**, aunque no la haya abierto (`pos:collect_open`). Un mesero cobra solo cuentas abiertas, no ventas de mostrador.
    - **Cada cuenta guarda tres datos:** quién la abrió, quién agregó cada producto y quién la cobró, con hora. Así el cuadre del turno se puede revisar por persona.
    - La cuenta no se cierra sin cobro, y una cuenta abierta al cerrar el turno aparece en el cuadre.
    - **Cobrar no es anular.** Quitar productos de una cuenta ya enviada a cocina o barra sigue pidiendo autorización (A).
14. **Descuento suelto sin el Dueño en el local.** El Dueño lo autoriza con su PIN en la caja o desde su celular. Quedan registrados: el empleado que hizo la venta, el descuento, el monto y que se autorizó con el PIN del Dueño. Hay un reporte de "descuentos por empleado" para que el Dueño vea patrones.
16. **Cuenta que el cliente no pagó.** El mesero o cajero que la atendió la marca como "No pagó" con un motivo escrito, y eso genera un reporte para el Admin. El Admin decide qué hacer: cobrarla después, perdonarla o cerrarla como pérdida. Quien reporta no puede cerrarla. Queda registrado quién reportó y quién decidió.
15. **Siempre con internet.** Por ahora Nexa no funciona sin conexión. Por eso la aprobación del Dueño, las promociones con fecha de fin, las notificaciones de PIN y las cuentas abiertas compartidas entre cajas se resuelven en el servidor, sin copias locales. Si se cae el internet, no se vende hasta que vuelva.

## 4. Diferencias con el código actual (`tenancy.rs`)

| Cambio | Detalle |
|---|---|
| Cajero | Agregar `purchases:receive`. Quitar `pos:discount` y `pos:custom_item`. Exigir motivo en `cash:movement`. Exigir A en `pos:refund`. |
| Supervisor | Quitar `credit:override`. Cambiar `pos:discount` por `pos:discount_propose`. Agregarlo a la pantalla "Usuarios y roles". |
| Admin | No aprueba descuentos: `pos:discount_approve` es solo del Dueño. Hoy tiene todo por la regla `DUENO | ADMIN_CAJA`, así que esa regla hay que partirla. Tampoco ve costos ni márgenes. |
| Descuentos | Hacen falta tablas de promociones con inicio y fin, aprobación remota del Dueño y apagado automático al vencer. |
| Cuentas abiertas | Soporte de cuenta abierta por nombre además de por mesa, con quién abrió, quién agregó y quién cobró. El Mesero necesita `pos:collect_open`. |
| Bodega | Quitar `inventory:adjust_approve`. |
| Repartidor | Quitar `pos:sell`; usar `deliveries:collect` acotado a sus entregas. |
| Fiado | Ocultar el módulo con un interruptor del negocio. No se borra código. |
| Mesero y Cocina | Mostrarlos según "Usa mesas" y "Usa cocina o barra". |
| Permisos nuevos | Los marcados **(nuevo)** requieren migración (la aplica Pedro) y pruebas. |

## 4.1 Nombres reales de los permisos (corrección al implementar)

Al revisar el código, varios permisos de esta matriz ya existían con otro nombre. Las specs usan estos:

| En este documento | Nombre real |
|---|---|
| `pricing:edit` | `pos:price_override` (ya existe) |
| `cash:close_any` | no hace falta: `Scope::is_admin()` ya lo cubre (Dueño y Admin) |
| `pos:discount_propose` y `pos:discount_approve` | `promotions:propose` y `promotions:approve`, más el PIN del Dueño para el descuento suelto (M22) |
| `users:manage`, `settings:write`, `reports:read` | ya existen |
| `settings:fiscal`, `roles:manage` | no se crean ahora: hoy solo el Dueño cambia permisos (`permissions.rs`) y `settings:write` cubre la configuración |
| `deliveries:*` | fuera: domicilios son fase 5 y 6, pospuestas |
| `pos:collect_open` ya existe | `pos:collect_open` y `pos:resolve_unpaid` se crean en M23 |

Specs: `antigravity/modulos/M21-roles-permisos.md`, `M22-descuentos-pin.md` y `M23-cuentas-abiertas.md`.

## 5. Preguntas abiertas

- **PIN del Dueño sin el Dueño presente.** El PIN lo digita un empleado, así que el control real es el registro, no el PIN. Propongo que el PIN sea personal e intransferible, que cada uso notifique al Dueño en su celular, y que se pueda cambiar cuando él quiera. Pendiente de confirmar.

Resueltas: el Admin ve las ventas del día sin costos (`reports:read`); una cuenta que el cliente no pagó la reporta quien la atendió y la decide el Admin (regla 16).
