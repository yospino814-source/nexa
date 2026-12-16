# Servicios y estado

Actualizado: 2026-12-07 · Inventario de producto, **no** lista comercial definitiva.

Estados: **código presente** = se localizaron rutas/componentes o documentación técnica; requiere prueba operativa. **Parcial** = solo una parte del flujo está construida. **Propuesta** = visión o tarea, sin promesa de disponibilidad. **Condicionado** = exige proveedor, configuración o validación externa.

| Servicio al negocio | Estado | Evidencia o límite |
|---|---|---|
| Venta en mostrador, caja, comprobantes y devoluciones | Código presente | Fases iniciales y pantallas POS/caja; verificar por rol y escenario real. |
| Catálogo, inventario, compras, proveedores y gastos | Código presente | Backend/frontend existentes; validar recepción, costos, lotes y cada variante antes de ofertarla. |
| Clientes, fiado, cartera y abonos | Código presente | Módulos y pantallas existentes; el recordatorio automatizado con pago es tarea pendiente. |
| Reportes de ventas y panel | Código presente | Consultas y pantallas; límites por permisos y sede. |
| Usuarios, roles, permisos y auditoría | Código presente | Reglas actuales y matriz de cambios propuestos; probar los roles concretos. |
| Pedidos por WhatsApp con Nexi | Parcial/condicionado | Webhook, motor, bandeja y configuración en código; exige Meta y puesta en marcha. Link de pago y despacho completo siguen pendientes. |
| Disponibilidad, reservas y calendario de barbería/belleza | Propuesta | Decidido: Nexi informa horarios según servicio y profesional, confirma la cita y la añade al calendario individual. Falta agenda y flujo de reserva; el bot actual atiende pedidos de productos. Ver [[Barbería y belleza]]. |
| Envíos automatizados de citas con n8n | Propuesta | n8n procesará los envíos posteriores a la confirmación; aún falta definir “las partes”, destinatarios, canal y momento. Ver [[Barbería y belleza]]. |
| Página y portafolio por profesional | Propuesta | Falta página pública con servicios y trabajos asociados a cada barbero/estilista. Ver [[Barbería y belleza]]. |
| Nexi, chat de consulta del negocio | Código presente/condicionado | `POST /v1/assistant/chat`, interfaz y mock demo; sin llave de proveedor responde 503. Solo lectura. |
| Lectura de facturas de proveedor | Código presente/condicionado | Rutas de documentos y extracción; probar carga, revisión humana, duplicados, costos y proveedor real. |
| Facturación electrónica | Condicionado | Código fiscal presente; no ofrecer como servicio activo hasta pruebas de sandbox y validación correspondiente. |
| Mesas y cuentas abiertas | Parcial | Hay modelo y flujos; división individual, comandas y cocina completa no están certificados. |
| Pagos mixtos y enlaces verificados | Parcial/propuesta | Separar registro del medio de pago de confirmación del procesador; Wompi/Bold son decisiones abiertas. |
| Domicilios y liquidación de repartidores | Parcial/propuesta | Bandeja de pedidos y domicilios desde POS no equivalen a rutas y liquidación. |
| Tienda web por comercio, fidelización, suscripción, POS offline | Propuesta | Alcance descrito en producto/hoja de ruta; no anunciar disponible. |
| Instalación, capacitación y soporte humano | Propuesta comercial | Costos y niveles en borrador; requieren decisión operativa. |

Los precios y nombres de planes de `../planes-y-costos.md` son borrador. Esa propuesta difiere de cifras previas de la hoja de ruta; **no hay tarifa única aprobada en esta bóveda**. Revisar [[Brechas y decisiones]] antes de publicar una oferta.

## Relación con otras notas

Los usos por segmento están en [[Tipos de negocio]]. El alcance propio de la asistente está en [[Nexi]]. Las fuentes para validar cada afirmación están en [[Fuentes y actualización]].
