# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `Alpha 1.0.0` (`1.0.0-alpha.1`) | Active |

## Security Architecture

R&A Studio Launcher is designed around a **Zero-Cloud, Local-First** trust boundary:

1. **Peer-to-Peer Transport over Tailscale:**
   - All live file sync events, workspace board updates, chat messages, and WebRTC signaling travel directly between authenticated devices inside your private Tailscale WireGuard mesh (`ws://<peer-tailscale-ip>:8765`).
   - No relay databases, telemetry collectors, or third-party cloud servers store your source code, notes, or credentials.

2. **Local Encrypted Profile Vault:**
   - User identities are stored strictly on the local filesystem and encrypted using authenticated encryption (`AES-256-GCM` with per-user Additional Authenticated Data) derived via `crypto.scrypt` with a unique 32-byte random salt per profile.
   - Optional session persistence ("Keep this device signed in") relies on Electron's OS-backed `safeStorage` (Windows DPAPI) and never writes plaintext passwords to disk.
   - Exported `.rastudio` profile files remain fully encrypted and tamper-evident; authentication tags are verified prior to decryption.
   - Failed sign-in attempts enforce progressive rate-limiting delays to mitigate local brute-force guessing.

3. **Electron Process Isolation:**
   - Both the main Studio window and the frameless System Tray window enforce `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`, and `webSecurity: true`.
   - All privileged filesystem, dialog, and vault operations are mediated strictly through an explicit `contextBridge` preload contract.

## Reporting a Vulnerability

If you discover a security vulnerability, authentication bypass, or unsafe IPC exposure:

1. **Do not** open a public issue or post exploit details in public channels.
2. Report the finding directly to the R&A Studio maintainers via GitHub Security Advisories (`Security -> Advisories -> Report a vulnerability`) in the `RA-Network-Dev-Studio/R-A-Studio-Launcher` repository.
3. Include reproduction steps, affected component (`/engine`, `/studio-ui`, or `/installer`), and any relevant logs.

Maintainers will acknowledge reports promptly and coordinate a fix prior to any release publication.
