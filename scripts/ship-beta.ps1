#Requires -Version 5.1
[CmdletBinding()]
param([string]$GitHubCli = 'gh')
$ErrorActionPreference = 'Stop'

function Invoke-Step([string]$Command, [string[]]$Arguments) {
    & $Command @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Command failed with exit code $LASTEXITCODE." }
}

Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $branch = (Invoke-Step git @('branch', '--show-current')).Trim()
    if ($branch -notlike 'beta/*') { throw 'Run this script from the committed beta branch.' }
    if (Invoke-Step git @('status', '--porcelain')) { throw 'Commit changes before shipping.' }
    $head = (Invoke-Step git @('rev-parse', 'HEAD')).Trim()
    $metadata = Invoke-Step cargo @('metadata','--locked','--no-deps','--format-version','1') | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -CEQ 'ra-studio').version
    if ($version -cnotmatch '^\d+\.\d+\.\d+-beta(?:\.\d+)?$') { throw 'Expected a beta Cargo version.' }
    $tag = "v$version"
    $notes = "docs/PR_RELEASE_NOTES_$tag.md"
    Get-Item -LiteralPath $notes, "docs/GITHUB_RELEASE_NOTES_$tag.md" | Out-Null

    Invoke-Step cargo @('fmt','--check')
    Invoke-Step cargo @('check','--locked','--all-targets')
    Invoke-Step cargo @('clippy','--locked','--all-targets','--','-D','warnings')
    Invoke-Step cargo @('test','--locked')
    Push-Location studio-ui
    try {
        Invoke-Step npm @('ci')
        Invoke-Step npm @('run','build')
        Invoke-Step npm @('run','test:velocity')
    } finally { Pop-Location }
    Invoke-Step actionlint @()

    Invoke-Step git @('push','origin',"${head}:refs/heads/$branch")
    $prs = @(Invoke-Step $GitHubCli @('pr','list','--state','all','--head',$branch,'--base','main','--json','number,state,headRefOid,mergeCommit') |
        ConvertFrom-Json | ForEach-Object { $_ })
    $pr = $prs | Where-Object { $_.state -eq 'OPEN' -or ($_.state -eq 'MERGED' -and $_.headRefOid -ceq $head) } |
        Select-Object -First 1
    if (!$pr) {
        Invoke-Step $GitHubCli @('pr','create','--base','main','--head',$branch,'--title',"R&A Studio Velocity $tag",'--body-file',$notes)
        $pr = Invoke-Step $GitHubCli @('pr','view',$branch,'--json','number,state,headRefOid,mergeCommit') | ConvertFrom-Json
    }
    $deadline = [DateTime]::UtcNow.AddMinutes(2)
    while ($pr.headRefOid -cne $head -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Seconds 5
        $pr = Invoke-Step $GitHubCli @('pr','view',[string]$pr.number,'--json','number,state,headRefOid,mergeCommit') | ConvertFrom-Json
    }
    if ($pr.headRefOid -cne $head) { throw 'Pull request head does not match the verified build.' }
    if ($pr.state -ne 'MERGED') {
        $deadline = [DateTime]::UtcNow.AddMinutes(2)
        do {
            $state = Invoke-Step $GitHubCli @('pr','view',[string]$pr.number,'--json','statusCheckRollup') | ConvertFrom-Json
            if ($state.statusCheckRollup.Count) { break }
            Start-Sleep -Seconds 5
        } until ([DateTime]::UtcNow -ge $deadline)
        Invoke-Step $GitHubCli @('pr','checks',[string]$pr.number,'--watch','--fail-fast','--interval','15')
        Invoke-Step $GitHubCli @('pr','merge',[string]$pr.number,'--merge','--match-head-commit',$head)
        $pr = Invoke-Step $GitHubCli @('pr','view',[string]$pr.number,'--json','state,mergeCommit') | ConvertFrom-Json
    }
    if ($pr.state -ne 'MERGED' -or !$pr.mergeCommit.oid) { throw 'The pull request has not merged.' }
    Invoke-Step git @('fetch','origin','main')
    $merge = $pr.mergeCommit.oid
    Invoke-Step git @('merge-base','--is-ancestor',$merge,'origin/main')
    $ref = "refs/tags/$tag"
    $existing = Invoke-Step git @('ls-remote','origin',$ref)
    if ($existing -and ($existing -split '\s+')[0] -cne $merge) { throw "$tag already exists on a different commit." }
    if (!$existing) { Invoke-Step git @('push','origin',"${merge}:$ref") }
    $deadline = [DateTime]::UtcNow.AddMinutes(3)
    do {
        $runs = Invoke-Step $GitHubCli @('run','list','--workflow','release.yml','--commit',$merge,'--event','push','--limit','10','--json','databaseId,headBranch') | ConvertFrom-Json
        $run = $runs | Where-Object headBranch -CEQ $tag | Select-Object -First 1
        if (!$run) { Start-Sleep -Seconds 5 }
    } until ($run -or [DateTime]::UtcNow -ge $deadline)
    if (!$run) { throw "No release workflow run was found for $tag." }
    Invoke-Step $GitHubCli @('run','watch',[string]$run.databaseId,'--exit-status','--interval','20')
    $release = Invoke-Step $GitHubCli @('release','view',$tag,'--json','isPrerelease,assets,url') | ConvertFrom-Json
    $assetNames = @("RA-Studio-Velocity-$version-Installer.exe","RA-Studio-Velocity-$version-Setup.exe",
        "RA-Studio-Velocity-$version-Portable.zip",'SHA256SUMS.txt','manifest.sig')
    if (!$release.isPrerelease -or @($assetNames | Where-Object { $_ -cnotin $release.assets.name }).Count) {
        throw 'Published prerelease assets are incomplete.'
    }
    $release.url
} finally { Pop-Location }
