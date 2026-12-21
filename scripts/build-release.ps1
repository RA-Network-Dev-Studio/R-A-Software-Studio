[CmdletBinding()]
param([switch]$AllowUnconfigured, [switch]$UseLocalManifestKey)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    if (!$env:RA_FEEDBACK_PROXY_URL -and !$AllowUnconfigured) { throw 'Set RA_FEEDBACK_PROXY_URL or use -AllowUnconfigured.' }
    if ($env:RA_FEEDBACK_WEBHOOK_URL) { throw 'Unset RA_FEEDBACK_WEBHOOK_URL before packaging a public release.' }
    & ./installer/package.ps1 -UseLocalManifestKey:$UseLocalManifestKey
    if (!$?) { throw 'Packaging failed' }
} finally {
    Pop-Location
}
