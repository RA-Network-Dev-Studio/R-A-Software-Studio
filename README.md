<div align="center">

<img src="studio-ui/src/assets/ra-logo.png" alt="R&A Studio" width="96" height="96" />

# R&A Studio Launcher

**Local-first, zero-cloud collaborative desktop workspace engineered for direct peer-to-peer development over Tailscale.**

[![Version](https://img.shields.io/badge/version-Alpha%201.0.0-38BDF8?style=flat-square)](https://github.com/RA-Network-Dev-Studio/R-A-Software-Studio/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0F172A?style=flat-square)](https://github.com/RA-Network-Dev-Studio/R-A-Studio-Launcher)
[![Network](https://img.shields.io/badge/network-Tailscale%20P2P-10B981?style=flat-square)](https://tailscale.com)
[![License](https://img.shields.io/badge/license-Private%20%2F%20R%26A%20Studio-64748B?style=flat-square)](#)

</div>

R&A Studio Launcher unites real-time folder synchronization, direct WebRTC voice and screen sharing, a persistent Kanban workspace board, and an encrypted local profile vault inside a single low-overhead Windows desktop application — with zero third-party cloud servers in the data path.

## Core Capabilities

- **Direct Tailscale Peer Discovery:** Automatically detects active teammates on your Tailnet and opens direct peer-to-peer WebSocket tunnels on port `8765`.
- **Live Code Sync & Snapshots:** Watches local project directories with loop-safe hash verification and exports instant timestamped ZIP snapshots.
- **Voice & Screen Collaboration:** Native peer-to-peer WebRTC audio and screen sharing signaled directly through your Tailscale IPv4 link.
- **Persistent Workspace Board:** Drag-and-drop notes, tasks, and code snippets with instant state retention across views and bilingual RTL/LTR support (Hebrew & English).
- **Custom System Tray & Local Vault:** Frameless animated System Tray controls paired with an encrypted local profile vault and portable `.rastudio` backup files.

## Visual Previews

> Place your application screenshots inside `docs/assets/` using the filenames below (`workspace-preview.png`, `tray-preview.png`, `installer-preview.png`) to populate this gallery automatically.

<p align="center">
  <img src="docs/assets/workspace-preview.png" alt="R&A Studio Workspace & Live Sync" width="92%" />
</p>

| Custom System Tray Popover | Interactive Animated Installer |
| :---: | :---: |
| <img src="docs/assets/tray-preview.png" alt="System Tray Popover" width="100%" /> | <img src="docs/assets/installer-preview.png" alt="Animated Windows Installer" width="100%" /> |

## Architecture

R&A Studio splits UI rendering and system/network I/O into two isolated processes communicating over loopback WebSockets, while peer traffic travels directly across your Tailscale WireGuard mesh:

```mermaid
flowchart LR
    subgraph Local["Local Windows Workstation"]
        UI["/studio-ui<br/>Electron + React + WebRTC"]
        Engine["/engine<br/>Node.js Sidecar (Port 8765)<br/>Chokidar · Archiver · Tailscale CLI"]
        Vault[("Encrypted Local Vault<br/>scrypt + AES-256-GCM")]
        UI <-->|"ws://127.0.0.1:8765"| Engine
        UI <-->|"Sandboxed IPC"| Vault
    end

    subgraph Tailnet["Tailscale WireGuard Mesh (P2P)"]
        Tunnel["Direct Encrypted Tunnel<br/>ws://&lt;peer-tailscale-ip&gt;:8765"]
    end

    subgraph Remote["Teammate Workstation"]
        Peer["Remote R&A Studio<br/>/engine + /studio-ui"]
    end

    Engine <--> Tunnel <--> Peer
```

## Repository Structure

```text
R-A-Studio-Launcher/
├── engine/         # Standalone Node.js + TypeScript P2P networking & file sync sidecar
├── studio-ui/      # Electron + React + Tailwind + Framer Motion desktop interface
├── installer/      # Dual Windows packaging pipeline (NSIS setup.exe & animated installer.exe)
├── scripts/        # Unified monorepo release automation (build-release.mjs / .ps1)
├── docs/assets/    # Screenshot assets for repository documentation
└── release/        # Generated Windows release installers (gitignored)
```

## Getting Started

### Prerequisites

- **Windows 10 / 11 (x64)**
- **Node.js 20+** and **npm 10+**
- **Tailscale** installed and signed in on your machine

### Local Development

```bash
# 1. Install dependencies across workspaces
npm install
npm --prefix engine install
npm --prefix studio-ui install

# 2. Start /engine and /studio-ui concurrently
npm run dev
```

### Building Windows Release Installers

Run the unified release pipeline from the repository root (ensure the directory path does not contain `&`):

```bash
npm run build:release
```

The build outputs two standalone Windows installers under `release/v1.0.0-alpha.3/`:

| Artifact | Description |
| :--- | :--- |
| `RA-Studio-1.0.0-alpha.3-setup.exe` | Native Windows NSIS wizard for fast, lightweight installation |
| `RA-Studio-1.0.0-alpha.3-installer.exe` | Custom animated Electron installer with R&A Studio visual styling |

Upload both executables directly as assets to a new **GitHub Release** tagged `v1.0.0-alpha.3`.

## Documentation

- [Security Policy](SECURITY.md) — Zero-cloud P2P architecture, local encryption model, and vulnerability reporting.
- [Contributing Guide](CONTRIBUTING.md) — Branching strategy, monorepo boundaries, and commit conventions for the R&A Studio team.
