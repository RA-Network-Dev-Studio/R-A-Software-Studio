param(
    [string]$Compiler,
    [switch]$VerifyOnly,
    [switch]$UseLocalManifestKey,
    [switch]$RequireManifestSignature
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$originalRequirement = $env:RA_REQUIRE_MANIFEST_SIGNATURE
$originalSigningKey = $env:RA_MANIFEST_SIGNING_KEY_HEX
$signingKey = $originalSigningKey
$env:RA_MANIFEST_SIGNING_KEY_HEX = $null
Push-Location -LiteralPath $root
try {
    if ($RequireManifestSignature -or $UseLocalManifestKey -or $signingKey) {
        $env:RA_REQUIRE_MANIFEST_SIGNATURE = '1'
    }
    if ($env:RA_REQUIRE_MANIFEST_SIGNATURE -eq '1' -and
        !$UseLocalManifestKey -and [string]::IsNullOrWhiteSpace($signingKey)) {
        throw 'Signed packaging requires RA_MANIFEST_SIGNING_KEY_HEX or -UseLocalManifestKey.'
    }
    $version = (cargo metadata --locked --format-version 1 --no-deps | ConvertFrom-Json).packages[0].version
    if ($LASTEXITCODE -or $version -notmatch '^\d+\.\d+\.\d+(-[a-zA-Z0-9.-]+)?$') { throw 'Invalid Cargo version' }
    if (!$Compiler) {
        $Compiler = (Get-Command makensis.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
    }
    if (!$Compiler) {
        $Compiler = @("$env:LOCALAPPDATA\electron-builder\Cache\nsis\nsis-3.0.4.1\makensis.exe", "${env:ProgramFiles(x86)}\NSIS\makensis.exe") |
            Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
    if (!$Compiler) { throw "NSIS compiler is required." }
    if (!(Get-Command cmake -ErrorAction SilentlyContinue)) {
        $cmake = Get-ChildItem 'C:/Program Files*/Microsoft Visual Studio/*/*/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe' | Select-Object -First 1
        if (!$cmake) { throw 'Install CMake from Visual Studio Build Tools.' }
        $env:CMAKE = $cmake.FullName
    }
    function Set-StudioSignature([string]$Path) {
        if (!$env:RA_SIGN_CERT_SHA1) { return }
        if ($env:RA_SIGN_CERT_SHA1 -notmatch '^[a-fA-F0-9]{40}$') { throw 'Invalid signing certificate thumbprint' }
        & signtool.exe sign /sha1 $env:RA_SIGN_CERT_SHA1 /fd SHA256 /tr https://timestamp.digicert.com /td SHA256 $Path
        if ($LASTEXITCODE) { throw "Authenticode signing failed" }
        & signtool.exe verify /pa $Path
        if ($LASTEXITCODE) { throw "Authenticode verification failed" }
    }
    if ($env:CI -or $env:RA_AUDIT_DEPENDENCIES -eq '1') {
        cargo audit
        if ($LASTEXITCODE) { throw 'Dependency security review required' }
    }
    cargo fmt --check
    if ($LASTEXITCODE) { throw "format" }
    cargo check --locked --all-targets
    if ($LASTEXITCODE) { throw "check" }
    cargo clippy --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw "clippy" }
    cargo test --locked
    if ($LASTEXITCODE) { throw "tests" }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "release" }
    if ($env:RA_FEEDBACK_PROXY_URL) {
        $binary = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes((Resolve-Path 'target/release/ra-studio.exe')))
        $relay = [uri]$env:RA_FEEDBACK_PROXY_URL
        if (!$binary.Contains($relay.AbsoluteUri)) { throw 'Release binary is missing the configured feedback relay.' }
    }
    Set-StudioSignature 'target/release/ra-studio.exe'
    $digest=(Get-FileHash -LiteralPath target/release/ra-studio.exe -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -LiteralPath target/release/ra-studio.exe.sha256 -Value $digest -Encoding Ascii
    if ($UseLocalManifestKey -and !$signingKey) {
        . (Join-Path $root 'scripts/manifest-key.ps1')
        $seed = Read-LocalManifestSigningSeed
        try {
            $signingKey = [Convert]::ToHexString($seed).ToLowerInvariant()
        } finally {
            [Array]::Clear($seed, 0, $seed.Length)
        }
    }
    if ($signingKey) {
        try {
            $env:RA_MANIFEST_SIGNING_KEY_HEX = $signingKey
            $signer = Start-Process -WindowStyle Hidden -FilePath 'target/release/ra-studio.exe' `
                -WorkingDirectory $root -ArgumentList '--sign-manifest', 'target/release/ra-studio.exe' -Wait -PassThru
            if ($signer.ExitCode -ne 0) { throw 'Ed25519 integrity manifest signing or verification failed' }
        } finally {
            $env:RA_MANIFEST_SIGNING_KEY_HEX = $null
        }
    } elseif ($env:RA_REQUIRE_MANIFEST_SIGNATURE -eq '1') {
        throw 'A release requires RA_MANIFEST_SIGNING_KEY_HEX'
    } else {
        foreach ($path in 'target/release/manifest.json', 'target/release/manifest.sig') {
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
        }
    }
    $hasManifest = Test-Path -LiteralPath 'target/release/manifest.json'
    $hasSignature = Test-Path -LiteralPath 'target/release/manifest.sig'
    if ($hasManifest -ne $hasSignature) { throw 'Integrity manifest files are incomplete' }
    if ($env:RA_REQUIRE_MANIFEST_SIGNATURE -eq '1' -and !$hasManifest) { throw 'Signed integrity manifest is missing' }
    $crt = Get-ChildItem -Path 'C:\Program Files (x86)\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT','C:\Program Files\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT' -Directory -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
    if (!$crt) { throw 'Install the x64 VC143 redistributable files from Visual Studio.' }
    New-Item -ItemType Directory -Path target/runtime -Force | Out-Null
    foreach ($dll in 'vcruntime140.dll','vcruntime140_1.dll') {
        Copy-Item -LiteralPath (Join-Path $crt.FullName $dll) -Destination target/runtime -Force
    }
    $options = @('/INPUTCHARSET','UTF8','/V2',"/DPACKAGE_VERSION=$version")
    if ($hasManifest) { $options += '/DHAS_MANIFEST' }
    if ($VerifyOnly) { $options += '/DVERIFY' }
    & $Compiler @options 'installer/studio.nsi'
    if ($LASTEXITCODE) { throw "NSIS" }
    if (!$VerifyOnly) {
        Set-StudioSignature "target/RA-Studio-Velocity-$version-Setup.exe"
        $staging = Join-Path 'target' ('portable-' + [guid]::NewGuid().ToString('N'))
        $folder = Join-Path $staging "RA-Studio-Velocity-$version-Portable"
        New-Item -ItemType Directory -Path $folder -Force | Out-Null
        Copy-Item -LiteralPath 'target/release/ra-studio.exe' -Destination (Join-Path $folder 'RA-Studio.exe')
        Copy-Item -LiteralPath 'target/release/ra-studio.exe.sha256' -Destination (Join-Path $folder 'RA-Studio.exe.sha256')
        if ($hasManifest) {
            Copy-Item -LiteralPath 'target/release/manifest.json','target/release/manifest.sig' -Destination $folder
        }
        Copy-Item -LiteralPath 'target/runtime/vcruntime140.dll','target/runtime/vcruntime140_1.dll','assets/Heebo-LICENSE.txt','assets/Media-LICENSE.txt','assets/Lucide-LICENSE.txt','assets/LICENSE.txt' -Destination $folder
        Compress-Archive -LiteralPath $folder -DestinationPath "target/RA-Studio-Velocity-$version-Portable.zip" -Force
        $installer = "target/RA-Studio-Velocity-$version-Installer.exe"
        $payloadDir = Join-Path $staging 'native'
        New-Item -ItemType Directory $payloadDir | Out-Null
        foreach ($f in Get-ChildItem -LiteralPath $folder -File) {
            Copy-Item -LiteralPath $f.FullName -Destination $payloadDir
        }
        $payload = Join-Path $staging 'payload.zip'
        $packer = Start-Process -WindowStyle Hidden -FilePath 'target/release/ra-studio.exe' -ArgumentList ('--pack-installer "'+(Join-Path $root $payloadDir)+'" "'+(Join-Path $root $payload)+'"') -Wait -PassThru
        if ($packer.ExitCode) { throw 'Native installer compression failed' }
        $oldFlags = $env:RUSTFLAGS
        try {
            $env:RUSTFLAGS = "$oldFlags -C target-feature=+crt-static"
            cargo build --release --locked --manifest-path installer/bootstrap/Cargo.toml --target-dir target/installer-bootstrap
            if ($LASTEXITCODE) { throw 'Native bootstrap build failed' }
        } finally { $env:RUSTFLAGS = $oldFlags }
        $piece = [IO.File]::OpenRead((Resolve-Path $payload))
        $file = [IO.File]::Create((Join-Path $root $installer))
        try {
            $stub = [IO.File]::OpenRead((Resolve-Path target/installer-bootstrap/release/velocity-bootstrap.exe))
            try { $stub.CopyTo($file) } finally { $stub.Dispose() }
            $piece.CopyTo($file)
            $len = [BitConverter]::GetBytes([long]$piece.Length)
            $file.Write($len, 0, $len.Length)
            $magic = [Text.Encoding]::ASCII.GetBytes('RAVZIP1!')
            $file.Write($magic, 0, $magic.Length)
        } finally { $file.Dispose(); $piece.Dispose() }
        Set-StudioSignature $installer
        $probe = Start-Process -WindowStyle Hidden -FilePath $installer -ArgumentList '--verify-payload' -Wait -PassThru
        if ($probe.ExitCode) { throw 'Native installer failed extraction verification' }
        $files = "RA-Studio-Velocity-$version-Setup.exe","RA-Studio-Velocity-$version-Installer.exe","RA-Studio-Velocity-$version-Portable.zip"
        $manifest = foreach ($file in $files) {
            $hash = Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path target $file)
            "$($hash.Hash.ToLowerInvariant())  $file"
        }
        Set-Content -Encoding Ascii -LiteralPath 'target/SHA256SUMS.txt' -Value $manifest
        if ($signingKey) {
            try {
                $env:RA_MANIFEST_SIGNING_KEY_HEX = $signingKey
                $signer = Start-Process -WindowStyle Hidden -FilePath 'target/release/ra-studio.exe' `
                    -WorkingDirectory $root -ArgumentList '--sign-release-checksums', 'target/SHA256SUMS.txt', 'target/manifest.sig' -Wait -PassThru
                if ($signer.ExitCode -ne 0) { throw 'Release checksum signature failed.' }
            } finally {
                $env:RA_MANIFEST_SIGNING_KEY_HEX = $null
            }
        } elseif (Test-Path -LiteralPath 'target/manifest.sig') {
            Remove-Item -LiteralPath 'target/manifest.sig'
        }
        $manifest
    }
} finally {
    $env:RA_REQUIRE_MANIFEST_SIGNATURE = $originalRequirement
    $env:RA_MANIFEST_SIGNING_KEY_HEX = $originalSigningKey
    Pop-Location
}
