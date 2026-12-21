function Read-LocalManifestSigningSeed {
    $value = [Environment]::GetEnvironmentVariable('RA_MANIFEST_SIGNING_KEY_HEX', 'User')
    if (!$value -or !$value.StartsWith('dpapi:', [StringComparison]::Ordinal)) {
        throw 'Run scripts/provision-manifest-key.ps1 to provision the local signing key.'
    }
    $seed = [Security.Cryptography.ProtectedData]::Unprotect(
        [Convert]::FromBase64String($value.Substring(6)), $null,
        [Security.Cryptography.DataProtectionScope]::CurrentUser
    )
    if ($seed.Length -ne 32) {
        [Array]::Clear($seed, 0, $seed.Length)
        throw 'Invalid local signing seed length.'
    }
    return ,$seed
}
