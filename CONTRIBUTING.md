# Contributing to R&A Studio Launcher

This guide defines the workflow and engineering conventions for **Adam** and **Roy** working inside the `RA-Network-Dev-Studio/R-A-Studio-Launcher` monorepo.

## Monorepo Boundaries

Keep responsibilities strictly separated to avoid circular dependencies and broken release builds:

| Directory | Responsibility | Rules |
| :--- | :--- | :--- |
| `/engine` | Tailscale peer discovery, WebSocket hub (`:8765`), Chokidar file sync, ZIP snapshots | Pure Node.js + TypeScript. Never import Electron or React modules. |
| `/studio-ui` | Electron main/preload/vault, React UI, WebRTC media, System Tray | Communicates with `/engine` strictly over `ws://127.0.0.1:8765`. Keep IPC surfaces minimal and sandboxed. |
| `/installer` | NSIS config, custom animated installer UI, Windows shortcut & registry scripts | Never hardcode absolute user paths or `&` characters in build filenames. |
| `/scripts` | Release build orchestration (`build-release.mjs`) | Must remain cross-checkable and deterministic on Windows x64. |

## Branching Workflow

Never push experimental work directly to `main`. Create focused feature or fix branches scoped to the area you are modifying:

- Engine changes: `feat/engine-<short-name>` or `fix/engine-<short-name>`
- UI / Electron changes: `feat/ui-<short-name>` or `fix/ui-<short-name>`
- Installer / CI / Docs: `chore/installer-<short-name>` or `docs/<short-name>`

### Example Flow

```bash
git checkout main
git pull origin main
git checkout -b feat/ui-tray-controls

# Make changes, verify builds, then push
git push -u origin feat/ui-tray-controls
```

Open a Pull Request into `main` once your branch passes local verification.

## Commit Conventions

Use concise **Conventional Commits** in English:

- `feat(ui): add notification preview button in settings`
- `fix(ui): prevent Ctrl+K badge overflow in RTL search bar`
- `feat(engine): optimize Tailscale peer deduplication`
- `chore(release): update Alpha 1.0.0 installer packaging`
- `docs(readme): add architecture diagram and visual previews`

## Pre-PR Verification Checklist

Before opening or merging a Pull Request:

1. **Zero Mock / Dummy Data:** No hardcoded fake peers, simulated popouts, or placeholder cards.
2. **Type-Check & Build Cleanly:**
   ```bash
   npm --prefix engine run build
   npm --prefix studio-ui run build
   ```
3. **Bilingual & RTL Parity:** Verify any new UI string exists in both `en` and `he` inside `studio-ui/src/i18n/translations.ts` and renders symmetrically in both RTL and LTR.
4. **Release Sanity Check:** For major milestones, run `npm run build:release` from a path without `&` and test both `setup.exe` and `installer.exe`.
