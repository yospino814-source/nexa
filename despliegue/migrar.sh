#!/usr/bin/env bash
# migrar.sh — Aplica el bootstrap y las migraciones SQL pendientes en el Postgres del VPS.
# Es idempotente: registra cada archivo aplicado en private.schema_migrations.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BOOTSTRAP="$ROOT/backend/scripts/db/00_bootstrap_postgres.sql"
MIGRATIONS_DIR="$ROOT/backend/supabase/migrations"

if [[ -f "$SCRIPT_DIR/.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source "$SCRIPT_DIR/.env"
  set +a
fi

PG_USER="${POSTGRES_USER:-nexa}"
PG_DB="${POSTGRES_DB:-nexa}"

psql_exec() {
  docker compose -f "$SCRIPT_DIR/docker-compose.yml" exec -T db \
    psql -v ON_ERROR_STOP=1 -U "$PG_USER" -d "$PG_DB" "$@"
}

echo "Aplicando bootstrap base..."
psql_exec < "$BOOTSTRAP"

psql_exec <<'SQL'
create schema if not exists private;
create table if not exists private.schema_migrations (
  filename text primary key,
  applied_at timestamptz not null default now()
);
SQL

for file in "$MIGRATIONS_DIR"/*.sql; do
  name="$(basename "$file")"
  applied="$(psql_exec -tAc "select 1 from private.schema_migrations where filename = '$name'")"
  if [[ "$applied" == "1" ]]; then
    continue
  fi
  echo "Aplicando migración: $name"
  psql_exec < "$file"
  psql_exec -c "insert into private.schema_migrations (filename) values ('$name');"
done

echo "Migraciones al día."
