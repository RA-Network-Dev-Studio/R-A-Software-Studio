# Reporting security issues

Use [private vulnerability reporting](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/security/advisories/new) when enabled. Otherwise contact a repository maintainer privately through the staff channel. Do not post security details in public issues or in the general feedback form. Include the version, affected component, observed impact and a minimal reproduction using synthetic data. Remove tokens, webhooks, credentials, network addresses and personal files. The team will triage, coordinate a fix and agree on disclosure timing privately.

| Line | Support |
| --- | --- |
| Velocity v1.0.3-beta | Current staff test build. Report regressions here |
| Native 1.0.0.9 and earlier | Historical builds. Upgrade on a backed-up copy |
| Electron Alpha | Separate legacy line, best effort only |

## Trust boundaries

- V3 profiles use Argon2id and AES-256-GCM. A remembered login alone cannot upgrade old password derivation. Unlock with the password. Windows DPAPI protects session and storage keys for the Windows user. Other software running as that user may also decrypt data.
- Workspace state, queued changes and new encrypted snapshots have separate authenticated contexts. Working source files, old archives and explicitly exported ZIPs remain readable. Keep an independent private backup. Do not roll back against migrated storage.
- Noise XX protects peer messages and signaling over Tailscale. Initial key pinning trusts the first connection. Verify fingerprints independently, restrict the tailnet, and investigate any key change before reconnecting. Media uses DTLS/SRTP. Never expose the peer port publicly.
- Optional reports go over HTTPS through a public relay. The relay holds the Discord webhook server-side. Rotate webhook credentials distributed in older builds. See [feedback relay setup](docs/FEEDBACK_RELAY_SETUP.md).
- The [1.0.0.9 internal audit](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/blob/v1.0.2-beta/docs/SECURITY_AUDIT_1.0.0.9.md) describes scope and residual risks. The beta changes are documented in [the PR notes](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/blob/v1.0.2-beta/docs/PR_RELEASE_NOTES_v1.0.0-beta.md). No external certification or guarantee of an empty plaintext heap is implied.

## Verify a download

Get the chosen file and SHA256SUMS.txt from the same trusted release. In PowerShell run the following from the download folder, changing the file name as needed.

```powershell
$file = 'RA-Studio-Velocity-1.0.3-beta-Setup.exe'
$entry = @(Get-Content SHA256SUMS.txt | Where-Object { $_ -match ('^[a-f0-9]{64}  ' + [regex]::Escape($file) + '$') })
if ($entry.Count -ne 1 -or (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -ne $entry[0].Substring(0,64)) { throw 'Missing or mismatched checksum' }
```

Stop if validation fails. A checksum from the same source cannot authenticate a compromised publisher. This preview is unsigned. The app's own sidecar checks local consistency only.

### Provision a release signing key

1. Run `pwsh -File scripts/provision-manifest-key.ps1` once and commit only the public pin.
2. Authenticate GitHub CLI with repository secret permissions, then run `pwsh -File scripts/provision-manifest-key.ps1 -Upload` to send the seed directly to GitHub Actions Secrets.
3. Confirm `RA_MANIFEST_SIGNING_KEY_HEX` appears in `gh secret list`, then trigger the release workflow.

### Native update verification

Release assets include `SHA256SUMS.txt` and a detached `manifest.sig`.
The detached signature binds the exact checksum file under the
`RA-Studio/release-checksums/v1` signing context. The native updater verifies it
with the embedded Ed25519 public key, checks the named installer and rechecks the
staged executable before handing it to Windows. The `manifest.sig` **inside**
each installer or portable bundle independently authenticates the application
manifest. Older releases without the detached signature are ineligible for
automatic installation.
