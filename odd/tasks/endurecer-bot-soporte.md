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

S11. Plazo del widget: el `AbortController` cubre la respuesta entera, no sólo las
cabeceras. Con el plazo liberado al llegar los headers, un cuerpo que se corta a mitad de
camino dejaba `respuesta.json()` pendiente y el chat trabado en "Pensando…" con el botón
deshabilitado hasta recargar (hallazgo 1 de la verificación independiente).

S12. Cobertura restante del contrato: 400 por tipo equivocado y por cuerpo vacío, la
aserción de que el sobre `{error}` se declara como `application/json`, el 429 del tope
global del servicio, y prueba de que un rechazo por presupuesto no llega a llamar al
proveedor (hallazgo 4).

S13. Precedencia del interruptor: con `SUPPORT_ENABLED=false` el chat responde 503 aunque
el cuerpo venga ilegíble, porque el interruptor se mira antes de parsear. README y openapi
tienen que decirlo, no prometer 400 "siempre" (hallazgo 5).

## Tasks

- T1 · Andamiaje de pruebas del endpoint con Axum en memoria (dev-deps + `soporte/tests/endpoint.rs` con health, config pública, 503 sin clave, 200 con proveedor falso) — S9 — inline — `e493429`
- T2 · Todo rechazo del endpoint responde el sobre `{error}` (JSON malformado incluido) — S3 — inline — `2eb8595`
- T3 · `session_id` exige UUID v4 (versión y variante), no sólo forma — S4 — inline — `e459c75`
- T4 · El limitador admite una IP nueva con el mapa lleno desalojando la ventana más vieja — S2 — inline — `61e3571`
- T5 · El frontmatter del corpus cierra sólo en una línea `---` sola — S6 — inline — `8287ec4`
- T6 · Apagado ordenado con SIGTERM además de SIGINT — S5 — inline — `993d558`
- T7 · El widget corta por tiempo las llamadas `fetch` y deja el chat usable — S7 — inline — `263f42c`
- T8 · README, openapi y S3/S7 del documento de origen alineados con el limitador propio — S8, S10 — inline — `64d9b25`
- T9 · Cierra los hallazgos de la verificación independiente: cobertura de rechazos y tope global, precedencia del 503 en docs, nota del desalojo en el limitador — S12, S13 — inline — esta ronda (S11 ya quedó en `8577c72`)

## Log

- L1 (usuario, verbatim): "Hola. Necesito que explores el proyecto. Necesitamos continuar el bot del servicio al cliente. Una vez lo explores dame un resumen de qué trata y cómo está siendo construido"
- L2 (decisión del usuario, verbatim de la opción elegida): "Cerrar los follow-ups del review + test de integración" — "Endurecer lo que ya existe: los 7 follow-ups abiertos, tests de endpoint con Axum en memoria, docs y openapi alineados. No agrega features."
- L3 (relevamiento, 2026-12-08): de los siete follow-ups del documento `odd/tasks/microservicio-soporte.md:131-137`, seis siguen abiertos en el código real —`soporte/src/limitador.rs:230-234` rechaza la clave nueva con el mapa lleno, `soporte/src/chat.rs:79` recibe `Json<ChatRequest>` y deja los rechazos de Axum en texto plano, `soporte/src/chat.rs:223-233` valida sólo longitud y guiones, `soporte/src/main.rs:67-71` escucha sólo `ctrl_c`, `soporte/src/corpus.rs:165-171` cierra con `find("\n---")`, y `landing/index.html:806,886` llama `fetch` sin `AbortController`— y uno ya está resuelto: `parse_bool` propaga `ConfigError::NotABool` en `soporte/src/config.rs:112-140`. Además no existe `soporte/tests/`: el handler sólo se cubre por sus funciones puras.
- L4 (corrección de premisa): el documento de origen dice en S3 y S7 que el anti-abuso usa `tower_governor`; el crate no lo tiene en `Cargo.toml` y el limitador es propio (`soporte/src/limitador.rs`). No se agrega la dependencia: se corrige el documento, porque el comportamiento pedido ya está implementado y probado sin ella.
- L5 (corrección de premisa): el `openapi.yaml` sí documenta `GET /v1/soporte/config` y el sobre `Error`; lo que falta es el motivo del 429 (hoy dice sólo IP y presupuesto) y que el 400 cubre el cuerpo malformado. La tarea T8 se limita a eso.
- L6 (verificación observada, 2026-12-08): `cd soporte && ./scripts/test.sh` → `cargo fmt --check` limpio, `cargo clippy --all-targets -- -D warnings` limpio y **63 pruebas verdes** (50 unitarias + 13 del endpoint). RED observado antes de cada arreglo: los tres rechazos del cuerpo fallaban con texto plano de Axum (`Failed to parse the request body as JSON…`, `Expected request with Content-Type…`), el UUID v1 pasaba la validación, la IP nueva caía en 429 con el mapa lleno, el corpus con una línea `---pega` no cargaba, y el binario salía con **143** al recibir SIGTERM (SIGINT ya salía con 0) — después del cambio SIGTERM sale con 0 y loguea `cortando por SIGTERM`. El helper real del widget, extraído del HTML, aborta con `AbortError` a los 409 ms contra un servidor mudo y devuelve 200 contra uno sano; `fetch` sin señal seguía colgado a los 690 ms, que era el defecto. No verificado: el widget en un navegador real (no hay navegador en esta máquina).
- L7 (forma de entrega, 2026-12-08): la rama `feat/soporte-bot` acumula ~3.640 líneas autoradas en 19 commits desde `origin/main`, muy por encima del corte de revisión de ~400 líneas. Los commits de esta feature son ocho, chicos y separables (`e493429`, `2eb8595`, `e459c75`, `61e3571`, `8287ec4`, `993d558`, `263f42c`, `64d9b25`); el push y la forma de publicación (¿PR encadenado?) los decide Pedro.
- L8 (verificación independiente, 2026-12-08): veredicto por spec con el baseline `0dee19b` al lado: S1-S6, S8 y S10 cumplen con RED reproducido en el baseline (SIGTERM salía con 143, la IP nueva caía en 429, `es_uuid` aceptaba un v1, el corpus con `---pega` no cargaba); S7 y S9 parciales. Cinco hallazgos advisory y qué se hizo con cada uno:
  1. El plazo del widget se liberaba al llegar las cabeceras y `respuesta.json()` quedaba fuera del `AbortController`: corregido en `8577c72`, el cuerpo se lee dentro del mismo plazo (sonda: aborta a los 399 ms con el cuerpo colgado, antes resolvía 200 en 5 ms y colgaba).
  2. El desalojo permite que una clave que agotó su cupo reinicie su contador: **decisión**, no se corrige. Con el mapa lleno hay que elegir entre bloquear visitantes nuevos (el bug que se cerró) o perder contadores viejos; el costo lo acotan el tope global de la ventana y el presupuesto diario, y `client_ip` toma la última IP del `X-Forwarded-For`, así que una sola conexión no puede inundar el mapa. Queda escrito en `soporte/src/limitador.rs`.
  3. El mismo arreglo cambia el mapa de sesiones, no sólo el de IPs: es el mismo helper (`contar`), el defecto era idéntico y no agrega bypass, porque rotar `session_id` ya saltaba el tope por sesión. Se registra acá.
  4. Faltaba cobertura de rechazos y del tope global: cubierto en `768327d` (400 por tipo equivocado y cuerpo vacío, `content-type` del sobre, 429 global, y el rechazo por presupuesto afirma que el proveedor no fue llamado).
  5. Con `SUPPORT_ENABLED=false` un cuerpo ilegíble recibe 503, no 400: documentado en `31fc48f` en vez de cambiar el orden del código, porque un servicio apagado debe decir que está apagado. Sin prueba automatizada del widget en navegador ni de las señales: se verificaron a mano y así queda dicho.
- L9 (verificación observada, 2026-12-08): `cd soporte && ./scripts/test.sh` → `cargo fmt --check` limpio, `cargo clippy --all-targets -- -D warnings` limpio, **69 pruebas verdes** (53 unitarias + 16 del endpoint).
- L10 (revisión nativa, 2026-12-08): lineage `review-1077ed205be4e977`, tier medium, 12 archivos, 892 líneas, presupuesto de corrección 200. Cuatro revisores admitidos (risk, resilience, readability, reliability) y una corrida de refuter; costo total ~US$0,226. **Cerró `escalated`, no aprobada**: "review completed with inconclusive severe findings; maintainer action is informational", causa `unknown_causality`, hallazgos `R1-001` y `R3-002`. El proveedor no expone los textos, sólo los ids y sus pruebas:
  - `R2-001` corroborado y `R3-001` corroborado, ambos apuntando a `soporte/src/main.rs:68` (la función `shutdown_signal`): el cierre ordenado no tiene plazo, así que una conexión que no termina deja el drenaje abierto hasta que Docker mate el proceso con SIGKILL a los 10 s. Es exactamente el otro lado del hallazgo que se cerró con SIGTERM: ahora se escucha la señal, pero el drenaje no está acotado (y una consulta al chat puede tardar hasta los 12 s del `SUPPORT_TIMEOUT_SECS`).
  - `R4-001` **inconcluso**, en `soporte/src/limitador.rs:225` y `:204-205`: es el costo del desalojo del mapa, el mismo punto que ya se había decidido y documentado en L8.
  - `R1-001` y `R3-002` quedaron con causalidad desconocida: el refuter no los pudo probar ni descartar, y el proveedor no dice a qué archivo apuntan.

  Consecuencia para la entrega: la revisión **no aprueba** este candidato. Cualquier arreglo del drenaje abre un candidato nuevo y necesita una revisión nueva (lineage nuevo, otra corrida de lentes). El push y la decisión de publicar siguen siendo de Pedro.
- L11 (arreglo del drenaje, 2026-12-08, decisión del usuario): "Arreglar el drenaje y revisar de nuevo". `apagar(tope)` acota el cierre ordenado y corta el proceso si el drenaje no termina; el tope sale de la configuración (`SUPPORT_TIMEOUT_SECS` + 2 s, 2 s sin proveedor) y el `stop_grace_period` del compose sube a 20 s para que el corte ordenado gane al SIGKILL. Verificación con el binario real y una petición en vuelo que nunca termina: antes seguía vivo a los 15 s y hacía falta SIGKILL; ahora sale con 0 a los 2 s sin proveedor y a los 14 s con `SUPPORT_TIMEOUT_SECS=12`, logueando "el drenaje no terminó a tiempo". Sin conexiones en vuelo sale al instante con 0.
- L12 (revisión nativa, segunda vuelta, 2026-12-08): lineage `review-c1842a1da42c85dd`, tier medium, 13 archivos, 939 líneas, presupuesto de corrección 200. Cuatro lentes + refuter + validador acotado, ~US$0,237. **Aprobada** y autoridad quemada (`gentle-ai.review-acknowledged/v1`, revisión `0f7de619…`).
  - Corrección aplicada (`15834b7`, plan declarado de 56 líneas, 35 reales): `R4-001` CRÍTICO, introducido, determinista — mi tope de 10 s sobre la espera del token de Turnstile resolvía `null` y la consulta salía con `turnstile_token:null`, que con Turnstile activo es un 400 seguro. Ahora, si hay sitekey y no llega el token, no se llama a la API: se avisa y se deja reintentar; la espera sube a 60 s y sin sitekey se sigue sin token. Sonda con el IIFE real extraído del HTML: con Turnstile mudo rechaza `sin-token`, sin sitekey resuelve `null`.
  - Hallazgos informativos que quedan como trabajo posterior (ninguno bloquea): `R1-001` el log del rechazo de JSON registra el valor ofensor y corre antes del límite por IP; `R1-002`/`R3-001`(refutado)/`R2-002` el desalojo del mapa puede reiniciar el contador de una clave agotada y recorre el mapa lleno por request; `R2-001`/`R3-002`/`R4-002` el `stop_grace_period: 20s` del compose está fijo mientras el drenaje es `SUPPORT_TIMEOUT_SECS + 2` (con `SUPPORT_TIMEOUT_SECS > 18` el SIGKILL gana); `R2-003` el test renombrado del limitador no comprueba cuál clave se desalojó; `R3-003` ni SIGTERM ni el corte del drenaje tienen aserción automática.
