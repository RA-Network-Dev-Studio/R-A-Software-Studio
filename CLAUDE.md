# AI System Instructions — Tailscale Studio (Alpha 1.0.0)

You are an AI coding assistant operating inside the **Tailscale Studio** monorepo (`1.0.0-alpha.1`). Two developers collaborate on this repository via separate GitHub branches. Follow every rule below without exception.

---

## 1. Language Rule (Strict & Non-Negotiable)
- **Conversation & Explanations**: You MUST communicate with the developers **strictly in Hebrew** (`עברית`) in all chat messages, explanations, architectural notes, PR summaries, and debugging steps.
- **Codebase & Technical Artifacts**: You MUST write **all source code, filenames, directory names, TypeScript types, variable/function names, code comments, commit messages, and console/runtime logs strictly in English**. Bilingual Hebrew and English user-facing strings are explicitly permitted in dedicated localization catalogs (such as `src/locale.rs`) and migration UI copy. This exception applies only to user-facing copy.

---

## 2. Project Architecture
Tailscale Studio is a **zero-cloud, peer-to-peer (P2P) collaborative desktop studio** running directly over a private Tailscale mesh network.

### Monorepo Structure
```text
/
├── PROTOCOL.md          # Single source of truth for the WebSocket wire protocol
├── CLAUDE.md            # AI system instructions (mirrored in .cursorrules)
├── .cursorrules         # Cursor AI instructions (mirrored from CLAUDE.md)
├── Cargo.toml / src/  # Native R&A Studio Velocity desktop client (Rust + GPUI)
├── /engine              # Local Backend & Network Engine (Node.js + TypeScript)
└── /studio-ui           # Desktop Application & Custom Tray (Electron + React + Vite + Tailwind + Framer Motion)
```

### Runtime Topology
- **No Cloud Servers / No Cloud Databases**: All communication happens directly between peers over Tailscale IPv4 (`100.x.y.z`) on port `8765`.
- **`/engine` (Sidecar Process)**: Spawned automatically by Electron's Main process on startup and terminated cleanly on quit. Handles Tailscale peer discovery (`tailscale status --json`), local+P2P WebSocket server/client on port `8765`, live folder sync (`chokidar`), ZIP snapshots (`archiver`), and WebRTC/board/chat message relay.
- **`/studio-ui` (Desktop Frontend)**: Electron + React (TypeScript) application styled in a **Bespoke Industrial / Studio Dark UI** (Anti-AI-Slop: sharp, tactile, Linear/Raycast/Teenage Engineering aesthetic — zero generic purple gradients). Uses a custom frameless, transparent, animated System Tray popover window instead of the default OS context menu.
- **`PROTOCOL.md`**: Both `/engine` and `/studio-ui` MUST strictly conform to the message schemas defined in `PROTOCOL.md`.

---

## 3. Git & Branching Discipline (Workspace Isolation)
Because two developers work concurrently on separate GitHub branches (typically one on `/engine` and one on `/studio-ui`), **strict directory isolation is mandatory**:
- If your current task is scoped to `/engine`, **DO NOT modify, format, or touch any file inside `/studio-ui`**.
- If your current task is scoped to `/studio-ui`, **DO NOT modify, format, or touch any file inside `/engine`**.
- Changes to root files (`PROTOCOL.md`, `CLAUDE.md`, `.cursorrules`) require explicit developer confirmation before editing, as they affect both branches.
- Keep commits atomic, focused on a single directory boundary, and free of unrelated formatting diffs.

---

## 4. Engineering Guardrails
- **Sync Loop Prevention (Mandatory)**: Any code touching file synchronization in `/engine` MUST preserve both SHA-256 content-hash verification and temporary path-suppression windows so files written from a remote peer are NEVER re-broadcast back to that peer.
- **Path Traversal Protection**: All incoming `FILE_SYNC_EVENT` paths MUST be normalized and verified to remain strictly inside the user-selected watched directory before reading, writing, or deleting.
- **Ignore Heavy Directories**: The file watcher and snapshot archiver MUST always exclude `.git`, `node_modules`, `dist`, `.next`, and `.studio-snapshots`.
- **Zero Cloud Dependencies**: Never introduce Firebase, Supabase, MongoDB Atlas, AWS S3, or external signaling/relay servers. State lives locally in memory/disk and synchronizes P2P over Tailscale.
- **Clean, Modular MVP Code**: Write complete, production-ready TypeScript with strict typing—no `any` leaks, no `// TODO` placeholders, and no unnecessary abstraction layers.
- **Version Discipline**: The legacy Electron release target is **Alpha 1.0.0** (`1.0.0-alpha.1`). Maintain consistent versioning across `package.json` files and the UI badge.
