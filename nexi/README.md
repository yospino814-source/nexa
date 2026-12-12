# NEXI API v1

Servicio Rust independiente. Solo necesita PostgreSQL, una clave de proveedor y acceso HTTP a los conectores que decida registrar. No necesita credenciales ni tablas de NEXA.

## Puesta en marcha

Para desarrollo exporte `DATABASE_URL` hacia una base vacía dedicada y las variables de proveedor de [.env.example](.env.example). El binario lee el entorno del proceso. La API y los comandos administrativos aplican las migraciones pendientes al arrancar.

```sh
cargo run --locked -- create-project "Mi aplicación"
cargo run --locked
```

El primer comando muestra una vez la clave con formato `UUID.secreto`. Guárdela en un gestor de secretos. El UUID inicial identifica el proyecto. En PostgreSQL se guarda SHA-256 de la clave completa. Para suspenderla establezca `active=false` en la fila de `nexi_projects`. En esa misma fila puede ajustar `system_prompt`, `timezone` (zona IANA, por defecto America/Bogota) y `daily_token_limit`.

Use un proyecto distinto por integración. La clave autoriza al servidor del cliente a afirmar la identidad y los permisos de sus usuarios. Nunca la entregue al navegador ni a un usuario de n8n sin autorización sobre todo el proyecto. El servidor debe resolver los encabezados a partir de la sesión autenticada. Los conectores deben volver a comprobar membresía y permisos.

## Prueba con curl (Bash)

Guarde la clave en `NEXI_API_KEY` mediante su gestor de secretos. Este ejemplo usa jq. El puerto 8090 es local si ejecuta el binario directamente.

```bash
url=http://localhost:8090/v1
headers=(-H "X-Nexi-Api-Key: $NEXI_API_KEY" -H 'X-Nexi-Tenant-Id: tienda-1' \
         -H 'X-Nexi-User-Id: ana' -H 'Content-Type: application/json')
curl -fsS "$url/health"
curl -fsS "${headers[@]}" "$url/graph" \
  -d '{"nodes":[{"id":"cafe","name":"Café"},{"id":"bebidas"}],"edges":[{"from":"cafe","to":"bebidas"}]}'
curl -fsS "${headers[@]}" "$url/graph/refresh" -d '{}'
curl -fsS "${headers[@]}" "$url/graph"
id=$(curl -fsS "${headers[@]}" "$url/conversations" -d '{"channel":"WEB"}' | jq -er .id)
curl -fsS "${headers[@]}" "$url/conversations/$id/messages" \
  -d '{"content":"¿Qué productos tiene en bebidas?","idempotency_key":"consulta-1"}'
curl -fsS "${headers[@]}" "$url/conversations/$id/messages?limit=20"
curl -fsS "${headers[@]}" "$url/conversations/$id"
curl -fsS "${headers[@]}" "$url/conversations?channel=WEB"
curl -fsS "${headers[@]}" "$url/conversations/$id/archive" -d '{}'
curl -fsS "${headers[@]}" "$url/usage"
```

- Solo `GET /v1/health` es público. Una clave inválida devuelve 401. Una conversación ajena devuelve 404. Para chat sin historial use `POST /v1/chat` con `{"messages":[{"role":"user","content":"Hola"}]}`.
- La sede opcional `X-Nexi-Branch-Id` y los permisos de lectura de `X-Nexi-Permissions` (separados por comas) también delimitan historial, memoria y grafo. Mantenga los mismos encabezados al consultar el historial. Para compartir un catálogo reenvíe la instantánea a cada identidad autorizada.
- El grafo acepta un objeto JSON de hasta 512 000 bytes. POST lo sustituye. Refresh acepta una instantánea nueva o `{}` para renovar la marca de tiempo de la actual. NEXI selecciona contexto al contestar. El sistema de origen sigue siendo responsable de actualizar los datos.
- Los mensajes admiten 4000 caracteres. Use una clave de idempotencia distinta por turno. Un turno simultáneo en la misma conversación o la reutilización de la clave con contenido distinto devuelve 409. Se conservan 12 mensajes recientes en contexto y un resumen extractivo de los anteriores.
- El uso diario muestra las llamadas del usuario en el proyecto y negocio, incluidas sus sedes. El límite diario se verifica para todo el proyecto antes de cada ronda (429 al agotarse). El último consumo y los turnos concurrentes pueden sobrepasarlo. Las métricas de tokens dependen de lo reportado por el proveedor.
- Con `NEXI_ROUTING_MODE=free` se prueban Gemini, Groq y OpenRouter en orden, seguidos de DeepSeek, OpenAI y Anthropic si tienen clave. Hay una segunda pasada si fallan. Las tarifas y cuotas dependen del proveedor. Configure solo las claves que desea usar. El ejemplo de VPS limita cada intento a 3500 ms.

## VPS y Caddy

Desde esta carpeta prepare un archivo de entorno privado basado en `.env.example`. Use una contraseña aleatoria apta para URL, por ejemplo generada con `openssl rand -hex 32`. El Compose espera ese archivo como `.env`. La red externa `n8n_evoapi` debe existir.

```sh
docker compose -f docker-compose.vps.yml up -d --build
docker compose -f docker-compose.vps.yml exec nexi-api nexi create-project "NEXA POS"
```

El Postgres 17 usa un volumen persistente en una red privada. La API escucha en `http://nexi-api:8090` dentro de la red compartida. Ningún servicio publica puertos del host. Para HTTPS agregue al Caddy de n8n-instalacion, conectado a esa misma red, un bloque con su dominio y DNS válidos.

```caddyfile
nexi.example.com {
    reverse_proxy nexi-api:8090
}
```

En n8n configure un nodo **HTTP Request** con credencial **Header Auth** llamada `X-Nexi-Api-Key`. Use POST a `http://nexi-api:8090/v1/conversations`, Body JSON `{}` y los encabezados de negocio y usuario de la sección anterior. En otro nodo envíe POST a `http://nexi-api:8090/v1/conversations/{{$json.id}}/messages` con los mismos encabezados y el campo `content`. La respuesta está en `assistant_message.content`. No registre claves ni cargas firmadas en logs.

## Conectar NEXA POS

1. En la configuración privada de la API del POS establezca `NEXI_API_URL=http://nexi-api:8090`, `NEXI_API_KEY` y `NEXI_CONNECTOR_SECRET` (aleatorio de 32 bytes o más). En la API NEXI añada ese último valor bajo `NEXI_CONNECTOR_SECRET_<uuid>` usando el UUID del proyecto en minúsculas **sin guiones**. Recree nexi-api para cargarlo.
2. Para el Compose de NEXA use el archivo adicional `despliegue/docker-compose.nexi.yml` que conecta solo la API con la red externa y asigna el alias `nexa-api`. Si ya tiene un despliegue propio conserve sus archivos y el alias equivalente. En un VPS con Caddy compartido levante solo los servicios necesarios. El servicio caddy del Compose base del POS publica 80/443.
3. Desde la raíz del repositorio conjunto, con la variable `PROJECT_ID` que contiene el UUID con guiones, registre las herramientas. Solo el administrador del servicio puede configurar destinos.

```sh
docker compose -f despliegue/docker-compose.yml -f despliegue/docker-compose.nexi.yml up -d --build api
docker compose -f despliegue/docker-compose.yml -f despliegue/docker-compose.nexi.yml exec -T api nexa-backend nexi-tools |
  docker compose -f nexi/docker-compose.vps.yml exec -T nexi-api nexi register-tools "$PROJECT_ID" http://nexa-api:8080/v1/nexi/connector
```

El POS mantiene el contrato de NexiFloat y /nexi, sincroniza su grafo y consulta el consumo remoto para el resumen diario. WhatsApp administrativo sigue en el POS. El historial local se conserva en NEXA y no se migra automáticamente. Para volver al motor local quite la URL y la clave del entorno del POS y reinicie su API. Si el servicio externo está configurado y falla, el POS informa del error sin duplicar el turno localmente.

## Otros conectores

```sh
echo '[{"tool_name":"catalogo","description":"Consulta el catálogo","parameters_schema":{"type":"object","properties":{}},"required_permission":"catalog:read"}]' |
  nexi register-tools "$PROJECT_ID" https://cliente.example.com/lectura
```

Envíe `X-Nexi-Permissions: catalog:read` desde su servidor. NEXI solo realiza GET sin redirecciones al destino registrado. Use HTTPS fuera de redes privadas de confianza y un secreto diferente por proyecto. El conector debe aceptar únicamente operaciones de lectura registradas, verificar el secreto y la firma en tiempo constante, comprobar el tiempo y devolver JSON de hasta 64 000 bytes.

| Encabezado | Contenido |
|---|---|
| X-Nexi-Connector-Secret | Secreto configurado por proyecto |
| X-Nexi-Payload | JSON UTF-8 en base64url sin relleno con tenant, user, branch, tool, input y timestamp Unix en segundos |
| X-Nexi-Signature | HMAC-SHA256 del valor literal de X-Nexi-Payload con el secreto, codificado en base64url sin relleno |

El conector del POS admite un desfase de 60 segundos. Vuelve a consultar la membresía con RLS y los permisos de la herramienta, incluidos los filtros de costos y márgenes. El grafo del POS se envía por separado para mantener las herramientas de solo lectura.

## Validación

Exporte `NEXI_TEST_URL` con una base PostgreSQL descartable antes de ejecutar las pruebas. Sin esa variable se omite el ejercicio SQL. Los proveedores de prueba responden en localhost.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
