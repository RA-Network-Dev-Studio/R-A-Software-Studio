param(
    [string]$Compiler,
    [switch]$VerifyOnly
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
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
    cargo check --locked
    if ($LASTEXITCODE) { throw "check" }
    cargo clippy --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw "clippy" }
    cargo test --locked
    if ($LASTEXITCODE) { throw "tests" }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "release" }
    Set-StudioSignature 'target/release/ra-studio.exe'
    $digest=(Get-FileHash -LiteralPath target/release/ra-studio.exe -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -LiteralPath target/release/ra-studio.exe.sha256 -Value $digest -Encoding Ascii
    $crt = Get-ChildItem -Path 'C:\Program Files (x86)\Microsoft Visual Studio\2022\*\VC\Redist\MSVC\*\x64\Microsoft.VC143.CRT','C:\Program Files\Microsoft Visual Studio\2022\*\VC\Redist\MSVC\*\x64\Microsoft.VC143.CRT' -Directory -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
    if (!$crt) { throw 'Install the x64 VC143 redistributable files from Visual Studio.' }
    New-Item -ItemType Directory -Path target/runtime -Force | Out-Null
    foreach ($dll in 'vcruntime140.dll','vcruntime140_1.dll') {
        Copy-Item -LiteralPath (Join-Path $crt.FullName $dll) -Destination target/runtime -Force
    }
    $options = @('/INPUTCHARSET','UTF8','/V2')
    if ($VerifyOnly) { $options += '/DVERIFY' }
    & $Compiler @options 'installer/studio.nsi'
    if ($LASTEXITCODE) { throw "NSIS" }
    if (!$VerifyOnly) {
        Set-StudioSignature 'target/RA-Studio-Velocity-1.0.0-beta-Setup.exe'
        & $Compiler @options '/DANIMATED' 'installer/studio.nsi'
        if ($LASTEXITCODE) { throw "Animated installer" }
        Set-StudioSignature 'target/RA-Studio-Velocity-1.0.0-beta-Installer.exe'
        $staging = Join-Path 'target' ('portable-' + [guid]::NewGuid().ToString('N'))
        $folder = Join-Path $staging 'RA-Studio-Velocity-1.0.0-beta-Portable'
        New-Item -ItemType Directory -Path $folder -Force | Out-Null
        Copy-Item -LiteralPath 'target/release/ra-studio.exe' -Destination (Join-Path $folder 'RA-Studio.exe')
        Copy-Item -LiteralPath 'target/release/ra-studio.exe.sha256' -Destination (Join-Path $folder 'RA-Studio.exe.sha256')
        Copy-Item -LiteralPath 'target/runtime/vcruntime140.dll','target/runtime/vcruntime140_1.dll','assets/Heebo-LICENSE.txt','assets/Media-LICENSE.txt','assets/Lucide-LICENSE.txt','assets/LICENSE.txt' -Destination $folder
        Compress-Archive -LiteralPath $folder -DestinationPath 'target/RA-Studio-Velocity-1.0.0-beta-Portable.zip' -Force
        $files = 'RA-Studio-Velocity-1.0.0-beta-Setup.exe','RA-Studio-Velocity-1.0.0-beta-Installer.exe','RA-Studio-Velocity-1.0.0-beta-Portable.zip'
        $manifest = foreach ($file in $files) {
            $hash = Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path target $file)
            "$($hash.Hash.ToLowerInvariant())  $file"
        }
        Set-Content -Encoding Ascii -LiteralPath 'target/SHA256SUMS.txt' -Value $manifest
        $manifest
    }
} finally {
    Pop-Location
}
