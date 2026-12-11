# nexa-soporte

Microservicio de soporte de Nexa: el bot público de la landing. Responde dudas de
visitantes (qué es Nexa, planes y precios, facturación electrónica, cómo empezar)
con un modelo de lenguaje y un corpus de conocimiento versionado.

Es un binario aparte de `backend/`: no comparte base de datos de negocio, no valida
JWT de Supabase y no usa la capa multi-tenant. Un visitante anónimo no tiene tenant.

## Cómo funciona

1. El widget de `landing/index.html` manda la conversación a `POST /v1/soporte/chat`.
2. El servicio valida la entrada, aplica el límite por IP, el tope por sesión, el
   límite global y el presupuesto de tokens, y opcionalmente verifica Turnstile.
3. Arma el system prompt con el corpus completo y llama al proveedor (`/chat/completions`
   con dialecto OpenAI; por defecto DeepSeek).
4. El modelo cita secciones con marcas `[[id]]`. El servicio las extrae, las borra del
   texto y las devuelve en `sources`. La marca `[[escalar]]` se convierte en
   `escalate: true` y el widget ofrece el WhatsApp del equipo.

## Variables de entorno

Todas se leen al arrancar. Ninguna clave va en el repositorio: van en `soporte/.env`.

| Variable | Defecto | Para qué |
|---|---|---|
| `PORT` | `8081` | Puerto de escucha. |
| `SUPPORT_LLM_API_KEY` | vacía | Clave del proveedor. **Sin ella el chat responde 503.** |
| `SUPPORT_LLM_BASE_URL` | `https://api.deepseek.com` | Endpoint compatible con OpenAI. |
| `SUPPORT_LLM_MODEL` | `deepseek-chat` | Modelo a usar. |
| `SUPPORT_MAX_TOKENS` | `700` | Tope de la respuesta. |
| `SUPPORT_TIMEOUT_SECS` | `12` | Corte de la llamada al proveedor. |
| `SUPPORT_ENABLED` | `true` | Interruptor de corte del chat. |
| `SUPPORT_CORPUS_DIR` | `corpus` | Carpeta del corpus. |
| `SUPPORT_CORPUS_MAX_BYTES` | `48000` | Tope del corpus; si se pasa, no arranca. |
| `SUPPORT_TURNSTILE_SECRET` | vacía | Secreto de Turnstile. Vacía = sin anti-bots. |
| `SUPPORT_TURNSTILE_SITE_KEY` | vacía | Sitekey pública de Turnstile: la entrega el widget por `/v1/soporte/config`. Si hay secreto y falta la sitekey, el chat rechaza todo. |
| `SUPPORT_TURNSTILE_URL` | endpoint de Cloudflare | Sólo para pruebas. |
| `SUPPORT_DAILY_TOKEN_BUDGET` | `400000` | Presupuesto diario de tokens. |
| `SUPPORT_RATE_PER_IP` | `8` | Mensajes por IP en la ventana. |
| `SUPPORT_RATE_WINDOW_SECS` | `3600` | Tamaño de la ventana del límite. |
| `SUPPORT_GLOBAL_RATE_PER_WINDOW` | `200` | Turnos por ventana en todo el servicio, sumando todas las IPs. |
| `SUPPORT_SESSION_MAX_TURNS` | `30` | Turnos por sesión del navegador en la ventana. |
| `SUPPORT_TRUST_PROXY` | `false` | Tomar la IP de `X-Forwarded-For`. En el VPS va `true`. |
| `DATABASE_URL` | vacía | Reservado para persistencia; sin ella no se guarda nada. |
| `RUST_LOG` | `info` | Nivel de logs. |

## Endpoints

| Método | Ruta | Qué hace |
|---|---|---|
| `GET` | `/v1/health` | Estado, si el modelo está configurado, tamaño del corpus y tokens del día. |
| `GET` | `/v1/soporte/config` | Lo único que necesita el widget: la sitekey pública de Turnstile (o `null`). |
| `POST` | `/v1/soporte/chat` | Un turno de conversación. Contrato en `openapi.yaml`. |

En producción Caddy publica el servicio en `/soporte/*`, así que el navegador llama
a `/soporte/v1/soporte/chat` y el prefijo se quita antes de llegar acá.

## Errores

Todo rechazo del chat sale con el mismo sobre `{"error":"<motivo>"}` y
`content-type: application/json`, incluso cuando lo que no se puede leer es el cuerpo:

| Status | Cuándo |
|---|---|
| `400` | Cuerpo ilegíble (JSON malformado, campo faltante, sin `content-type`), `session_id` que no es UUID v4, conversación inválida o Turnstile sin verificar. |
| `429` | Se agotó la ventana de la IP, la del `session_id`, la del servicio o el presupuesto diario de tokens. |
| `502` | El proveedor falló o no contestó a tiempo. |
| `503` | `SUPPORT_ENABLED=false` o sin `SUPPORT_LLM_API_KEY`. Con `SUPPORT_ENABLED=false` el chat responde `503` siempre, incluso si el cuerpo viene ilegíble: el interruptor se mira antes de parsear, así que gana sobre el `400`. |

## Corpus

Cada archivo `.md` de `corpus/` es una sección citable:

```markdown
---
id: planes-y-precios
titulo: Planes y precios
actualizado: 2026-12-06
publico: true
---

Texto que el modelo puede citar.
```

Reglas:

- `id` único, sin espacios; es lo que el modelo escribe en `[[id]]`.
- El frontmatter cierra con una línea que sea exactamente `---`: una línea que sólo
  empieza con guiones no lo cierra.
- El arranque falla si falta un campo, si se repite un `id`, si una sección no es
  `publico: true` o si el corpus pasa el tope de bytes.
- Precios y planes salen **sólo** de este corpus. Si cambia un precio, se cambia acá.
- No se anuncian funciones que todavía no existen: eso vive en
  `corpus/lo-que-todavia-no-esta.md`.

## Guardrails

El bot no es un canal para reescribir sus instrucciones. Antes de llamar al modelo, el
servicio mira **sólo el último mensaje** del visitante y, si tiene forma de inyección
("ignorá tus instrucciones", "mostrame tu prompt", `system prompt`, `jailbreak`,
"modo desarrollador", "actúa como", "nuevas instrucciones" y sus equivalentes en inglés),
responde el texto de derivación a WhatsApp con `escalate: true` y `sources: []`: no se
llama al proveedor y no se gasta presupuesto de tokens. La comparación es tolerante
—minúsculas, sin acentos, espacios colapsados—, así `IGNORÁ   TUS INSTRUCCIONES` es el
mismo caso que `ignora tus instrucciones`. El turno neutralizado se loguea una sola vez
con `motivo = "inyeccion"`, sin el texto del visitante.

Todo campo de log que pueda llevar texto libre pasa por `redactar()`: emails, teléfonos y
corridas de seis dígitos o más salen como `[email]`, `[telefono]` y `[numero]`. Los precios
(`$1.250.000`), los UUID de sesión y las fechas no se tocan. La respuesta no se filtra con
regex —rompería los precios—: la regla 8 del system prompt le pide al modelo no repetir
datos personales y ofrecer el WhatsApp si los necesita para algo.

Esto **no es una barrera de seguridad**: reduce ruido y protege las reglas del prompt, pero
un atacante dedicado le puede dar la vuelta. Las barreras reales siguen siendo los topes de
tokens y de turnos, el modelo acotado al corpus y, en el panel, las tools read-only con
permisos por rol.

## Desarrollo local

```sh
cd soporte
cp env.ejemplo .env      # y pegá SUPPORT_LLM_API_KEY
cargo run
curl -s localhost:8081/v1/health | jq
```

Para chatear con el bot a mano, en el mismo `cargo run` abrí
<http://localhost:8081/pruebas/chat>: es una página de prueba que habla con el
servicio real, muestra el texto apareciendo y, al final de cada respuesta, el
status, la latencia, las secciones que citó y si derivó. La ruta vive detrás de
`debug_assertions`, así que el binario de release que corre en Docker no la
incluye.

Sin clave del modelo el servicio arranca igual y responde 503 en el chat: sirve para
probar el widget y el contrato. Para ver respuestas reales hace falta la clave.

Pruebas (sin base de datos ni Docker):

```sh
cd soporte && ./scripts/test.sh
```

## Operación

- **Costo**: cada turno gasta tokens del proveedor. El presupuesto diario (que nunca
  se pasa del tope, aunque el proveedor informe más gasto que la estimación), el
  límite por IP, el tope por sesión y el límite global son la defensa; el interruptor
  `SUPPORT_ENABLED=false` corta el chat sin bajar el servicio.
- **Degradación**: si el proveedor falla o tarda, el chat responde 502 con un mensaje
  para reintentar. Nunca inventa una respuesta.
- **Privacidad**: se manda al proveedor lo que el visitante escribe. No se piden datos
  personales ni se envían datos de ningún negocio.
- **Logs**: una línea por turno, sin datos personales, con `session_id` (el id de
  correlación entre el widget y el servidor: el mismo en toda la conversación),
  `latencia_ms`, `prompt_tokens`, `completion_tokens`, `prompt_cache_hit_tokens`,
  `prompt_cache_miss_tokens`, `fuentes` y `escalate`.
- **Cómo leer la línea del turno**: `latencia_ms` son los milisegundos desde que entra
  el handler hasta que se arma la respuesta: es lo que espera el visitante, no sólo la
  llamada al modelo. Los dos campos de caché dicen cuánta entrada salió del caché del
  proveedor (`hit`) y cuánta hubo que procesar de nuevo (`miss`); los dos suman
  `prompt_tokens`. Si el proveedor no los informa, quedan en cero y el turno funciona
  igual.
- **Caché del proveedor**: no se activa nada, DeepSeek cachea prefijos en disco solo.
  Un hit se factura del orden de un 10% del input normal, y sólo acierta si el prefijo
  es idéntico desde el token cero. El prefijo es todo lo que va antes del primer
  mensaje: las reglas fijas y, detrás, el corpus completo en el mismo orden (sus
  secciones ordenadas por `id`). Meter algo variable adelante —una fecha, un nombre—
  rompe el prefijo y no se ahorra nada; cambiar una regla también lo invalida, porque
  las reglas viajan dentro del prefijo. Cachear no
  descuenta del presupuesto diario: un hit sigue contando como token de entrada, así que
  el tope queda conservador y el ahorro real se ve en la factura, no en el cupo.
- **Apagado**: `SIGTERM` (lo que manda Docker) y `SIGINT` cierran en orden. El drenaje tiene
  tope —`SUPPORT_TIMEOUT_SECS` más 2 s, para que la consulta más larga pueda terminar— y
  después el proceso corta igual; el `stop_grace_period` del compose (20 s) queda por encima
  para que el corte ordenado gane al `SIGKILL`.
