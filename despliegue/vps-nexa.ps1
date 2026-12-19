<#
.SYNOPSIS
Ruta de entrada unificada para conectar al VPS de NEXA (compatible con Antigravity, Codex y uso manual).

.DESCRIPTION
Usa el alias SSH local `vps-nexa` definido en `~/.ssh/config-nexa` (sin guardar IPs, usuarios ni llaves en el repositorio).
Envia scripts en Base64 con verificacion SHA-256 para evitar problemas de comillas en Windows PowerShell 5.1.

.EXAMPLE
.\despliegue\vps-nexa.ps1 status
.\despliegue\vps-nexa.ps1 diff
.\despliegue\vps-nexa.ps1 logs api -Lines 100
.\despliegue\vps-nexa.ps1 exec "git log -5 --oneline"
.\despliegue\vps-nexa.ps1 deploy
.\despliegue\vps-nexa.ps1 fix-502
#>
param(
    [Parameter(Position = 0)]
    [ValidateSet('status', 'logs', 'diff', 'exec', 'deploy', 'fix-502', 'help')]
    [string]$Action = 'status',

    [Parameter(Position = 1)]
    [string]$Target = '',

    [int]$Lines = 80,

    [switch]$SkipBackup,

    [switch]$SkipMigrate,

    [string]$SshConfig = (Join-Path $env:USERPROFILE '.ssh\config-nexa'),

    [string]$HostAlias = 'vps-nexa'
)

$ErrorActionPreference = 'Stop'

function Show-Usage {
    Write-Host @"
Uso: .\despliegue\vps-nexa.ps1 <accion> [objetivo] [opciones]

Acciones de lectura:
  status                    Estado del servidor, rama git en ~/nexa y contenedores/redes Docker
  diff                      Cambios locales pendientes en ~/nexa del VPS (git status + diff --stat)
  logs [servicio] [-Lines]  Ultimos logs de api (default), web, soporte, db o caddy

Acciones operativas (solo bajo autorizacion explicita del usuario):
  exec "<comando>"          Ejecuta un comando bash dentro de ~/nexa en el VPS
  deploy                    Respaldo BD -> git pull --ff-only -> bash ./migrar.sh -> up -d --build (sin caddy)
                            Flags opcionales: -SkipBackup, -SkipMigrate
  fix-502                   Reconecta web, api y soporte a la red n8n_evoapi con sus alias

Configuracion SSH usada por defecto: $SshConfig (alias: $HostAlias)
"@
}

function Invoke-VpsScript {
    param([Parameter(Mandatory = $true)][string]$BashScript)

    if (-not (Test-Path -LiteralPath $SshConfig)) {
        throw "No se encontro la configuracion SSH en '$SshConfig'. Verifica ~/.ssh/config-nexa."
    }

    $normalized = $BashScript.Replace("`r`n", "`n").Replace("`r", "`n")
    $bytes = [Text.Encoding]::UTF8.GetBytes($normalized)
    $sha = [Security.Cryptography.SHA256]::Create()
    try {
        $digest = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '').ToLowerInvariant()
    }
    finally {
        $sha.Dispose()
    }

    # Sin comillas dobles internas para compatibilidad con Windows PowerShell 5.1 -> ssh.exe
    $remoteRunner = 'set -eu; f=$(mktemp); trap ''rm -f $f'' EXIT; tr -d ''[:space:]'' | base64 -d > $f; echo HASH $f | sha256sum -c - >/dev/null; bash $f'
    $remoteRunner = $remoteRunner.Replace('HASH', $digest)

    $prevEncoding = $OutputEncoding
    $OutputEncoding = [Text.Encoding]::ASCII
    try {
        [Convert]::ToBase64String($bytes) | ssh -F $SshConfig -o BatchMode=yes -o ConnectTimeout=10 $HostAlias $remoteRunner
        if ($LASTEXITCODE -ne 0) {
            exit $LASTEXITCODE
        }
    }
    finally {
        $OutputEncoding = $prevEncoding
    }
}

switch ($Action) {
    'help' {
        Show-Usage
        exit 0
    }

    'status' {
        $script = @'
set -euo pipefail
echo "=== SERVIDOR ==="
echo "Host: $(hostname) | Usuario: $(whoami) | Fecha: $(date -u '+%Y-%m-%d %H:%M:%S UTC')"
df -h / | awk 'NR==2 {print "Disco (/): usado " $3 " / " $2 " (" $5 ")"}'
free -h | awk 'NR==2 {print "Memoria: usada " $3 " / " $2}'

echo ""
echo "=== REPOSITORIO ~/nexa ==="
cd ~/nexa
echo "Rama: $(git branch --show-current)"
echo "Commit: $(git log -1 --oneline)"
git status -sb

echo ""
echo "=== CONTENEDORES Y REDES ==="
docker ps --format "table {{.Names}}\t{{.Status}}\t{{.Networks}}" | grep -E 'NAMES|despliegue|caddy' || true
'@
        Invoke-VpsScript -BashScript $script
    }

    'diff' {
        $script = @'
set -euo pipefail
cd ~/nexa
echo "=== GIT STATUS ==="
git status -sb
echo ""
echo "=== GIT DIFF --STAT ==="
git diff --stat
'@
        Invoke-VpsScript -BashScript $script
    }

    'logs' {
        $service = if ([string]::IsNullOrWhiteSpace($Target)) { 'api' } else { $Target.ToLowerInvariant() }
        $containerMap = @{
            'api'     = 'despliegue-api-1'
            'web'     = 'despliegue-web-1'
            'soporte' = 'despliegue-soporte-1'
            'db'      = 'despliegue-db-1'
            'caddy'   = 'n8n-instalacion-caddy-1'
        }
        if (-not $containerMap.ContainsKey($service)) {
            throw "Servicio invalido '$service'. Usa: api, web, soporte, db o caddy."
        }
        if ($Lines -lt 1 -or $Lines -gt 5000) {
            throw "Lines debe estar entre 1 y 5000."
        }
        $container = $containerMap[$service]
        $script = @"
set -euo pipefail
docker logs --tail $Lines $container
"@
        Invoke-VpsScript -BashScript $script
    }

    'exec' {
        if ([string]::IsNullOrWhiteSpace($Target)) {
            throw 'Debes indicar el comando a ejecutar. Ejemplo: .\despliegue\vps-nexa.ps1 exec "git status -sb"'
        }
        $script = @"
set -euo pipefail
cd ~/nexa
$Target
"@
        Invoke-VpsScript -BashScript $script
    }

    'deploy' {
        $backupBlock = if ($SkipBackup) {
            'echo "[1/5] Respaldo omitido por -SkipBackup"'
        } else {
            @'
echo "[1/5] Respaldando base de datos..."
cd ~/nexa/despliegue
backup_file="/tmp/backup-nexa-$(date +%F-%H%M).sql"
docker compose exec -T db pg_dump -U "${POSTGRES_USER:-nexa}" "${POSTGRES_DB:-nexa}" > "$backup_file"
echo "Respaldo creado: $backup_file"
'@
        }

        $migrateBlock = if ($SkipMigrate) {
            'echo "[3/5] Migraciones omitidas por -SkipMigrate"'
        } else {
            @'
echo "[3/5] Aplicando migraciones SQL..."
cd ~/nexa/despliegue
bash ./migrar.sh
'@
        }

        $script = @"
set -euo pipefail
$backupBlock

echo "[2/5] Actualizando repositorio ~/nexa..."
cd ~/nexa
git pull --ff-only

$migrateBlock

echo "[4/5] Reconstruyendo y levantando db, api, web y soporte (sin caddy)..."
cd ~/nexa/despliegue
docker compose -f docker-compose.yml -f docker-compose.nexi.yml up -d --build db api web soporte

echo "[5/5] Verificando contenedores y redes..."
docker ps --format "table {{.Names}}\t{{.Status}}\t{{.Networks}}" | grep -E 'NAMES|despliegue|caddy' || true
"@
        Invoke-VpsScript -BashScript $script
    }

    'fix-502' {
        $script = @'
set -euo pipefail
connect_if_needed() {
  local alias_name="$1"
  local container="$2"
  if docker inspect -f '{{json .NetworkSettings.Networks}}' "$container" | grep -q '"n8n_evoapi"'; then
    echo "$container ya esta en n8n_evoapi"
  else
    docker network connect --alias "$alias_name" n8n_evoapi "$container"
    echo "Conectado $container a n8n_evoapi (alias: $alias_name)"
  fi
}

connect_if_needed nexa-web despliegue-web-1
connect_if_needed nexa-api despliegue-api-1
connect_if_needed nexa-soporte despliegue-soporte-1

docker ps --format "table {{.Names}}\t{{.Status}}\t{{.Networks}}" | grep -E 'NAMES|despliegue|caddy' || true
'@
        Invoke-VpsScript -BashScript $script
    }
}
