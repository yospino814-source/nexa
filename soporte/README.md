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

## Desarrollo local

```sh
cd soporte
cp env.ejemplo .env      # y pegá SUPPORT_LLM_API_KEY
cargo run
curl -s localhost:8081/v1/health | jq
```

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
- **Logs**: una línea por turno con `session_id`, cantidad de mensajes, tokens y fuentes.
- **Apagado**: `SIGTERM` (lo que manda Docker) y `SIGINT` cierran en orden. El drenaje tiene
  tope —`SUPPORT_TIMEOUT_SECS` más 2 s, para que la consulta más larga pueda terminar— y
  después el proceso corta igual; el `stop_grace_period` del compose (20 s) queda por encima
  para que el corte ordenado gane al `SIGKILL`.
