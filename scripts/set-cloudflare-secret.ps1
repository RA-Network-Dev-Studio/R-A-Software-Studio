$ErrorActionPreference = 'Stop'
$secret = Read-Host 'Discord webhook URL' -AsSecureString
if ($secret.Length -eq 0) { throw 'A webhook URL is required.' }
$buffer = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secret)
try {
    [Runtime.InteropServices.Marshal]::PtrToStringBSTR($buffer) |
        npx --yes wrangler@4 secret put DISCORD_WEBHOOK_URL --config "$PSScriptRoot/wrangler.toml"
    if ($LASTEXITCODE) { throw 'Cloudflare rejected the secret update.' }
} finally {
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($buffer)
    $secret.Dispose()
}
