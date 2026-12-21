[CmdletBinding()]
param([switch]$AllowUnconfigured, [switch]$UseLocalManifestKey)
$ErrorActionPreference = 'Stop'
$originalRelay = $env:RA_FEEDBACK_PROXY_URL
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    if (!$env:RA_FEEDBACK_PROXY_URL -and !$env:CI) {
        $env:RA_FEEDBACK_PROXY_URL = [Environment]::GetEnvironmentVariable('RA_FEEDBACK_PROXY_URL','User')
    }
    if (!$env:RA_FEEDBACK_PROXY_URL -and !$AllowUnconfigured) { throw 'Set RA_FEEDBACK_PROXY_URL or use -AllowUnconfigured.' }
    if ($env:RA_FEEDBACK_WEBHOOK_URL) { throw 'Unset RA_FEEDBACK_WEBHOOK_URL before packaging a public release.' }
    & ./installer/package.ps1 -UseLocalManifestKey:$UseLocalManifestKey
    if (!$?) { throw 'Packaging failed' }
} finally {
    $env:RA_FEEDBACK_PROXY_URL = $originalRelay
    Pop-Location
}
