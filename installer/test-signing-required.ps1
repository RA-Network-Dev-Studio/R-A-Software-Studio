$ErrorActionPreference = 'Stop'
$package = Join-Path $PSScriptRoot 'package.ps1'
$originalRequirement = $env:RA_REQUIRE_MANIFEST_SIGNATURE
$originalKey = $env:RA_MANIFEST_SIGNING_KEY_HEX
function cargo { throw 'Packaging started Cargo before validating the signing key.' }

try {
    $env:RA_MANIFEST_SIGNING_KEY_HEX = $null
    foreach ($useSwitch in $false, $true) {
        $env:RA_REQUIRE_MANIFEST_SIGNATURE = if ($useSwitch) { $null } else { '1' }
        try {
            & $package -RequireManifestSignature:$useSwitch
            throw 'Packaging accepted a missing signing key.'
        } catch {
            if ($_.Exception.Message -ne 'Signed packaging requires RA_MANIFEST_SIGNING_KEY_HEX or -UseLocalManifestKey.') {
                throw
            }
        }
    }
    Write-Host 'Signed packaging rejects a missing key before invoking Cargo.'
} finally {
    $env:RA_REQUIRE_MANIFEST_SIGNATURE = $originalRequirement
    $env:RA_MANIFEST_SIGNING_KEY_HEX = $originalKey
}
