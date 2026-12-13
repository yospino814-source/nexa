# Publicar Nexa POS en el VPS

## VPS con Caddy existente en n8n-instalacion

Desde `despliegue`, compruebe que Caddy y n8n pertenecen a `n8n_evoapi`. Conserve las imágenes anteriores y el proyecto Compose actual. Valide la configuración sin imprimir los valores interpolados.

```sh
docker network inspect n8n_evoapi --format '{{.Name}}'
docker compose -f docker-compose.yml -f docker-compose.nexi.yml config -q
docker compose -f docker-compose.yml -f docker-compose.nexi.yml up -d --build db api web soporte
```

Al especificar los cuatro servicios se evita arrancar un segundo Caddy. El PostgreSQL del POS permanece en la red privada. Traslade las rutas del Caddyfile al proxy existente conservando el recorte de `/soporte` y sustituya los hosts internos `web`, `api` y `soporte` por `nexa-web`, `nexa-api` y `nexa-soporte` con los mismos puertos. No publique el puerto de soporte en el host. Valide la configuración antes de recargar Caddy.

Compruebe desde n8n `GET http://nexa-soporte:8081/v1/health`. Verifique `enabled`, `corpus.sections`, `turnstile` y `llm` por separado. Un HTTP 200 de salud permite que el modelo esté desactivado. Consulte [el piloto](n8n/PILOTO.md) antes de publicar cambios. Para revertir, restaure las imágenes y el Compose anteriores del mismo proyecto, recree solo los servicios modificados y restaure las rutas previas del proxy. Conserve los volúmenes de datos.

Guía para instalar Nexa en un VPS con 8 GB de RAM y 4 vCPU.

**Estado:** Nexa corre 100% autocontenido en el VPS con **PostgreSQL 17 en Docker** y **autenticación propia en Rust** (Argon2 + JWT HS256 + refresh token rotativo en cookie `HttpOnly` + correos por Resend). No requiere Supabase.

## Cómo queda armado

```text
Internet -> Caddy (HTTPS, puertos 80 y 443) -> Next.js -> API Rust -> PostgreSQL 17
```

Caddy obtiene y renueva el certificado HTTPS solo. La API, el frontend y PostgreSQL no quedan expuestos a internet.

## Lo que necesitás antes

1. **Un dominio**, con un registro `A` apuntando a la IP del VPS. Por ejemplo, `app.tudominio.com`.
2. **Docker y Docker Compose** en el VPS. Estos pasos suponen Ubuntu o Debian.
3. **Cuenta de Resend** con el dominio verificado para enviar correos de verificación de cuenta y recuperación de contraseña (`RESEND_API_KEY` y `MAIL_FROM`).

## Cómo queda el disco

```text
/opt/nexa/              <- clon único de nexa/, rama feat/m18-demo
  backend/
  frontend/
  despliegue/           <- acá se corre docker compose
```

Es un **solo repositorio** (`yospino814-source/nexa`). La carpeta `despliegue/` viaja dentro del repositorio: no hay que copiarla a mano.

## Primer despliegue (orden obligatorio)

Seguí este orden. No lo cambies.

### 1. Firewall

```sh
sudo ufw allow OpenSSH
sudo ufw allow 80/tcp
sudo ufw allow 443
sudo ufw enable
```

### 2. Clonar el repositorio

```sh
sudo mkdir -p /opt/nexa && sudo chown "$USER" /opt/nexa
cd /opt/nexa
git clone -b feat/m18-demo https://github.com/yospino814-source/nexa .
```

### 3. Variables de entorno

```sh
cd /opt/nexa/despliegue
cp .env.ejemplo .env
chmod 600 .env
nano .env
```

Llenás `DOMINIO`, `POSTGRES_PASSWORD`, `AUTH_JWT_SECRET` (`openssl rand -hex 32`), `RESEND_API_KEY` y `MAIL_FROM`.
`POSTGRES_PASSWORD` y `AUTH_JWT_SECRET` son secretos: nunca los pegues en un chat ni los subas a git.

### 4. Levantar Postgres y aplicar migraciones

```sh
cd /opt/nexa/despliegue
docker compose up -d db
./migrar.sh
```

### 5. Arrancar toda la pila

```sh
cd /opt/nexa/despliegue
docker compose up -d --build
docker compose ps
```

La primera vez tarda varios minutos: compila Rust y Next.js.

### 6. Comprobar

```sh
./verificar.sh DOMINIO
```

---

## Actualizaciones

```sh
cd /opt/nexa && git pull
cd despliegue && ./respaldos/respaldar.sh   # respaldo antes de cualquier cambio
./migrar.sh                                 # aplica solo las migraciones nuevas
docker compose up -d --build
./verificar.sh DOMINIO
```

**Rollback:** si algo sale mal, volvés al commit anterior y reconstruís:

```sh
cd /opt/nexa && git checkout <hash-del-commit-anterior>
cd despliegue && docker compose up -d --build
```

---

## Respaldos

Los respaldos los hace `pg_dump` directamente desde el contenedor `db` (`postgres:17`).

### Hacer un respaldo

```sh
./respaldos/respaldar.sh
```

Genera `respaldos/salida/nexa-AAAAMMDD-HHMM.dump`. Los archivos con más de 30 días se borran solos. El registro queda en `respaldos/registro.log`.

**Guardá el `.dump` fuera del VPS** (disco local, S3, etc.); si el VPS se pierde, el respaldo se pierde con él.

### Restaurar

```sh
export DATABASE_URL=$(grep DATABASE_URL .env | cut -d= -f2-)
./respaldos/restaurar.sh respaldos/salida/nexa-AAAAMMDD-HHMM.dump
```

El script te pide escribir `RESTAURAR` (en mayúsculas) antes de hacer cualquier cambio.

---

## Comprobar el despliegue

```sh
./verificar.sh DOMINIO
```

El script comprueba, con `✓` o `✗` por punto:

1. `https://DOMINIO/api/v1/health` responde 200.
2. `https://DOMINIO/api/v1/health/db` responde 200. Falla si `DATABASE_URL` está mal.
3. `https://DOMINIO/login` responde 200 y contiene `Nexa`.
4. El certificado HTTPS es válido y le faltan más de 10 días para vencer.
5. `http://DOMINIO` redirige a `https://`.
6. `https://DOMINIO/api/v1/context` sin token devuelve 401, no 200. Si devuelve 200, la API está abierta: fallo grave.
7. `docker compose ps` muestra `api`, `web` y `caddy` en `running` y `api` como `healthy` (se omite si `docker` no está disponible donde se corre el script).

---

## Disco y memoria

El disco del VPS se llena con la caché de builds de Rust. Después de cada actualización:

```sh
docker system df
docker builder prune -f
docker image prune -f
```

El `docker-compose.yml` limita `api` y `web` a 1 GB de RAM cada uno. Ese límite aplica al contenedor en ejecución, no al build. Si el build de Rust muere por falta de memoria, bajá la concurrencia de cargo: en `despliegue/.env` poné `CARGO_BUILD_JOBS=2` y volvé a correr `docker compose up -d --build`.

El VPS tiene 8 GB de RAM y 4 vCPU.

---

## Problemas comunes

| Síntoma | Qué revisar |
|---|---|
| El dominio no abre o no hay HTTPS | Que el registro `A` ya apunte al VPS y que los puertos 80 y 443 estén abiertos. Ver `docker compose logs caddy`. |
| La API se reinicia | `docker compose logs api`. Casi siempre es `DATABASE_URL`. |
| `/api/v1/health` responde, pero `/health/db` no | Revisar `docker compose logs db` y que `POSTGRES_PASSWORD` coincida con el volumen `pg_data`. |
| El login devuelve 401 en todo | Revisar que `AUTH_JWT_SECRET` tenga al menos 32 caracteres y que las cookies `Secure` corran detrás de HTTPS (Caddy). |
| Se llena el disco | `docker system df`, luego `docker builder prune -f` y `docker image prune -f`. Correrlo después de cada actualización. |
| El build de Rust muere | Poner `CARGO_BUILD_JOBS=2` en `.env` y reconstruir. |

---

## Si cambian las variables públicas

`NEXT_PUBLIC_TURNSTILE_SITE_KEY` queda fijada al compilar el frontend. Si cambia, hay que volver a correr `docker compose up -d --build`.

---

## Nunca en el chat ni en git

`POSTGRES_PASSWORD`, `AUTH_JWT_SECRET`, `RESEND_API_KEY`, `DATABASE_URL` ni ninguna otra contraseña o llave. Si se exponen accidentalmente, se rotan de inmediato.
