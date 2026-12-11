# Eficiencia y observabilidad del bot de soporte (caché del proveedor + latencia)

Primera tanda del plan de eficiencia elegido por el usuario: hacer visible el ahorro que el
proveedor ya aplica y cerrar el pendiente de observabilidad que la spec S10 prometía.

## Specs

S1. Alcance elegido (verbatim, opción del usuario): "Empesar por caché + observabilidad" —
"Activar prompt caching del proveedor, agregar latencia y costo por turno al log, y un id de
correlación. Barato, ahorro directo, cierra el pendiente de S10."

S2. El caché no se implementa acá: es del proveedor. La documentación de DeepSeek dice que
el "Context Caching on Disk" está activo por defecto, sin cambios de código, y que el uso se
reporta en `usage.prompt_cache_hit_tokens` y `usage.prompt_cache_miss_tokens`, que suman
`prompt_tokens` (api-docs.deepseek.com/guides/kv_cache). El servicio tiene que **medirlo**,
no reimplementarlo, y no debe meter nada variable antes del system prompt que rompa el
prefijo cacheable.

S3. El presupuesto diario de tokens **no cambia**: un hit sigue contando como token de
entrada, así que el tope duro queda conservador. El log sí debe distinguir cuántos tokens de
entrada salieron del caché, que es lo que explica el ahorro real.

S4. Una línea por turno, sin PII, con: `session_id` (el id de correlación entre widget y
servidor), latencia en milisegundos, tokens de entrada y salida, tokens de caché (hit/miss),
cantidad de fuentes citadas y `escalate`. La spec S10 del documento de soporte ya prometía
"tokens y latencia"; hoy sólo hay tokens.

S5. Ausencia tolerada: si el proveedor no devuelve los campos de caché (otro modelo, otro
proveedor compatible), se reportan en cero y el turno funciona igual. Nada de `unwrap` sobre
`usage`.

S6. Documentación: `soporte/README.md` explica cómo leer la línea del turno, qué significa un
hit de caché y la condición que lo habilita (prefijo idéntico desde el token cero).

## Tasks

- T1 · El cliente del proveedor lee `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens` y los expone en la respuesta — S2, S5 — inline — `5a07c23`
- T2 · El turno loguea latencia y caché, y el README enseña a leerlo — S3, S4, S6 — inline — `7b3352a`

## Log

- L1 (usuario, verbatim): "Antes de continuar, me gustaría implementar algunas cosas para ayudar en la eficiencia." con los cinco pilares: identidad base, RAG, guardrails, caché y routing, observabilidad y evals.
- L2 (relevamiento, 2026-12-08): de los cinco pilares, la identidad base existe en los dos asistentes (`soporte/src/chat.rs` y `backend/src/assistant.rs`), el RAG no existe ni conviene con 5.843 bytes de corpus, los guardrails son parciales (Turnstile y validación sí; anti-injection y PII no), el control de gasto existe pero no hay ahorro ni routing, y la observabilidad cubre tokens pero no latencia ni caché y no hay CI ni evals de prompt.
- L3 (decisión del usuario, verbatim de la opción elegida): "Empesar por caché + observabilidad".
- L4 (verificación externa, 2026-12-08): la documentación de DeepSeek confirma que el caché por disco está activo por defecto y que el uso se reporta en `usage.prompt_cache_hit_tokens` y `usage.prompt_cache_miss_tokens`; el hit cuesta del orden de un 10% del input normal. Por eso la tarea es medir, no activar.
- L5 (verificación observada, 2026-12-08): `cd soporte && ./scripts/test.sh` → fmt y clippy limpios, **70 pruebas verdes** (54 unitarias + 16 del endpoint). RED del T1 observado antes de implementar: `error[E0609]: no field prompt_cache_hit_tokens on type Completion`. La línea de log sí quedó asertada: `el_turno_loguea_latencia_y_cache_sin_datos_del_visitante` instala un subscriptor global con escritor en memoria y exige `latencia_ms`, los dos contadores de caché, el id de sesión y que el texto del visitante **no** aparezca. Cierra el item 6 de riesgo que había quedado abierto con 71 pruebas verdes en total.
- L6 (pendiente conocido): el resto de los pilares de eficiencia sigue afuera. Guardrails (anti-injection y PII) es el hueco de seguridad real, sobre todo en `backend/src/assistant.rs` donde el texto de las tools viene del tenant; después evals de prompt con CI, que hoy no existe. Caché de respuestas y routing no se justifican sin datos de tráfico; RAG no se justifica con 5.843 bytes de corpus.
