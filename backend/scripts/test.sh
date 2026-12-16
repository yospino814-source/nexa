#!/bin/sh
# Corre los tests del backend con Docker: Postgres 17 + bootstrap propio
# + todas las migraciones. No necesita Rust ni Build Tools instalados.
#
#   ./scripts/test.sh            # cargo test
#   ./scripts/test.sh clippy     # cualquier subcomando de cargo
set -eu
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
INIT="$(mktemp -d)"
NETWORK=""
PG=""
cleanup() {
  status=$?
  trap - EXIT INT TERM HUP
  if [ -n "$PG" ]; then docker rm -fv "$PG" >/dev/null || status=1; fi
  if [ -n "$NETWORK" ]; then docker network rm "$NETWORK" >/dev/null || status=1; fi
  rm -rf -- "$INIT" || status=1
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP
# PostgreSQL corre como otro usuario dentro del contenedor y debe leer los SQL.
chmod 755 "$INIT"
cp scripts/db/00_bootstrap_postgres.sql "$INIT/"
for f in supabase/migrations/*.sql; do cp "$f" "$INIT/10_$(basename "$f")"; done

# En Git Bash (Windows) la ruta de mktemp (/tmp/...) no existe para Docker:
# se pasa la ruta de Windows; si no, la base arranca vacia sin migraciones.
INIT_MOUNT="$(cygpath -w "$INIT" 2>/dev/null || echo "$INIT")"

NETWORK=$(docker network create "nexa-test-${INIT##*/}")
PG=$(MSYS_NO_PATHCONV=1 docker run -d --network "$NETWORK" --network-alias nexa-test-pg \
  -e POSTGRES_DB=nexa_test -e POSTGRES_PASSWORD=postgres \
  -v "$INIT_MOUNT:/docker-entrypoint-initdb.d:ro" postgres:17)

# Espera el fin de la inicializacion; si una migracion falla, el contenedor
# se detiene: se muestra el error y se aborta.
attempts=0
until docker logs "$PG" 2>&1 | grep -q "PostgreSQL init process complete"; do
  if [ "$(docker inspect -f '{{.State.Running}}' "$PG" 2>/dev/null)" != "true" ]; then
    echo "La base de prueba no arranco: una migracion fallo." >&2
    docker logs "$PG" >&2 2>&1
    exit 1
  fi
  attempts=$((attempts+1))
  [ "$attempts" -lt 180 ] || exit 1
  sleep 1
done
until docker exec "$PG" pg_isready -U postgres -d nexa_test >/dev/null 2>&1; do
  attempts=$((attempts+1))
  [ "$attempts" -lt 210 ] || exit 1
  sleep 1
done
# Comprobacion: las migraciones se aplicaron (si no, los tests de BD no prueban nada).
docker exec "$PG" psql -U postgres -d nexa_test -tAc "select count(*) from public.tenants" >/dev/null || {
  echo "La base de prueba no tiene las migraciones." >&2
  exit 1
}

MSYS_NO_PATHCONV=1 docker run --rm --network "$NETWORK" \
  -v "$ROOT:/src" -v nexa-cargo-reg:/usr/local/cargo/registry -v nexa-target:/target \
  -e CARGO_TARGET_DIR=/target \
  -e NEXA_TEST_DATABASE_URL=postgres://postgres:postgres@nexa-test-pg:5432/nexa_test \
  -w /src rust:1 sh -c "rustup component add clippy rustfmt >/dev/null 2>&1; cargo ${*:-test}"
