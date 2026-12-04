<#
.SYNOPSIS
  Build and start hxgo, and make sure `tailscale serve` points the phone at it.

.EXAMPLE
  ./run.ps1              # build what changed, start the server
  ./run.ps1 -SkipBuild   # just start
  ./run.ps1 -Dev         # no Tailscale header check, on port 8788 (local browser at http://127.0.0.1:8788)

.NOTES
  Allowed hostnames: hxgo answers only to this PC's *.ts.net name, localhost and 127.0.0.1, so
  other web pages can't reach it through your browser. To also open it by Tailscale IP or another
  name, list them in HXGO_HOSTS before starting, e.g.
    $env:HXGO_HOSTS = '100.101.102.103,obsidian'; ./run.ps1
#>
param(
    [switch]$SkipBuild,
    [switch]$Dev,
    [switch]$Grammars,          # force a grammar rebuild
    [string]$Root = "$env:USERPROFILE\.devlogs",   # each sub-folder is a project
    [int]$Port = 0
)
$ErrorActionPreference = 'Stop'
# Dev mode skips the Tailscale header check, so it must never sit on the port tailscale serve proxies.
if (-not $Port) { $Port = if ($Dev) { 8788 } else { 8787 } }
if ($Dev -and $Port -eq 8787) { throw '-Dev must not use 8787: tailscale serve exposes that port to the tailnet.' }
Set-Location $PSScriptRoot

function Step($m) { Write-Host "==> $m" -ForegroundColor Magenta }

if (-not $SkipBuild) {
    Step 'web: npm build'
    Push-Location web
    if (-not (Test-Path node_modules)) { npm ci; if ($LASTEXITCODE) { throw 'npm ci failed' } }
    npm run build; if ($LASTEXITCODE) { throw 'web build failed' }
    Pop-Location

    if ($Grammars -or -not (Test-Path server/runtime/grammars) -or -not (Get-ChildItem server/runtime/grammars -Filter *.dll -ErrorAction SilentlyContinue)) {
        Step 'tree-sitter grammars'
        pwsh -NoProfile -File server/grammars.ps1; if ($LASTEXITCODE) { throw 'grammar build failed' }
    }

    Step 'server: cargo build --release'
    Push-Location server
    cargo build --release --bin hxgo; if ($LASTEXITCODE) { throw 'cargo build failed' }
    Pop-Location
}

if (-not $Dev) {
    $ts = Get-Command tailscale -ErrorAction SilentlyContinue
    if ($ts) {
        $status = (tailscale serve status 2>&1) -join "`n"
        if ($status -notmatch "proxy http://127.0.0.1:$Port") {
            Step "tailscale serve -> http://127.0.0.1:$Port"
            tailscale serve --bg --https=443 "http://127.0.0.1:$Port"
        }
        $dns = (tailscale status --json | ConvertFrom-Json).Self.DNSName.TrimEnd('.')
        Write-Host "Phone URL: https://$dns" -ForegroundColor Green
    } else {
        Write-Warning 'tailscale not found; the phone cannot reach hxgo.'
    }
}

$env:HXGO_ROOT = $Root
$env:HXGO_PORT = "$Port"
$env:HXGO_RUNTIME = (Resolve-Path server/runtime -ErrorAction SilentlyContinue)?.Path ?? "$PSScriptRoot\server\runtime"
$env:HXGO_WEB = "$PSScriptRoot\web\dist"
$env:HXGO_DEV = if ($Dev) { '1' } else { '0' }
New-Item -ItemType Directory -Force $Root | Out-Null

# Anything already on the port (an older hxgo build, the phase-1 spike) would keep answering the phone
# with stale code while the new exe fails to bind. Stop it if it's ours, otherwise say who has it.
foreach ($c in @(Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue)) {
    $p = Get-Process -Id $c.OwningProcess -ErrorAction SilentlyContinue
    if ($p -and $p.Path -and $p.Path.StartsWith($PSScriptRoot, [StringComparison]::OrdinalIgnoreCase)) {
        Step "stopping old $($p.ProcessName) (pid $($p.Id)) that was holding port $Port"
        Stop-Process -Id $p.Id -Force
        Start-Sleep -Milliseconds 500
    } else {
        throw "Port $Port is already used by $($p.ProcessName) (pid $($c.OwningProcess), $($p.Path)). Stop it, or pass -Port."
    }
}

Step "hxgo on http://127.0.0.1:$Port  (projects: $Root)"
& "$PSScriptRoot\server\target\release\hxgo.exe"
exit $LASTEXITCODE   # non-zero lets the autostart task restart hxgo
