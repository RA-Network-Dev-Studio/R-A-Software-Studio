$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$releaseVersion = (Get-Content -LiteralPath "$root/package.json" -Raw | ConvertFrom-Json).version
Write-Host "Starting R&A Studio v$releaseVersion Windows build..." -ForegroundColor Cyan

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
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Done! Artifacts ready in release/v$releaseVersion/" -ForegroundColor Green
