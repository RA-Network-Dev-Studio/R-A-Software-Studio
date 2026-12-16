# No secret arguments or values in command history.
[CmdletBinding()]
param([switch]$Clear)
$ErrorActionPreference = 'Stop'
$name = 'RA_FEEDBACK_WEBHOOK_URL'
if ($Clear) {
    [Environment]::SetEnvironmentVariable($name,$null,'User')
    [Environment]::SetEnvironmentVariable($name,$null,'Process')
    Write-Host 'Feedback disabled for future builds.'
    return
}
Add-Type -AssemblyName System.Security
$secret = Read-Host 'Discord webhook URL (hidden)' -AsSecureString
$ptr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secret)
try {
    $raw = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr)
    if ($raw -cnotmatch '\Ahttps://discord\.com/api/webhooks/[0-9]{15,20}/[a-zA-Z0-9_-]{32,200}\z') { throw 'Invalid Discord webhook URL.' }
    $bytes = [Text.Encoding]::UTF8.GetBytes($raw)
    $protected = [Security.Cryptography.ProtectedData]::Protect($bytes,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    $value = 'dpapi:' + [Convert]::ToBase64String($protected)
    [Environment]::SetEnvironmentVariable($name,$value,'User')
    [Environment]::SetEnvironmentVariable($name,$value,'Process')
    Write-Host 'Protected feedback configuration saved for the current Windows user. Restart from a refreshed user environment. Rebuild to embed for this Windows account.'
} finally {
    if ($bytes) { [Array]::Clear($bytes,0,$bytes.Length) }
    $raw=$null
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr)
    $secret.Dispose()
}
