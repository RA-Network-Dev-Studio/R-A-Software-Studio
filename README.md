<div align="center">
<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/branding/ra-velocity-light.png">
  <img src="assets/branding/ra-velocity-dark.png" width="132" height="132" alt="R&A Studio Velocity">
</picture>

# R&A Studio Velocity

**Plan work, share code and talk to your team from a single native Windows workspace.**

![Rust](https://img.shields.io/badge/Rust-2024-243241)
![GPUI](https://img.shields.io/badge/UI-GPUI-5296ce)
![Windows x64](https://img.shields.io/badge/Windows_11-x64-286799)
[![Security Audited](https://img.shields.io/badge/Security_Audited-internal-287963)](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/blob/v1.0.2-beta/docs/SECURITY_AUDIT_1.0.0.9.md)
![Beta](https://img.shields.io/badge/version-v1.0.3--beta-556481)

[Get the beta](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/releases/tag/v1.0.3-beta) · [Verify a download](SECURITY.md) · [Build locally](CONTRIBUTING.md) · [Changes](CHANGELOG.md)
</div>

## Windows 11 staff preview

Choose **one** download from the tagged pre-release. Release links become live after publication. The preview is unsigned. [Check SHA-256](SECURITY.md#verify-a-download) before opening a file. If Windows blocks it, contact the maintainer for a verified build.

| Download | Use it for |
| --- | --- |
| [Installer.exe](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/releases/download/v1.0.3-beta/RA-Studio-Velocity-1.0.3-beta-Installer.exe) | Animated GPUI introduction, performance comparison and guided setup |
| [Setup.exe](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/releases/download/v1.0.3-beta/RA-Studio-Velocity-1.0.3-beta-Setup.exe) | Standard per-user Windows setup, without the introduction |
| [Portable ZIP](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/releases/download/v1.0.3-beta/RA-Studio-Velocity-1.0.3-beta-Portable.zip) | Extract the entire folder and run RA-Studio.exe. Keep the DLLs and SHA-256 sidecar beside it. Data still belongs to your Windows account |

Back up your workspace before testing. Close Alpha before the first launch so Velocity can read a consistent copy of supported preferences and the profile. Alpha stays installed. The beta uses its own installation and `%APPDATA%\RA-Studio-Rust` data directory. Avoid running both clients on the same sync folder or port. Both peers must run compatible native builds. Enable Tailscale for direct collaboration.

## Inside the workspace

- **Board and quick chat** — track work, exchange snippets and jump to commands with Ctrl+K.
- **Live sync and snapshots** — watch a project, review file activity and create authenticated encrypted snapshots.
- **Voice and sharing** — native audio, video and window selection with WebRTC media.
- **Developer tools** — reusable commands, JSON, secure password generation and conversions.
- **Security Center** — inspect the active profile, local data, process protections, network state and build checksum on demand.

## Showcase

[Capture guide and media slots](docs/media/README.md)

![Workspace](docs/media/workspace.png)

![Security Center](docs/media/security.png)

![Performance](docs/media/performance.png)

![Installer](docs/media/installer.png)

## Performance reference

| Measurement | Electron Alpha estimate | Velocity beta on Windows x64 |
| --- | ---: | ---: |
| Idle memory | 250+ MB | 26.21 MiB private working set |
| Voice screen | 320+ MB active session estimate | 28.50 MiB private, no call |
| Idle CPU | — | 0.062% on board |
| Frame draw time, p95 | — | 0.77–0.95 ms |
| Cold launch and restart | Multi-second estimate | Sub-second target |

[Native beta measurements](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/blob/v1.0.2-beta/docs/PR_RELEASE_NOTES_v1.0.0-beta.md#benchmarks-and-limits) used a single process and a display presenting about 75 frames per second. Alpha figures are team estimates, with no matched memory counter or live call in this run. The approximate 90% idle reduction is illustrative. Drawing time excludes presentation. A 120 Hz monitor and full session measurements are required to validate that target.

## Architecture and security

GPUI draws through Direct3D 11. Tokio handles network and synchronization work. The native media path runs in the application process. The installer reuses the same executable for its optional introduction. A feedback report leaves the device only on explicit submission. [Feedback setup and delivery](docs/FEEDBACK.md) describes the external service.

Argon2id protects new profile passwords. AES-256-GCM authenticates stored data, DPAPI binds local key material to the Windows account, and Noise XX protects peer messages and media signaling. Verify first-contact fingerprints independently. The [internal review](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/blob/v1.0.2-beta/docs/SECURITY_AUDIT_1.0.0.9.md) predates this beta. Read [beta verification and known limits](https://github.com/RA-Network-Dev-Studio/RA-Studio-Velocity/blob/v1.0.2-beta/docs/PR_RELEASE_NOTES_v1.0.0-beta.md) before testing.

| Path | Purpose |
| --- | --- |
| src, assets, Cargo.toml | Native application and branding |
| installer/studio.nsi, installer/package.ps1 | Both Windows install paths, portable archive and checksums |
| vendor | [Two documented upstream adaptations](vendor/README.md) |
| studio-ui, go-core, engine | Preserved Alpha client and engine sources |
| legacy-electron-migration-banner | [Dismissible Alpha announcement](legacy-electron-migration-banner/README.md) after sign-in. Downloads open only on request |

[Security policy](SECURITY.md) · [Contributor guide](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [License](LICENSE) · [Media rights](TRADEMARKS_AND_MEDIA_RIGHTS.md)

© 2026 R&A Network Dev Studio. All rights reserved.
