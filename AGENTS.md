# Índice de código

Para tareas que requieran explorar o modificar código, si Codegraph está disponible e inicializado, ejecuta `codegraph sync` desde la raíz antes de consultar el índice y al finalizar los cambios. En PowerShell de Windows puede usarse `codegraph.cmd sync`.

Usa el índice para localizar símbolos y relaciones; verifica los detalles en los archivos fuente. Si Codegraph falla o no está instalado, continúa con búsquedas de texto y comunica la limitación cuando sea relevante.

Las instrucciones específicas de cada directorio siguen siendo aplicables.

## Depuración y corrección de fallos

- Reproduce siempre el fallo con una prueba automatizada antes de modificar el código de producción.
- Confirma que la prueba falla por el motivo esperado e identifica la causa raíz.
- Si un bloqueo técnico impide reproducir el fallo, documéntalo antes de continuar.
- Aplica el cambio mínimo necesario, comprueba que la prueba pasa y ejecuta las pruebas de regresión relacionadas.

## Cambios quirúrgicos

- Modifica únicamente los archivos necesarios. Evita refactorizaciones ajenas al problema y abstracciones innecesarias.
- Preserva los contratos de API y las reglas de negocio.
- No actualices dependencias sin autorización ni elimines pruebas para conseguir una ejecución exitosa.

## Verificación obligatoria

- En Rust, ejecuta `cargo check` y `cargo test` según corresponda en los servicios afectados.
- En el frontend, ejecuta `npm run lint`, `npm run build` y las pruebas relacionadas.
- Verifica los flujos de interfaz afectados con Playwright cuando esté disponible.
- En n8n, prueba con eventos simulados y entregas deshabilitadas.
- No declares una corrección completada sin evidencia. Informa qué comprobaste y qué quedó pendiente.

## Seguridad

- No expongas secretos, tokens ni credenciales.
- No utilices datos de producción en pruebas automatizadas.
- Revisa el contenido de los scripts externos antes de ejecutarlos.
- No apliques correcciones automáticas de dependencias sin autorización.
- No modifiques producción sin autorización explícita del usuario. Cuando el usuario autorice operar en el VPS de NEXA mediante `despliegue/vps-nexa.ps1`, respeta siempre los límites de seguridad: respaldar la BD antes de migrar, nunca borrar volúmenes ni bases de datos, nunca imprimir o commitear `.env`/secretos y nunca arrancar el `caddy` de NEXA.

## Despliegue en el VPS de producción (regla obligatoria para cualquier IA)

### Ruta de entrada al VPS (para Antigravity, Codex y uso manual)

El acceso SSH al VPS de NEXA ya está configurado localmente en `~/.ssh/config-nexa` bajo el alias `vps-nexa` (sin exponer IPs, usuarios ni llaves en el repositorio).

Usa siempre el script unificado `despliegue/vps-nexa.ps1` desde la raíz de `nexa/` (resuelve automáticamente `-F ~/.ssh/config-nexa` y evita errores de comillas de Windows PowerShell 5.1):

```powershell
# Inspección de solo lectura
.\despliegue\vps-nexa.ps1 status
.\despliegue\vps-nexa.ps1 diff
.\despliegue\vps-nexa.ps1 logs api -Lines 80   # servicios: api, web, soporte, db, caddy

# Operaciones en el VPS (solo bajo autorización explícita del usuario)
.\despliegue\vps-nexa.ps1 exec "<comando-bash-en-~/nexa>"
.\despliegue\vps-nexa.ps1 deploy               # respaldo BD -> pull -> migrar -> up -d --build (sin caddy)
.\despliegue\vps-nexa.ps1 fix-502              # reconecta web/api/soporte a n8n_evoapi
```

Conexión SSH directa equivalente (si se necesita invocar `ssh` manualmente):

```powershell
ssh -F "$env:USERPROFILE\.ssh\config-nexa" -o BatchMode=yes vps-nexa "<comando>"
```

Cuando el usuario pida los comandos para subir o desplegar cambios de NEXA al VPS, entrega **siempre** este procedimiento exacto (sin inventar rutas ni levantar otro Caddy):

- **Ruta del repositorio en el VPS:** `~/nexa` (carpeta de despliegue: `~/nexa/despliegue`, **no** `/opt/nexa`).
- **Proxy HTTPS compartido:** el VPS usa `n8n-instalacion-caddy-1` en la red externa `n8n_evoapi`. **Nunca** arrancar el servicio `caddy` de NEXA.
- **Red obligatoria:** los contenedores `despliegue-web-1`, `despliegue-api-1` y `despliegue-soporte-1` **deben** quedar conectados a `despliegue_default` **y** `n8n_evoapi` (con alias `nexa-web`, `nexa-api`, `nexa-soporte`). Si se ejecuta `docker compose up` sin `-f docker-compose.nexi.yml`, la página devuelve **HTTP 502**.

### Comandos exactos de despliegue (en la terminal SSH Linux del VPS)

```bash
# 1. Respaldo rápido de BD antes de migrar
cd ~/nexa/despliegue
docker compose exec -T db pg_dump -U "${POSTGRES_USER:-nexa}" "${POSTGRES_DB:-nexa}" > "/tmp/backup-nexa-$(date +%F-%H%M).sql"

# 2. Traer cambios del repositorio
cd ~/nexa
git pull --ff-only

# 3. Aplicar migraciones SQL pendientes
cd ~/nexa/despliegue
./migrar.sh

# 4. Reconstruir y levantar usando AMBOS archivos Compose (nunca incluir caddy)
docker compose -f docker-compose.yml -f docker-compose.nexi.yml up -d --build db api web soporte

# 5. Verificar que api, web y soporte estén en despliegue_default y n8n_evoapi
docker ps --format "table {{.Names}}\t{{.Status}}\t{{.Networks}}"
```

### Recuperación inmediata ante HTTP 502 (si `web` o `soporte` quedaron solo en `despliegue_default`)

```bash
docker network connect --alias nexa-web n8n_evoapi despliegue-web-1
docker network connect --alias nexa-api n8n_evoapi despliegue-api-1
docker network connect --alias nexa-soporte n8n_evoapi despliegue-soporte-1
```