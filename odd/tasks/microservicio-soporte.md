# Microservicio de soporte (bot público de la landing)

Microservicio Rust/Axum independiente que responde dudas de visitantes anónimos de la
landing con un LLM (DeepSeek vía API compatible OpenAI) sobre un corpus markdown versionado.
Alcance v1: sólo la landing. El chat del panel (`Nexi`) sigue en `backend/src/assistant.rs`.

## Specs

S1. Punto de partida: "crear un microservicio que se conecte al chatbot de la plataforma"
y "Este microservicio es donde se consultará las dudas del usuario con enfoque atención al
usuario como consultas y más". El servicio vive en `soporte/` (crate `nexa-soporte`),
separado de `backend/` y sin workspace raíz, para no tocar `backend/scripts/test.sh` ni los
Dockerfiles existentes.

S2. Audiencia (decisión del usuario): "Un bot público para la landing". Visitantes sin
cuenta. No hay tenant ni RLS en el camino de datos: no se consulta la base de ningún
negocio, no se toca `tenancy::begin` y el servicio no recibe JWT de Supabase. Cualquier dato
del negocio queda fuera de este servicio por diseño.

S3. Stack (decisión del usuario): "Rust + Axum (como el backend)". Se reutiliza el estilo y
las librerías del backend (axum 0.8, tokio, tracing, thiserror, reqwest),
no el código (`crate::tenancy`, `crate::security::AuthUser`, `crate::db` son de otro
binario). Rust 2024, mismo `rustfmt`/`clippy`.

S4. Proveedor: "este microservicio usará una IA como deepseek para responder estas dudas".
Cliente HTTP propio contra `/chat/completions` con dialecto OpenAI. Configuración por
entorno, nunca en código: `SUPPORT_LLM_API_KEY` (sin clave el servicio responde 503),
`SUPPORT_LLM_BASE_URL` (defecto `https://api.deepseek.com`), `SUPPORT_LLM_MODEL` (defecto
`deepseek-chat`), `SUPPORT_MAX_TOKENS` (defecto 700), `SUPPORT_TIMEOUT_SECS` (defecto 12).
Ninguna clave se escribe en el repo ni en el chat; va en `soporte/.env`, que no se commitea.

S5. Contrato `POST /v1/soporte/chat`:
`{"session_id":"<uuid del navegador>","messages":[{"role":"user"|"assistant","content":"..."}],"turnstile_token":"<opcional>"}`
→ `{"reply":"...","sources":[{"id":"precios","title":"Planes y precios"}],"escalate":false}`.
Validación: 1 a 12 mensajes, primer y último `user`, 1 a 1500 caracteres por mensaje,
`session_id` UUID v4. Violación → 400 con `{"error":"<motivo>"}`. Sin clave del LLM → 503
`{"error":"Todavía no estoy activada en este servidor"}`, el mismo texto que ya muestra
`frontend/components/nexa/nexi-float.tsx:107-112`.

S6. Corpus: "Corpus de conocimiento + docs técnicas". Corpus en `soporte/corpus/*.md` con
frontmatter `id`, `titulo`, `actualizado`, `publico: true`. Se carga al arrancar; falla el
arranque si hay `id` duplicado, frontmatter incompleto o el total supera
`SUPPORT_CORPUS_MAX_BYTES` (defecto 48 000). El corpus se inyecta completo en el system
prompt (sin vector store: el corpus es chico y el RAG queda como trabajo posterior). El
modelo cita secciones con la marca `[[id]]`; una función pura las extrae, las borra del
texto y las devuelve en `sources`. Una marca desconocida se descarta y se registra.
Contenido inicial derivado de `docs/planes-y-costos.md` (planes, precios, prueba de 14
días, facturación) y de la landing, respetando la regla de ese documento: no anunciar
funciones que todavía no existen (link de pago Bold, recordatorio de fiado, venta por peso,
POS sin internet, comandas por estación).

S7. Anti-abuso, porque el costo queda abierto: verificación server-side de Turnstile
(`SUPPORT_TURNSTILE_SECRET`, `POST https://challenges.cloudflare.com/turnstile/v0/siteverify`)
cuando la variable existe; sin la variable se saltea y se registra un warning (modo local).
Además: límite por IP, límite por `session_id` y límite global con un limitador propio
en memoria (`soporte/src/limitador.rs`, sin dependencias extra), tope de mensajes por sesión,
presupuesto diario de tokens en memoria (`SUPPORT_DAILY_TOKEN_BUDGET`, defecto 400 000) y
`SUPPORT_ENABLED=false` como interruptor de corte. Al agotarse la cuota → 429
`{"error":"Probá de nuevo en un rato"}`.

S8. Persistencia mínima en Postgres, migración nueva
`soporte/migrations/YYYYMMDDHHMMSS_soporte_bot.sql` (nunca se aplica a Supabase desde acá;
la aplica Pedro): `support_sessions` (id, ip_hash, ua_hash, creada, último_uso),
`support_messages` (id, sesión, rol, texto, tokens_entrada, tokens_salida, modelo,
latencia_ms, fuentes, creado), `support_feedback` (mensaje, útil bool, creado). Se guarda
el hash de la IP, nunca la IP cruda. Retención 90 días documentada en el runbook. Si
`DATABASE_URL` no está, el servicio arranca igual y no persiste (modo local con warning).

S9. Seguridad y privacidad: el prompt del sistema instruye no pedir datos personales y
no inventar precios; el corpus es la única fuente de precios y planes. Si el modelo intenta
salirse del corpus o el usuario pide algo fuera de alcance (soporte técnico de su cuenta,
reclamos, facturación de un cliente concreto), la respuesta es derivar:
`escalate: true` más el enlace de WhatsApp. Filtro de entrada y salida: se recorta el
historial a los últimos 12 mensajes y se elimina cualquier `[[` malformado. Sin streaming
en v1.

S10. Operación: `GET /v1/health` con `{"status":"ok","llm":"configured"|"disabled"}`,
logs con `tracing` y `session_id`, una línea por turno con tokens y latencia, Dockerfile
propio y un servicio `soporte` en `despliegue/docker-compose.yml` que no publica puertos;
Caddy enruta `handle_path /soporte/*` a `soporte:8081`. La landing deja de ser estática
pura: hace `fetch` al mismo dominio (`/soporte/v1/soporte/chat`), sin claves en el
navegador.

S11. Pruebas: lógica pura sin red ni base (validación de entrada, extracción de fuentes,
construcción del prompt, recorte de historial, política de derivación) con tests unitarios;
el cliente del LLM se prueba con un servidor HTTP falso local; el endpoint con `axum` en
memoria. `soporte/scripts/test.sh` corre `cargo fmt --check && cargo clippy --all-targets
-- -D warnings && cargo test`, mismo patrón que el backend. Las pruebas del backend actual
no se tocan y siguen verdes.

S12. Documentación: "documentación para el modelo" incluye README del servicio
(`soporte/README.md`: variables, endpoints, cómo agregar una sección al corpus, runbook de
costos y corte), `soporte/openapi.yaml` con el contrato de S5, el corpus versionado con
fecha por sección, y una fila nueva en `README.md` para el directorio `soporte/`. Los
textos del bot se escriben en español de Colombia con voseo, cortos, como el resto de la
UI.

## Tasks

- T1 · esqueleto del crate, health, config por entorno, logging — S1, S3, S10 — inline — `feat/soporte-bot`
- T2 · cargador de corpus con validación de frontmatter y presupuesto — S6 — inline — misma rama
- T3 · cliente LLM compatible OpenAI con timeout y mapeo de errores — S4 — inline — misma rama
- T4 · `POST /v1/soporte/chat`: validación, prompt, extracción de fuentes, 503 — S5, S9 — inline — misma rama
- T5 · anti-abuso: Turnstile, límites por IP/global, presupuesto diario, interruptor — S7 — inline — misma rama
- T6 · persistencia y migración de las tres tablas — S8 — inline — misma rama
- T7 · widget del bot en `landing/index.html` contra el servicio — S10 — inline — misma rama
- T8 · suite de pruebas del servicio — S11 — inline — misma rama
- T9 · README, openapi.yaml, Dockerfile, servicio en compose, ruta en Caddy, fila en README — S12, S10 — inline — misma rama
- T10 · arranque local, capturas y guion de demo para documentar el modelo — S12 — inline — misma rama

## Log

- L1 (Pedro, verbatim): "Hola, necesito que explores el proyecto y tenga el contexto del mismo. La idea es crear un microservicio que se conecte al chatbot de la plataforma. Este microservicio es donde se consultará las dudas del usuario con enfoque atención al usuario como consultas y más. La idea es que el bot de la pagina realmente funcione haciendo peticiones al microservicio y este microservicio usará una IA como deepseek para responder estas dudas. Pero antes de implementar eso, asegurate de tener cada apartado de desarrollo cubierto, luego podemos arrancar el proyecto en local para tomar capturas y crear documentación para el modelo"
- L2 (decisiones del usuario, verbatim de las opciones elegidas): "Un bot público para la landing"; "Rust + Axum (como el backend)"; "Corpus de conocimiento + docs técnicas".
- L3 (evidencia del mapeo): el chat del panel va a `POST /v1/assistant/chat` con Anthropic y tools read-only sobre reportes (`backend/src/assistant.rs:93,151-166`); el bot de WhatsApp es una state machine pura sin LLM (`backend/src/whatsapp/engine.rs:21-36`); la landing no tiene bot y sólo reescribe links `wa.me` (`landing/index.html:552-557`); `nexa-backend` es un crate único sin workspace (`backend/Cargo.toml:1-4`); Caddy manda todo a `web:3000` (`despliegue/Caddyfile`); Turnstile sólo existe en el frontend (`frontend/lib/supabase/config.ts:11-13`); no hay CI ni `pgvector` en ninguna migración.
- L4 (corrección de premisa): la opción elegida justificaba Rust con "reusa tenancy/RLS", pero un bot público anónimo no tiene tenant: no hay RLS ni JWT en este servicio. Rust se mantiene por consistencia de runtime y despliegue, no por reutilización de la capa multi-tenant.
- L5 (corrección de premisa): no hay "API key servicio-a-servicio" en el navegador. El control real del bot público es Turnstile server-side más límite por IP y presupuesto de tokens; una clave en HTML sería pública.
- L6 (decisión del usuario, pregunta de precios): "Publicar la tabla completa de planes y precios". El corpus incluye las cifras de `docs/planes-y-costos.md` (50.000 / 70.000 / 90.000 / 170.000 sin IVA) y las bolsas de facturación.
- L7 (hallazgo para Pedro, no resuelto): `landing/index.html:650` anuncia "Pago por link o contra entrega" en el canal WhatsApp, pero `docs/planes-y-costos.md` lista "link de pago Bold" entre las funciones que todavía no existen y no deben anunciarse. El corpus no promete pago por link; la copia de la landing debería corregirse o la función priorizarse.
- L8 (avance 2026-12-07): T1-T5, T7, T8 y T9 escritos en `soporte/`: `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/config.rs`, `src/corpus.rs`, `src/llm.rs`, `src/chat.rs`, `src/limitador.rs`, `corpus/*.md` (6 secciones, 5.265 bytes de cuerpo), `scripts/test.sh`, `env.ejemplo`, `README.md`, `openapi.yaml`, `despliegue/soporte.Dockerfile`, servicio `soporte` en el compose y `handle_path /soporte/*` en el Caddyfile; más el widget en `landing/index.html` y la fila nueva en `README.md`.
- L9 (verificación observada, 2026-12-07): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` → 30 pruebas, 0 fallos. Prueba de punta a punta con proveedor falso local (puerto 9099): ruta feliz 200 con acentos y `sources: [planes-y-precios]`; consulta de cuenta → `escalate: true` con `sources: [soporte]`; `session_id` inválido → 400; conversación que no termina en `user` → 400; 13 mensajes → 400; `SUPPORT_RATE_PER_IP=1` con `X-Forwarded-For` → segundo intento 429 y otra IP 200; sin `SUPPORT_LLM_API_KEY` → 503 con el texto exacto. El HTML de la landing parsea sin etiquetas sin cerrar. No verificado: `docker compose config` (docker no está instalado en esta máquina) ni capturas reales (necesitan la clave de DeepSeek y un navegador).
- L10 (commits): rama `feat/soporte-bot`, sin push (lo hace Pedro): `a5ef12a` servicio, `953224b` contrato/despliegue/docs, `645415b` widget de la landing, `d786cb5` este documento.
- L11 (pendiente por decisión): T6 (persistencia) no se implementó. Necesita dos cosas que no puedo decidir solo: si se guardan conversaciones anónimas (privacidad, retención 90 días) y un Docker con Postgres para poder probar la migración. T10 tampoco: la clave de DeepSeek la pega Pedro en `soporte/.env`.

## Revisión nativa: qué pasó

Tres transacciones, 15 corridas de modelo (~US$0,80 en total). Ninguna terminó en aprobación: las dos primeras las cortó el validador del propio proveedor y la tercera no pudo validarse por presupuesto.

- **Ronda 1 · `review-656e621aac466775`** — 3 revisores + refuter: 6 críticos con tres causas reales (`X-Forwarded-For` leído del extremo que inventa el cliente, widget sin sitekey cuando se activa Turnstile, mapa del limitador sin poda). Corrección de 173 líneas aplicada y commiteada. El validador la rechazó alegando que `.next_back()` sobre `ValueIter` no compila (`REG-001`); `cargo check --all-targets` termina limpio, así que la premisa es falsa. Lineage escalada.
- **Ronda 2 · `review-a75b51611ff800e4`** — 5 críticos, cuatro introducidos por la corrección anterior (presupuesto consultado antes del `await` y cobrado después, tope de IPs no aplicado, hueco del widget con el token de Turnstile, `SUPPORT_ENABLED` ausente del compose). Corrección de 178 líneas. El validador dio `original_criteria.passed: true` y marcó **una** regresión: si el script de Turnstile no cargaba, la espera quedaba colgada. Esa regresión se arregló después; el gate ya no la re-verificó.
- **Ronda 3 · `review-b6f31318f5aea732`** — 3 críticos, todos del control de costo: sin límite global ni por sesión, y presupuesto no duro. La corrección se aplicó (359 líneas de cambio, 44 pruebas verdes) pero el proveedor **rechazó la admisión de la validación**: `actual correction is 359 changed lines, exceeding the frozen budget of 200`. Sólo el código nuevo del límite global y por sesión ya pasa las 250 líneas, así que no entra en ese presupuesto de ninguna manera.

**Cierre por decisión del usuario (2026-12-07):** se cierra sin aprobación nativa, documentando el límite del trámite. El código queda en la rama `feat/soporte-bot`, sin push, con 44 pruebas verdes.

Lo que el gate **no** verificó: los tres críticos de la ronda 3 (límite global, límite por sesión, presupuesto como tope duro) y la regresión de la ronda 2 ya corregida. Lo que el gate **sí** verificó: los cinco críticos de la ronda 2 (`original_criteria.passed: true`).

Follow-ups no bloqueantes que quedaron sin tocar, todos conocidos: bloqueo de IPs nuevas cuando el mapa está lleno (una inundación de 10.000 IPs deja afuera a visitantes legítimos durante la ventana), rechazo de Axum con cuerpo distinto al sobre `{error}` cuando el JSON llega malformado, `es_uuid` acepta UUID con forma v4 falsa, apagado sin SIGTERM (Docker corta con SIGTERM, no SIGINT), delimitador de frontmatter no exige línea sola, `parse_bool` de `SUPPORT_TRUST_PROXY` también falla en silencio, y el `fetch` del widget sin timeout (una conexión colgada deja el chat deshabilitado hasta recargar).

## Log de la feature de endurecimiento

- L12 (corrección de spec, 2026-12-08): S3 y S7 decían `tower_governor`. El crate nunca lo tuvo en `Cargo.toml`: el anti-abuso es un limitador propio en memoria (`soporte/src/limitador.rs`), con ventana por IP, por `session_id`, global y presupuesto diario de tokens. Se corrigen las dos specs para que digan lo que el código hace; no se agrega la dependencia.
- L13 (follow-ups cerrados, 2026-12-08, rama `feat/soporte-bot`): `e493429` pruebas del endpoint con Axum en memoria (`soporte/tests/endpoint.rs`, lo que prometía S11); `2eb8595` todo rechazo del chat responde el sobre `{error}`, JSON malformado incluido; `e459c75` `session_id` exige UUID v4 real (versión y variante); `61e3571` el mapa de límites lleno admite la IP nueva desalojando la ventana más vieja; `8287ec4` el frontmatter cierra sólo en una línea `---` sola; `993d558` apagado ordenado con SIGTERM (antes salía con 143); `263f42c` el widget corta por tiempo sus dos `fetch` y la espera del token de Turnstile. El follow-up de `parse_bool` ya estaba resuelto en `config.rs:interpretar_bool`: no se tocó código.
