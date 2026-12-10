#!/usr/bin/env bash
# respaldar.sh — Vuelca la base Postgres a un archivo .dump local.
# Por defecto respalda el contenedor `db` de docker-compose.yml; también acepta
# DATABASE_URL=<url> ./respaldos/respaldar.sh para respaldar otra instancia.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DEPLOY_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
SALIDA="$SCRIPT_DIR/salida"
mkdir -p "$SALIDA"

if [[ -f "$DEPLOY_DIR/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "$DEPLOY_DIR/.env"
  set +a
fi

FECHA="$(date +%Y%m%d-%H%M)"
ARCHIVO="$SALIDA/nexa-$FECHA.dump"

echo "Respaldando base de datos..."
if [[ -n "${DATABASE_URL:-}" ]]; then
  DUMP_OK=0
  pg_dump --no-owner --no-acl -Fc "$DATABASE_URL" -f "$ARCHIVO" && DUMP_OK=1 || DUMP_OK=0
else
  PG_USER="${POSTGRES_USER:-nexa}"
  PG_DB="${POSTGRES_DB:-nexa}"
  DUMP_OK=0
  docker compose -f "$DEPLOY_DIR/docker-compose.yml" exec -T db \
    pg_dump --no-owner --no-acl -Fc -U "$PG_USER" -d "$PG_DB" > "$ARCHIVO" && DUMP_OK=1 || DUMP_OK=0
fi

if [[ "$DUMP_OK" == "1" ]]; then
  TAMANO="$(du -sh "$ARCHIVO" | cut -f1)"
  RESULTADO="ok"
  echo "Respaldo guardado en: $ARCHIVO ($TAMANO)"
else
  RESULTADO="error"
  echo "ERROR: pg_dump falló." >&2
  rm -f "$ARCHIVO"
  echo "$(date '+%Y-%m-%d %H:%M')  $RESULTADO  -  $ARCHIVO" >> "$SCRIPT_DIR/registro.log"
  exit 1
fi

# Limpiar archivos de más de 30 días
find "$SALIDA" -name "*.dump" -mtime +30 -delete
echo "Archivos mayores a 30 días eliminados."

LOG="$SCRIPT_DIR/registro.log"
echo "$(date '+%Y-%m-%d %H:%M')  $RESULTADO  ${TAMANO:-?}  $ARCHIVO" >> "$LOG"
echo "Entrada registrada en $LOG."
