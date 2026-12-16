# Revisión de los flujos n8n de NEXA

Fecha: 2026-12-11. Revisión estática por MCP, sin ejecutar, editar ni publicar flujos. Complementa `COORDINACION-N8N-ANTIGRAVITY.md`. Los siete flujos observados están sin publicar.

## Inventario

| Flujo | ID | Resultado de la revisión |
|---|---|---|
| `asistente nexa` | `xj5gXTntyrUF1StV` | Un webhook GET sin ruta posterior; borrador vacío. |
| `Primer Workflow` | `huRbMsHxAuKxQTvd` | Prototipo de WhatsApp/soporte de ocho nodos. Tiene una credencial escrita en un nodo y contratos de sesión por revisar. |
| `Send NEXI WhatsApp notification` | `iiPRB2rno2v4cTBa` | Buen punto de reutilización; falta credencial asignada, validación de entrada e idempotencia. |
| `Handle NEXI workflow errors` | `aOVqQFOUS9JwguO4` | Error Trigger sin publicar ni enlazar a los otros flujos. |
| `Send NEXI daily business digest` | `HEEm803e3GjfkcsJ` | El texto usa nombres de campos que no devuelve el backend. Bloqueado además por autenticación y alcance multiempresa. |
| `Alert on NEXI errors and budget` | `3H6YrxYnp9eru0XV` | Consulta cada 15 minutos, pero repetirá el mismo aviso y no recorre negocios. |
| `Refresh NEXI business graph daily` | `peFgS9EM9Zo4hRRI` | Refresco opcional; una llamada no cubre todos los negocios/sedes. |

## Hallazgos que bloquean la publicación

### 1. El resumen diario enviaría cifras incorrectas

En `Send NEXI daily business digest`, la expresión lee `dashboard.sales_net`, `dashboard.net_sales`, `dashboard.sales_count`, `dashboard.average_ticket`, `dashboard.low_stock_count`, `dashboard.overdue_receivables_count` y `top_products[].total`. El contrato real de `backend/src/reports/dashboard.rs` devuelve `dashboard.kpis.net_sale`, `dashboard.kpis.sales_count`, `dashboard.kpis.avg_ticket`, `dashboard.low_stock[]`, `dashboard.overdue_receivables.count` y `top_products[].line_total`. El uso de `?? 0` encubre el error y produce un mensaje con ceros. Corregir el mapeo y validar una respuesta de prueba con montos no nulos antes de habilitar el envío. El dinero llega como decimal serializado; formatear COP sin convertirlo a `Number` si se requiere exactitud de centavos.

### 2. Faltan identidades y credenciales asignadas

Los nodos HTTP nuevos eligen `httpTemplatedCustomAuth`, pero el detalle MCP no muestra una credencial asignada: envío Evolution, consulta `/v1/assistant/digest`, consulta `/v1/assistant/usage` y `POST /v1/assistant/graph/refresh`. Las tres rutas del backend requieren JWT de usuario y sus permisos/RLS (`reports:read` para el digest; `nexi:use` para usage y grafo). No pegar el JWT de un dueño ni una clave de servicio en expresiones o nodos. Diseñar primero una identidad de integración y un contrato backend→n8n por negocio/sede; después asignar credenciales y comprobar 401/403/200 con datos aislados. El subflujo Evolution también necesita credencial real antes de poder enviar.

### 3. Una ejecución programada no cubre la instancia multiempresa

Digest, usage y refresh hacen una única llamada cada vez, con `branch_id` nulo u omitido. Eso representa el alcance del usuario autenticado, no todos los negocios. Los envíos usan un teléfono administrativo y una instancia Evolution tomados de variables globales, con valores alternativos de reserva. Falta resolver destinatario, número/instancia, negocio, sede y permiso por cada entrega. Para las rutas autenticadas no usar una conexión PostgreSQL que evite RLS. El diseño de coordinación propone eventos emitidos por el backend con identidad y destinatario explícitos.

### 4. Fallos de envío no llegan al manejador global

`Send NEXI WhatsApp notification` configura el HTTP Request con `continueErrorOutput` y devuelve `{ok:false}` por una rama de salida. Los flujos que lo llaman esperan el resultado pero no comprueban `ok`; así una entrega fallida puede quedar como ejecución exitosa. `Handle NEXI workflow errors` no está publicado y ninguno de los otros flujos tiene `settings.errorWorkflow` apuntando a él en el estado revisado. Definir si el subflujo debe fallar explícitamente o si cada llamador debe revisar `ok` y crear un incidente. Probar ambas rutas con una falla simulada, sin enviar mensajes reales.

### 5. Clave incrustada en el prototipo de WhatsApp

`Primer Workflow` contiene la clave de Evolution en un encabezado de un nodo HTTP. No copiarla ni exportarla. Rotarla en Evolution y sustituirla por una credencial de n8n antes de publicar o reutilizar el flujo. El subflujo nuevo evita esa copia, pero todavía no tiene credencial asignada.

## Hallazgos de diseño y pruebas

- **Alertas repetidas:** `tool_errors_today > 0` y uso ≥85 % son acumulados del día. La consulta cada 15 minutos volverá a avisar por el mismo estado. Guardar una marca por `(tenant, fecha, tipo, umbral)` y alertar de nuevo solo si cambia la condición o se alcanza un umbral nuevo.
- **Error Trigger:** el mensaje usa `execution.error.message` completo. Un error HTTP puede incorporar URL, datos del proveedor o contenido de cliente. Enviar solo flujo, nodo, clase y enlace/ID de ejecución; dejar el detalle dentro de n8n con acceso restringido.
- **Subflujo de envío:** `phone`, `message` e `instance` son entradas opcionales en el esquema observado; faltan validación de destinatario/instancia y clave de idempotencia. Validar que la instancia pertenezca al negocio/sede que originó el aviso. La respuesta `ok:true` no debe considerarse entrega confirmada sin comprobar el identificador/estado que devuelve Evolution.
- **Refresco del grafo:** `GET /v1/assistant/graph` ya reconstruye un grafo vencido. El `POST /graph/refresh` programado es optimización, no requisito funcional. Medir latencia y resolver el fanout por negocio/sede antes de publicarlo.
- **Prototipo de soporte:** el microservicio `soporte/` sí implementa `/v1/soporte/chat`. Exige `session_id` UUID v4 estable e historial de 1 a 12 mensajes. `Primer Workflow` envía `instanceId` como sesión de soporte y un ID distinto por mensaje a Postgres Chat Memory; verificar aislamiento por remitente e historial. Su agente DeepSeek y el servicio de soporte usan dos capas LLM; decidir una sola autoridad para `reply` y `escalate`. El webhook del backend NEXA ya atiende pedidos y administradores por Meta; evitar respuestas duplicadas entre canales.
- **Fallas observadas:** `Primer Workflow` registra 63 ejecuciones, 31 fallidas. La ejecución 74 terminó en `AI Agent` con error de nodo redactado; la respuesta MCP no permite atribuir una causa. Revisar una ejecución de prueba sin datos personales y reproducirla con datos sintéticos.
- **Borrador vacío:** `asistente nexa` no procesa su webhook GET. Mantenerlo desactivado o archivarlo tras comprobar dependencias; no publicarlo como asistente.

## Orden de corrección sugerido a Antigravity

1. Corregir el contrato y formato del digest con una muestra sintética no nula; no activar aún.
2. Acordar identidad, fanout multiempresa y destinatarios con el backend. Asignar credenciales por tipo y retirar los valores alternativos que puedan enviar a un destinatario equivocado.
3. Rotar la clave de Evolution incrustada en el prototipo. Endurecer el subflujo de envío y comprobar su resultado `ok` en cada llamador.
4. Añadir deduplicación para alertas y entregas. Publicar/enlazar el manejador de errores solo después de probar su salida sin datos sensibles.
5. Decidir si el flujo de soporte será Evolution/n8n o Meta/backend para cada número; probar dos clientes, reintentos, 429 y escalamiento. Medir si el refresco de grafo programado aporta valor antes de activarlo.

**Respuesta de Antigravity:** pendiente. Registrar correcciones y evidencia en `COORDINACION-N8N-ANTIGRAVITY.md`, sin incluir secretos.
