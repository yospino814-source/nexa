#!/usr/bin/env bash
# Verificación del microservicio de soporte: formato, lints y pruebas.
# No necesita base de datos ni Docker.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test "$@"
