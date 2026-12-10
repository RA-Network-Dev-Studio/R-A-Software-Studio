# R&A Studio — Go Core Sidecar (`ra-core.exe`)

Lightweight Go 1.22+ performance sidecar (~10MB RAM) handling the two heaviest background workloads for R&A Software Studio:

1. **High-Speed File Watcher & Streaming SHA-256 Hashing (`watcher.go`)** — Recursive `fsnotify` watcher with `120ms` per-file debounce and zero-bloat streaming SHA-256 checksums.
2. **Real-Time Tailscale Network Monitor (`tailscale.go`)** — Continuous low-CPU polling of `tailscale status --json` emitting diff-only state updates.

## Local IPC Endpoints
- WebSocket stream: `ws://127.0.0.1:8766/ws`
- Live telemetry & memory health: `http://127.0.0.1:8766/health`

## Build on Windows (PowerShell)
```powershell
cd go-core
go mod tidy
go build -ldflags="-s -w -H=windowsgui" -o bin/ra-core.exe .
```
