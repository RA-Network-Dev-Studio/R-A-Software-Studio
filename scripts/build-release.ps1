[CmdletBinding()]
param([switch]$AllowUnconfigured)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $env:RA_FEEDBACK_WEBHOOK_URL = [Environment]::GetEnvironmentVariable('RA_FEEDBACK_WEBHOOK_URL','User')
    if (!$env:RA_FEEDBACK_WEBHOOK_URL -and !$AllowUnconfigured) { throw 'Run .\scripts\set-webhook.ps1 first or use -AllowUnconfigured for offline builds.' }
    if ($env:RA_FEEDBACK_WEBHOOK_URL -and !$env:RA_FEEDBACK_WEBHOOK_URL.StartsWith('dpapi:')) { throw 'Reconfigure using .\scripts\set-webhook.ps1' }
    & ./installer/package.ps1
    if (!$?) { throw 'Packaging failed' }
} finally {
    Pop-Location
}
