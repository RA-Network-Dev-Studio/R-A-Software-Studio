#Requires -Version 7.2
[CmdletBinding()]
param(
    [switch]$Upload,
    [string]$GhPath = 'gh'
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'manifest-key.ps1')

if ($Upload) {
    $seed = Read-LocalManifestSigningSeed
    try {
        [Convert]::ToHexString($seed).ToLowerInvariant() |
            & $GhPath secret set RA_MANIFEST_SIGNING_KEY_HEX --repo RA-Network-Dev-Studio/R-A-Software-Studio
        if ($LASTEXITCODE) { throw 'GitHub rejected the signing secret.' }
    } finally {
        [Array]::Clear($seed, 0, $seed.Length)
    }
    return
}

$name = 'RA_MANIFEST_SIGNING_KEY_HEX'
if ([Environment]::GetEnvironmentVariable($name, 'User')) {
    throw 'A local signing key is already provisioned. Use an explicit rotation procedure to replace it.'
}
$pin = Join-Path (Split-Path -Parent $PSScriptRoot) 'src/integrity-public-key.hex'
if (Test-Path -LiteralPath $pin) { throw 'A public key is already pinned. Refusing implicit rotation.' }
$openssl = (Get-Command openssl.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (!$openssl) { $openssl = Join-Path $env:ProgramFiles 'Git/usr/bin/openssl.exe' }
if (!(Test-Path -LiteralPath $openssl)) { throw 'Install OpenSSL or Git for Windows.' }

function Invoke-Ed25519Der([string]$Arguments, [byte[]]$InputBytes) {
    $start = [Diagnostics.ProcessStartInfo]::new($openssl, $Arguments)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($start)
    $output = [IO.MemoryStream]::new()
    try {
        $discardedError = $process.StandardError.ReadToEndAsync()
        if ($InputBytes) { $process.StandardInput.BaseStream.Write($InputBytes, 0, $InputBytes.Length) }
        $process.StandardInput.Close()
        $process.StandardOutput.BaseStream.CopyTo($output)
        $process.WaitForExit()
        $null = $discardedError.GetAwaiter().GetResult()
        if ($process.ExitCode) { throw 'OpenSSL Ed25519 key generation failed.' }
        return ,$output.ToArray()
    } finally {
        $buffer = $output.GetBuffer()
        [Array]::Clear($buffer, 0, $buffer.Length)
        $output.Dispose()
        $process.Dispose()
    }
}

$privateDer = $null
$seed = $null
try {
    [byte[]]$privateDer = Invoke-Ed25519Der 'genpkey -algorithm Ed25519 -outform DER'
    if ($privateDer.Length -ne 48 -or
        [Convert]::ToHexString($privateDer, 0, 16) -ne '302E020100300506032B657004220420') {
        throw 'Unexpected Ed25519 private-key format.'
    }
    [byte[]]$publicDer = Invoke-Ed25519Der 'pkey -inform DER -pubout -outform DER' $privateDer
    if ($publicDer.Length -ne 44 -or
        [Convert]::ToHexString($publicDer, 0, 12) -ne '302A300506032B6570032100') {
        throw 'Unexpected Ed25519 public-key format.'
    }
    $publicHex = [Convert]::ToHexString($publicDer, 12, 32).ToLowerInvariant()
    $seed = [byte[]]::new(32)
    [Array]::Copy($privateDer, 16, $seed, 0, $seed.Length)
    $sealed = [Security.Cryptography.ProtectedData]::Protect(
        $seed, $null, [Security.Cryptography.DataProtectionScope]::CurrentUser
    )
    $stored = 'dpapi:' + [Convert]::ToBase64String($sealed)
    $pinStream = [IO.File]::Open($pin, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
    try {
        $bytes = [Text.Encoding]::ASCII.GetBytes($publicHex + [char]10)
        $pinStream.Write($bytes, 0, $bytes.Length)
        $pinStream.Flush($true)
        [Environment]::SetEnvironmentVariable($name, $stored, 'User')
    } catch {
        $pinStream.Dispose()
        [IO.File]::Delete($pin)
        throw
    } finally {
        $pinStream.Dispose()
    }
    Write-Host 'Provisioned the user-bound signing key and pinned its public verification key.'
} finally {
    if ($seed) { [Array]::Clear($seed, 0, $seed.Length) }
    if ($privateDer) { [Array]::Clear($privateDer, 0, $privateDer.Length) }
}
