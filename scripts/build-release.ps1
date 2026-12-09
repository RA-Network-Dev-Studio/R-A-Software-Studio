$ErrorActionPreference = "Stop"
Write-Host "Starting Tailscale Studio Alpha 1.0.0 Dual Windows Build..." -ForegroundColor Cyan

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Test-Path "$root\node_modules")) {
    npm install
}
if (-not (Test-Path "$root\engine\node_modules")) {
    npm --prefix engine install
}
if (-not (Test-Path "$root\studio-ui\node_modules")) {
    npm --prefix studio-ui install
}
if (-not (Test-Path "$root\installer\node_modules")) {
    npm --prefix installer install
}

node "$root\scripts\build-release.mjs"
Write-Host "Done! Artifacts ready in release\Alpha-1.0.0\" -ForegroundColor Green
