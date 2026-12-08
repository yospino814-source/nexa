# Endurecer el bot de soporte (follow-ups del review + pruebas de endpoint)

Feature de endurecimiento del microservicio `soporte/` ya existente: cerrar los follow-ups
de la revisión nativa que quedaron abiertos y cubrir el endpoint con pruebas de Axum en
memoria. No agrega comportamiento nuevo de producto.

## Specs

S1. Alcance: "Endurecer lo que ya existe: los 7 follow-ups abiertos, tests de endpoint con
Axum en memoria, docs y openapi alineados. No agrega features." Ninguna tarea de esta
feature agrega rutas, variables de entorno ni capacidades nuevas: sólo cierra hallazgos y
alinea documentación con el código que ya está en la rama `feat/soporte-bot`.

S2. Mapa de límites lleno: "bloqueo de IPs nuevas cuando el mapa está lleno (una inundación
de 10.000 IPs deja afuera a visitantes legítimos durante la ventana)". Esperado: una IP que
no ha gastado su cupo nunca recibe 429 por el simple hecho de que el mapa esté lleno; el
mapa sigue acotado a 10.000 entradas y desaloja la ventana más vieja para hacer lugar. El
429 sigue saliendo cuando esa clave ya superó su máximo en la ventana.

S3. Sobre de error: "rechazo de Axum con cuerpo distinto al sobre `{error}` cuando el JSON
llega malformado". Esperado: todo rechazo de `POST /v1/soporte/chat` (JSON malformado,
campo faltante, tipo equivocado, `content-type` ausente, cuerpo vacío) responde 400 con
cuerpo `{"error":"<motivo>"}` y `content-type: application/json`, igual que el resto de los
errores del endpoint.

S4. `session_id`: "`es_uuid` acepta UUID con forma v4 falsa", contra S5 del documento de
origen, que exige "`session_id` UUID v4". Esperado: se acepta un UUID 4 canónico (versión 4
y variante RFC 4122 `8`, `9`, `a` o `b`) y se rechaza con 400 cualquier otra forma, incluido
un v1 con la misma cantidad de caracteres.

S5. Apagado: "apagado sin SIGTERM (Docker corta con SIGTERM, no SIGINT)". Esperado: el
proceso cierra ordenadamente tanto con SIGTERM como con SIGINT y termina con código 0.

S6. Frontmatter: "delimitador de frontmatter no exige línea sola". Esperado: sólo cierra el
frontmatter una línea que sea exactamente `---` (se toleran espacios finales); una línea que
sólo empieza con `---` sigue siendo frontmatter y una sección así ya no se trunca en
silencio ni pierde campos.

S7. Widget: "el `fetch` del widget sin timeout (una conexión colgada deja el chat
deshabilitado hasta recargar)". Esperado: las dos llamadas del widget (configuración y
chat) abortan por tiempo, muestran el error genérico ya existente y dejan el chat usable sin
recargar la página.

S8. `parse_bool`: "`parse_bool` de `SUPPORT_TRUST_PROXY` también falla en silencio".
Verificado en `soporte/src/config.rs:112-140`: `interpretar_bool` devuelve
`ConfigError::NotABool`, `parse_bool` propaga y `main.rs:13` aborta el arranque nombrando la
variable. El hallazgo ya no aplica: no se toca código, se deja constancia en el Log.

S9. Pruebas de endpoint, contra S11 del documento de origen ("el endpoint con `axum` en
memoria"), hoy inexistente: `soporte/tests/` con pruebas de las tres rutas —`GET
/v1/health`, `GET /v1/soporte/config`, `POST /v1/soporte/chat`— y de cada rechazo del
contrato (400 del sobre `{error}`, 429 por sesión y por IP, 502 del proveedor caído, 503 sin
clave y con el interruptor apagado), sin base de datos y sin red externa.

S10. Documentación alineada: S3 y S7 del documento de origen nombran `tower_governor`, que
el servicio no usa (el limitador es propio, `soporte/src/limitador.rs`). `soporte/README.md`
y `soporte/openapi.yaml` describen lo que el código hace: limitador propio en memoria, 429
por IP, sesión, global o presupuesto agotado, 400 también con cuerpo malformado y
`session_id` como UUID v4. No se documentan funciones que no existan.

## Tasks

- T1 · Andamiaje de pruebas del endpoint con Axum en memoria (dev-deps + `soporte/tests/endpoint.rs` con health, config pública, 503 sin clave, 200 con proveedor falso) — S9 — inline — `feat/soporte-bot`
- T2 · Todo rechazo del endpoint responde el sobre `{error}` (JSON malformado incluido) — S3 — inline — misma rama
- T3 · `session_id` exige UUID v4 (versión y variante), no sólo forma — S4 — inline — misma rama
- T4 · El limitador admite una IP nueva con el mapa lleno desalojando la ventana más vieja — S2 — inline — misma rama
- T5 · El frontmatter del corpus cierra sólo en una línea `---` sola — S6 — inline — misma rama
- T6 · Apagado ordenado con SIGTERM además de SIGINT — S5 — inline — misma rama
- T7 · El widget corta por tiempo las dos llamadas `fetch` y deja el chat usable — S7 — inline — misma rama
- T8 · README, openapi y S3/S7 del documento de origen alineados con el limitador propio — S8, S10 — inline — misma rama

## Log

- L1 (usuario, verbatim): "Hola. Necesito que explores el proyecto. Necesitamos continuar el bot del servicio al cliente. Una vez lo explores dame un resumen de qué trata y cómo está siendo construido"
- L2 (decisión del usuario, verbatim de la opción elegida): "Cerrar los follow-ups del review + test de integración" — "Endurecer lo que ya existe: los 7 follow-ups abiertos, tests de endpoint con Axum en memoria, docs y openapi alineados. No agrega features."
- L3 (relevamiento, 2026-12-08): de los siete follow-ups del documento `odd/tasks/microservicio-soporte.md:131-137`, seis siguen abiertos en el código real —`soporte/src/limitador.rs:230-234` rechaza la clave nueva con el mapa lleno, `soporte/src/chat.rs:79` recibe `Json<ChatRequest>` y deja los rechazos de Axum en texto plano, `soporte/src/chat.rs:223-233` valida sólo longitud y guiones, `soporte/src/main.rs:67-71` escucha sólo `ctrl_c`, `soporte/src/corpus.rs:165-171` cierra con `find("\n---")`, y `landing/index.html:806,886` llama `fetch` sin `AbortController`— y uno ya está resuelto: `parse_bool` propaga `ConfigError::NotABool` en `soporte/src/config.rs:112-140`. Además no existe `soporte/tests/`: el handler sólo se cubre por sus funciones puras.
- L4 (corrección de premisa): el documento de origen dice en S3 y S7 que el anti-abuso usa `tower_governor`; el crate no lo tiene en `Cargo.toml` y el limitador es propio (`soporte/src/limitador.rs`). No se agrega la dependencia: se corrige el documento, porque el comportamiento pedido ya está implementado y probado sin ella.
- L5 (corrección de premisa): el `openapi.yaml` sí documenta `GET /v1/soporte/config` y el sobre `Error`; lo que falta es el motivo del 429 (hoy dice sólo IP y presupuesto) y que el 400 cubre el cuerpo malformado. La tarea T8 se limita a eso.
- L6 (verificación, 2026-12-08): `cd soporte && ./scripts/test.sh` → (`por registrar`)
