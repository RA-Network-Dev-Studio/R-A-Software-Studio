# Reporting security issues

Use [private vulnerability reporting](https://github.com/RA-Network-Dev-Studio/R-A-Software-Studio/security/advisories/new) when enabled. Otherwise contact a repository maintainer privately through the staff channel. Do not post security details in public issues or in the general feedback form. Include the version, affected component, observed impact and a minimal reproduction using synthetic data. Remove tokens, webhooks, credentials, network addresses and personal files. The team will triage, coordinate a fix and agree on disclosure timing privately.

| Line | Support |
| --- | --- |
| Velocity v1.0.0-beta.1 | Current staff test build. Report regressions here |
| Native 1.0.0.9 and earlier | Historical builds. Upgrade on a backed-up copy |
| Electron Alpha | Separate legacy line, best effort only |

## Trust boundaries

- V3 profiles use Argon2id and AES-256-GCM. A remembered login alone cannot upgrade old password derivation. Unlock with the password. Windows DPAPI protects session and storage keys for the Windows user. Other software running as that user may also decrypt data.
- Workspace state, queued changes and new encrypted snapshots have separate authenticated contexts. Working source files, old archives and explicitly exported ZIPs remain readable. Keep an independent private backup. Do not roll back against migrated storage.
- Noise XX protects peer messages and signaling over Tailscale. Initial key pinning trusts the first connection. Verify fingerprints independently, restrict the tailnet, and investigate any key change before reconnecting. Media uses DTLS/SRTP. Never expose the peer port publicly.
- Optional reports go over HTTPS to a configured Discord webhook. Version and OS diagnostics accompany submitted content. Do not submit secrets. A DPAPI-wrapped endpoint is account-bound. Rotate any endpoint distributed with an old client. See [feedback setup](docs/FEEDBACK.md).
- The [1.0.0.9 internal audit](docs/SECURITY_AUDIT_1.0.0.9.md) describes scope and residual risks. The beta changes are documented in [the PR notes](docs/PR_RELEASE_NOTES_v1.0.0-beta.md). No external certification or guarantee of an empty plaintext heap is implied.

## Verify a download

Get the chosen file and SHA256SUMS.txt from the same trusted release. In PowerShell run the following from the download folder, changing the file name as needed.

```powershell
$file = 'RA-Studio-Velocity-1.0.0-beta.1-Setup.exe'
$entry = @(Get-Content SHA256SUMS.txt | Where-Object { $_ -match ('^[a-f0-9]{64}  ' + [regex]::Escape($file) + '$') })
if ($entry.Count -ne 1 -or (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -ne $entry[0].Substring(0,64)) { throw 'Missing or mismatched checksum' }
```

Stop if validation fails. A checksum from the same source cannot authenticate a compromised publisher. This preview is unsigned. The app's own sidecar checks local consistency only.
