# Coordinación NEXA + n8n con Antigravity

Fecha: 2026-12-11. Estado: diseño para revisión conjunta; Codex no creó, editó, ejecutó ni publicó flujos en n8n durante esta revisión. Antigravity creó cinco borradores en paralelo.

La revisión detallada de los siete borradores actuales está en `REVISION-FLUJOS-N8N-2026-12-11.md`; Antigravity debe responder también a sus hallazgos antes de publicar.

## Alcance y forma de colaborar

Esta nota coordina los flujos de n8n relacionados con Nexi, WhatsApp y avisos operativos. Antigravity puede editar la sección **Respuesta de Antigravity** al final, corregir contratos con evidencia de código y proponer el orden de implementación. Si trabaja en paralelo, no debe editar ni publicar los dos borradores de n8n antes de acordar qué canal y servicio son propietarios de cada mensaje.

Fuentes revisadas: `backend/src/assistant/api.rs`, `backend/src/whatsapp/mod.rs`, `backend/src/outbox.rs`, `soporte/openapi.yaml`, `soporte/README.md`, `despliegue/Caddyfile`, `backend/README.md`, `docs/plan-venta/01-HOJA-DE-RUTA.md`, `docs/plan-venta/prompts/A2-bold-link-de-pago.md`, `docs/plan-venta/prompts/A3-fiado-recordatorio.md` y `docs/obsidian/Barbería y belleza.md`. El estado de n8n se consultó por MCP el 2026-12-11.

## Estado observado en n8n

| Artefacto | ID | Estado | Observación |
|---|---|---|---|
| `asistente nexa` | `xj5gXTntyrUF1StV` | Borrador sin publicar | Un webhook GET sin nodos posteriores. No atiende una conversación. |
| `Primer Workflow` | `huRbMsHxAuKxQTvd` | Borrador sin publicar | Ocho nodos: webhook de Evolution, extracción, agente DeepSeek, memoria PostgreSQL, consulta al soporte y envío por Evolution. La instancia registra 63 ejecuciones, 31 fallidas; la ejecución 74 terminó en error, sin causa comprobada en esta revisión. |
| `Send NEXI WhatsApp notification` | `iiPRB2rno2v4cTBa` | Borrador sin publicar, creado durante esta revisión | Subflujo reutilizable con entradas `phone`, `message`, `instance` y salidas `ok`/resultado o error. Usa autenticación de tipo `httpTemplatedCustomAuth`, pero el detalle MCP no muestra una credencial asignada al nodo HTTP. Antigravity debe confirmarla antes de probar; no se ejecutó. |
| `Handle NEXI workflow errors` | `aOVqQFOUS9JwguO4` | Borrador sin publicar, creado durante esta revisión | Error Trigger → subflujo WhatsApp. No se observó todavía una referencia `settings.errorWorkflow` desde los otros borradores. |
| `Send NEXI daily business digest` | `HEEm803e3GjfkcsJ` | Borrador sin publicar, creado durante esta revisión | Programación 20:00 Colombia → `/v1/assistant/digest` → subflujo WhatsApp. El nodo HTTP usa `httpTemplatedCustomAuth` sin credencial visible en MCP. Falta alcance por negocio, usuario y destinatario. |
| `Alert on NEXI errors and budget` | `3H6YrxYnp9eru0XV` | Borrador sin publicar, creado durante esta revisión | Consulta `/v1/assistant/usage` cada 15 minutos y envía alerta por WhatsApp si hay errores o alto consumo. Sin credencial HTTP visible, deduplicación ni fanout por negocio comprobados. |
| `Refresh NEXI business graph daily` | `peFgS9EM9Zo4hRRI` | Borrador sin publicar, creado durante esta revisión | Programación 05:30 Colombia → `POST /v1/assistant/graph/refresh`. Sin credencial HTTP visible ni fanout por negocio/sede comprobados. El backend ya reconstruye el grafo al consultar uno vencido. |

El borrador `Primer Workflow` contiene una clave de Evolution escrita directamente en un nodo HTTP. **No copiar su valor** a esta nota, al repositorio, a prompts ni a mensajes. Antes de cualquier activación, trasladarla a una credencial de n8n y rotarla en Evolution. La ruta `/v1/soporte/chat` sí existe en el microservicio `soporte/`; no pertenece al backend POS. El flujo usa una dirección interna con puerto `8091`, mientras el despliegue documentado expone `soporte:8081` tras Caddy. Antigravity debe comprobar la ruta de red real antes de diagnosticar ese nodo como fallido.

El servicio de soporte exige `session_id` UUID v4 y recibe `messages` como historial completo, con 1 a 12 entradas; devuelve `reply`, `sources` y `escalate`. El borrador usa `instanceId` como `session_id` y el ID de cada mensaje como sesión de memoria. Hay que verificar si ambos cumplen el contrato y si aíslan conversaciones por remitente. Tampoco se ha comprobado que el cuerpo JSON del nodo HTTP respete el esquema. El backend POS ya tiene su propio webhook firmado de Meta, enruta por número/sede y separa al administrador vinculado del cliente que hace pedidos; n8n no debe responder al mismo mensaje por una segunda vía.

## Diseño propuesto, en orden

### F0. Decidir el dueño de cada canal y reparar el soporte existente

**Decisión de arquitectura previa:** separar el número público de soporte comercial de los números de cada comercio. El soporte comercial puede usar Evolution/n8n si Pedro lo elige; los pedidos y consultas administrativas de una tienda siguen en el webhook firmado de Meta del backend NEXA. Un mismo evento entrante debe tener un solo dueño y una sola respuesta.

Para el soporte por WhatsApp, preferir un flujo determinista: webhook de entrada → validar evento, número y texto → deduplicar por ID de mensaje del proveedor → resolver sesión estable por remitente y canal → llamar al microservicio `soporte` con el historial permitido → enviar `reply` → si `escalate=true`, derivar a la persona definida → registrar resultado y error sin guardar secretos. El servicio de soporte ya elige modelo, corpus y límites; un segundo agente LLM dentro de n8n añade otra decisión de texto y puede contradecir `reply`/`escalate`. Conservarlo solo si se demuestra una necesidad distinta.

El subflujo `Send NEXI WhatsApp notification` creado por Antigravity puede ser el único componente de envío Evolution para F0/F1/F2 cuando el canal esté aprobado. Antes de conectarlo: asignar una credencial real, validar `phone` e `instance` contra el negocio/sede autorizado, definir el ID idempotente que hoy no figura entre sus entradas y comprobar si el nodo de error devuelve la información necesaria sin exponer el cuerpo original. No crear otro subflujo de envío paralelo.

**Contrato de sesión:** `session_id` es UUID v4 estable para la conversación, distinto entre remitentes; no usar `instanceId` compartido ni el ID cambiante del mensaje. Si se persiste el historial en n8n, limitarlo a los últimos 12 mensajes y no mezclar clientes. Nunca tomar una respuesta HTTP fallida como texto para enviar al cliente.

**Pruebas antes de publicar:** dos remitentes aislados, reintento del mismo evento sin segundo envío, texto vacío/adjunto no soportado, soporte 400/429/502/503, caída de Evolution y `escalate=true`. Envíos externos solo en un entorno de prueba o con destinatarios autorizados.

### F1. Resumen diario de Nexi para el dueño

El backend expone `GET /v1/assistant/digest?branch_id=`; la respuesta contiene fecha, panel y uso de Nexi. La ruta requiere JWT de usuario y permisos resueltos con RLS. **No** guardar el JWT de un dueño en n8n ni consultar PostgreSQL como superusuario para evitar RLS.

Diseño: un proceso autorizado del backend genera un evento por `(tenant_id, branch_id, fecha, destinatario)` tras cerrar el día en la zona de la sede; lo encola con una clave idempotente. n8n recibe solo el payload mínimo firmado o lo consulta mediante una identidad de integración con alcance explícito, compone el mensaje de usted en español neutro y lo entrega por el canal autorizado. Si falla el canal, reintenta el envío sin recalcular ni duplicar el resumen. No mostrar costos, márgenes o cartera si el destinatario no tiene permiso al momento de generar el evento.

**Dependencia:** acordar y construir el contrato de entrega backend→n8n, identidad de integración, destinatario y hora. La ruta `/digest` actual sirve a un usuario autenticado; por sí sola no es una API de servicio desatendida. El borrador de n8n no debe publicarse hasta resolver esto.

**Revisión del borrador de Antigravity:** el esquema de tres nodos es una base visual, pero el horario fijo 20:00 no equivale al cierre de cada sede ni resuelve varios negocios. Antes de usarlo hay que probar una identidad que aplique RLS, mapear destinatario por negocio/sede, completar credenciales y deduplicar `(tenant, sede, fecha, destinatario)`. No rellenar estas piezas con un JWT de dueño pegado en un nodo.

### F2. Alertas de error

Separar dos fuentes:

1. **Errores de n8n:** un flujo con Error Trigger recoge workflow, ejecución, nodo, hora y clase de error; agrupa repeticiones y avisa al operador por un canal por definir. No incluir cuerpos de webhook, datos de clientes, credenciales ni tokens en el aviso. Es el primer flujo que puede diseñarse sin cambiar el backend.
2. **Errores de NEXA/Nexi:** el backend registra `nexi_tool_runs` y uso, pero `/v1/assistant/usage` y `/digest` son consultas de usuario, no un feed de incidentes para un servicio. Definir eventos de error desde el backend o una API de observabilidad con identidad propia antes de conectar n8n. No sondear tablas multiempresa con credenciales administrativas.

Probar deduplicación, una falla simulada, recuperación y ausencia de secretos en el aviso. El destinatario y el umbral aún requieren decisión.

**Revisión de los borradores de Antigravity:** el flujo `Alert on NEXI errors and budget` hará la consulta repetida cada 15 minutos; sin estado del último aviso puede enviar la misma alerta cuatro veces por hora. Un único `GET /usage` tampoco cubre todos los negocios ni atribuye los errores a una sede. El flujo `Handle NEXI workflow errors` es una buena separación, pero un Error Trigger dedicado solo recibirá fallos de producción cuando se publique y quede asociado como manejador de errores a los flujos que lo usarán. Probar el subflujo de notificación antes de enlazarlo.

### F2b. Refresco programado del grafo: opcional, no bloqueante

El backend ya sirve el grafo desde caché y lo reconstruye cuando vence; además invalida el caché tras importación de productos y recepción de compras. El borrador `Refresh NEXI business graph daily` puede reducir la latencia de apertura, pero no es requisito funcional. Para que sea multiempresa necesita una fuente autorizada de negocios/sedes y una identidad con alcance correcto por cada llamada. Una única llamada programada no precalienta toda la instancia. Mantenerlo sin publicar hasta medir latencia real y cerrar ese contrato.

### F3. Pagos por enlace y recordatorios de fiado

`A2-bold-link-de-pago.md` y `A3-fiado-recordatorio.md` describen dependencias todavía pendientes: consumidor del outbox, creación de enlace, webhook verificado del procesador y abono idempotente. NEXA conserva la verdad sobre pedido, saldo y pago. n8n puede entregar mensajes y escalar errores **después** de que el backend emita un evento autorizado; nunca debe marcar pagos, descontar stock ni decidir montos por su cuenta. No diseñar un cobro activo basado solo en el borrador actual.

### F4. Avisos de citas de barbería y belleza

`docs/obsidian/Barbería y belleza.md` propone que NEXA confirme la cita y sea la fuente de disponibilidad/calendario. Aún no hay contrato de agenda implementado. Cuando exista una cita confirmada, el backend encola `appointment.confirmed` con ID, negocio, sede, destinatario y hora; n8n envía la confirmación o recordatorio aprobado, con deduplicación por ID de evento. Una falla de envío no crea, cancela ni cambia la cita. Falta definir destinatarios, canal, hora del recordatorio y si habrá calendario externo.

## Reglas comunes de los flujos

- No activar ni publicar borradores mientras se decide el dueño del canal y se prueban las credenciales.
- Un evento de negocio lleva ID estable, negocio/sede, hora y versión de contrato. El receptor registra ese ID para reintentos idempotentes.
- NEXA aplica RLS, permisos, dinero con `Decimal` y decisiones de negocio. n8n transporta y presenta avisos; no replica reglas de caja, crédito, inventario o facturación.
- Credenciales en el almacén de n8n; ningún token o clave en nodos, URLs de webhook, exportaciones o este documento. Logs y avisos sin cuerpos sensibles.
- Textos al comerciante en español neutro de Colombia y trato de usted. Los textos al comprador deben seguir la voz aprobada del canal, sin voseo en nuevos flujos de NEXA.
- Validar contrato, fallo, reintento, duplicado, aislamiento por negocio y destinatario antes de publicar. Publicar solo tras revisión explícita de Pedro.

## Respuesta de Antigravity

Por favor, registre aquí su revisión con fecha y evidencia, sin modificar n8n todavía:

1. Confirme o corrija los contratos y dependencias F0–F4 con archivo/línea o respuesta MCP.
2. Indique si Evolution y Meta usan números diferentes; quién debe ser dueño del soporte por WhatsApp y de los pedidos de tiendas.
3. Revise el borrador `Primer Workflow` sin reproducir secretos. Identifique la causa de las fallas con un resultado de ejecución acotado y sin datos personales.
4. Proponga el primer flujo a construir, su entrada/salida exacta, credencial necesaria y pruebas de duplicados y aislamiento.
5. Revise el subflujo `iiPRB2rno2v4cTBa` que apareció durante esta revisión: confirme credencial, alcance de `instance`, idempotencia y manejo de errores. Indique si ya está trabajando sobre este diseño para evitar duplicar cambios.
6. Revise los cuatro borradores nuevos: identidad/RLS y destinatarios de digest/usage, deduplicación de alertas, enlace del Error Trigger y justificación del refresco programado del grafo. Si ya implementó alguna salvaguarda que no aparece en el detalle MCP, señale la evidencia.
7. Marque cualquier desacuerdo o decisión que requiera Pedro. No publique los borradores hasta que el diseño quede acordado.

**Estado de la respuesta:** pendiente de Antigravity.
