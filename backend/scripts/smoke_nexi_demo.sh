#!/usr/bin/env bash
set -u

# Uso: NEXA_API_URL=https://... DEMO_EMAIL=... DEMO_PASSWORD=... ./scripts/smoke_nexi_demo.sh
for name in NEXA_API_URL DEMO_EMAIL DEMO_PASSWORD; do
  if [[ -z "${!name:-}" ]]; then
    printf 'ERROR: falta %s\n' "$name" >&2
    exit 2
  fi
done
for command in curl jq; do
  if ! command -v "$command" >/dev/null 2>&1; then
    printf 'ERROR: se requiere %s\n' "$command" >&2
    exit 2
  fi
done

response_file=$(mktemp)
trap 'rm -f "$response_file"' EXIT
base=${NEXA_API_URL%/}
failures=0
token=''

check() {
  local label=$1 method=$2 path=$3 payload=${4:-} status
  local args=(-sS -o "$response_file" -w '%{http_code}' -X "$method" -H 'Content-Type: application/json')
  if [[ -n "$token" ]]; then args+=(-H "Authorization: Bearer $token"); fi
  if [[ -n "$payload" ]]; then args+=(-d "$payload"); fi
  status=$(curl "${args[@]}" "$base$path") || status=000
  if [[ "$status" =~ ^2[0-9][0-9]$ ]] && jq -e . "$response_file" >/dev/null 2>&1; then
    printf 'OK    %-24s HTTP %s\n' "$label" "$status"
    return 0
  fi
  printf 'ERROR %-24s HTTP %s\n' "$label" "$status"
  failures=$((failures + 1))
  return 1
}

login_body=$(jq -nc --arg email "$DEMO_EMAIL" --arg password "$DEMO_PASSWORD" \
  '{email:$email,password:$password,remember:false}')
if ! check 'Login' POST /v1/auth/login "$login_body"; then exit 1; fi
token=$(jq -r '.access_token // empty' "$response_file")
if [[ -z "$token" ]]; then printf 'ERROR: login sin access_token\n'; exit 1; fi

check 'Resumen diario' GET /v1/assistant/digest || true
check 'Uso de NEXI' GET /v1/assistant/usage || true
check 'Grafo GET' GET /v1/assistant/graph || true
check 'Grafo refresh' POST /v1/assistant/graph/refresh '{"branch_id":null}' || true
if check 'Crear conversación' POST /v1/assistant/conversations \
  '{"channel":"WEB","title":"Prueba rápida NEXI"}'; then
  conversation_id=$(jq -r '.id // empty' "$response_file")
  if [[ -n "$conversation_id" ]]; then
    message_body='{"content":"Resuma las ventas de hoy en COP."}'
    check 'Respuesta NEXI' POST "/v1/assistant/conversations/$conversation_id/messages" "$message_body" || true
  else
    printf 'ERROR conversación sin id\n'
    failures=$((failures + 1))
  fi
fi
printf '\nResultado: %s error(es).\n' "$failures"
[[ "$failures" -eq 0 ]]
