param([string]$Binary = 'target/release/ra-studio.exe', [string]$Gitleaks)
$ErrorActionPreference = 'Stop'
$dir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString('N')))
try {
    if (!$Gitleaks) {
        $zip = Join-Path $dir 'gitleaks.zip'
        Invoke-WebRequest 'https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_windows_x64.zip' -OutFile $zip
        if ((Get-FileHash $zip).Hash -ne 'd29144deff3a68aa93ced33dddf84b7fdc26070add4aa0f4513094c8332afc4e') { throw 'Gitleaks checksum mismatch' }
        Expand-Archive $zip $dir
        $Gitleaks = Join-Path $dir 'gitleaks.exe'
    }
    $tree = (Join-Path $dir 'tree').Replace('\','/') + '/'
    git checkout-index --all "--prefix=$tree"
    if ($LASTEXITCODE) { throw 'Could not materialize the Git index' }
    $report = Join-Path $dir 'findings.json'
    & $Gitleaks dir --no-banner --redact --log-level error --exit-code 42 --report-path $report $tree
    if ($LASTEXITCODE -notin 0,42) { throw 'Gitleaks failed' }
    # The encrypted V2 demo vector and upstream DTLS test key. Never exempt an entire file.
    $fixtures = @{
        'generic-api-key:src/tests.rs' = '9D5113D4E566A96016E6C016B4A67468EE29240309818D9F0B1E4418B90895D8'
        'private-key:vendor/dtls/src/crypto/crypto_test.rs' = '103716C0C924CA2DF21D5C1B8817D7A510AE6D9B0686256BB241C26C688C9316'
    }
    foreach($item in (Get-Content $report -Raw | ConvertFrom-Json)) {
        $path = [IO.Path]::GetRelativePath($tree,$item.File).Replace('\','/')
        $lines = [IO.File]::ReadAllLines($item.File)
        $sample = $lines[($item.StartLine-1)..($item.EndLine-1)] -join [char]10
        $hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($sample)))
        if ($fixtures["$($item.RuleID):$path"] -ne $hash) { throw "Potential secret ($($item.RuleID)) in $path line $($item.StartLine)" }
    }
    $pattern = 'discord(?:app)?\.com/api/(?:v\d+/)?webhooks/\d{15,20}/[A-Za-z0-9_-]{32,}|github_pat_[a-zA-Z0-9_]{60,}|gh[pousr]_[a-zA-Z0-9]{36,}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|hooks\.slack\.com/services/[A-Za-z0-9/]{30,}'
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Binary))
    if (!$bytes.Length) { throw 'Empty binary' }
    foreach($offset in -1,0,1) {
        $value = if($offset -lt 0){[Text.Encoding]::Latin1.GetString($bytes)}else{[Text.Encoding]::Unicode.GetString($bytes,$offset,$bytes.Length-$offset)}
        if ($value -match $pattern) { throw 'Potential plaintext credential in binary' }
    }
    $hits = git grep --cached -IlE 'discord(app)?\.com/api/(v[0-9]+/)?webhooks/[0-9]{15,20}/[A-Za-z0-9_-]{32,}'
    if($LASTEXITCODE -ne 1 -or $hits){ throw 'Webhook detected or Git scan failed' }
    Write-Host 'Index and binary credential checks passed'
    $global:LASTEXITCODE = 0
} finally {
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
}
