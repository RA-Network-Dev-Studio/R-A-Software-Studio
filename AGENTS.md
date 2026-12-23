# R&A Studio Velocity agent guide

This is the single source of truth for every AI coding agent in this repository. `CLAUDE.md`, `.cursorrules` and `.github/copilot-instructions.md` only point here. Change rules in this file, never in the pointers.

## 1. Language

- **Conversation**: talk to the developers in Hebrew (`עברית`) only. This covers chat, explanations, summaries and debugging steps.
- **Technical artifacts**: write source, identifiers, filenames, comments, logs, commit messages and PR text in English only.
- **Interface copy**: add new Hebrew and English strings only to `src/locale.rs`, or to the copy of the legacy migration banner. Use the `catalog!` macro and read strings with `locale::message` or `locale::typed`.
- Older native modules still use Hebrew literals as translation keys. Do not add more. Move a literal to the catalog when you change its line. Status strings that code compares must move together with every comparison.

## 2. Repository map

| Path | Purpose |
| --- | --- |
| `src/` | Native Windows x64 client in Rust and GPUI. This is the active product |
| `src/engine/` | Tokio networking, Noise channel, file sync, legacy protocol frames |
| `src/media/` | WASAPI audio, DSP, WebRTC, capture and the sharing picker |
| `src/feedback/` | Optional feedback composer and HTTPS transport |
| `src/installer/`, `installer/bootstrap/` | Six-step GPUI installer and its self-extracting bootstrap |
| `installer/package.ps1`, `installer/studio.nsi` | Release packaging, checksums and standard Setup |
| `vendor/` | Patched upstream crates. Read `vendor/README.md` before touching them |
| `studio-ui/`, `engine/`, `go-core/` | Legacy Electron Alpha, versioned separately as `1.0.0-alpha.3` |
| `PROTOCOL.md` | Wire format shared with the legacy engine |
| `docs/DESIGN_TOKENS.md` | Visual reference for colors, spacing and motion |

`main.rs` starts the app, `shell.rs` owns navigation, `live.rs` connects engine events to the UI, `ui.rs` holds shared elements, `desktop.rs` owns the tray, notifications and native popups, and `sound.rs` synthesizes cues.

## 3. Resource budget

- Idle private working set: about 25–35 MiB. Idle CPU: below 0.05% of the whole machine.
- A closed window, modal, popup or call costs 0 MB. Allocate on open. On close, release state, textures, buffers, timers and threads.
- Request animation frames only while something visibly moves. Never poll while idle.
- Never block the UI thread on files, network or cryptography.
- Measure release builds after warm-up. Record the scenario, sample length and display frequency.

## 4. Security and cryptography

- Profiles: Argon2id (64 MiB, 3 iterations) and AES-256-GCM with a unique nonce per encryption. Keep associated data distinct for each record type.
- Local keys: Windows DPAPI in the current user context. Hold secrets in `Zeroizing` buffers and never log them.
- Peers: Noise XX with pinned identities and out-of-band fingerprint verification. Never fall back to plaintext. Never expose the peer port publicly.
- Media: DTLS/SRTP. Microphone monitoring stays local and must never create an encoder or a network path.
- Updates: verify the detached Ed25519 signature over `SHA256SUMS.txt` before trusting an installer, then recheck the staged file.
- Keep signing seeds, webhooks and tokens out of the repository. Run `scripts/scan-secrets.ps1` on release output.
- Document the invariant and lifetime behind every `unsafe` block.

### File sync

- Prevent loops with both SHA-256 content checks and temporary path suppression. A file written from a peer must never return to that peer.
- Normalize every incoming path and prove it stays inside the watched folder before any read, write or delete.
- Always exclude `.git`, `node_modules`, `dist`, `.next` and `.studio-snapshots`.
- Preserve receive-only mode and the quarantine for sensitive executable paths.

### Network boundary

Collaboration runs directly between peers over Tailscale on port `8765`. Do not add cloud databases, storage, signaling or media relays. Two outbound HTTPS paths exist: GitHub Releases for update checks, and the optional feedback relay in `docs/FEEDBACK_RELAY_SETUP.md`, which receives a report only when the user submits it.

## 5. Interface

- Aim for a sharp, tactile industrial look. Use dark slate surfaces, restrained frosted glass and 140 ms transitions. Avoid purple gradients and decorative glow.
- Mirror layout for Hebrew RTL and English LTR, including icons, alignment and popup anchors. Check punctuation, numbers and wrapping in both languages.
- Isolate Latin text, code, versions and numbers inside Hebrew. If order still breaks, split the text into separate elements.
- Align the caret and selection in `editor.rs` to glyph boundaries. Test dragging, double-click, Shift+arrows and Ctrl+A.
- Reveal native popups only after the first Direct3D frame is presented. On close, cancel pending reveals and hide the window before releasing its swap chain. This prevents white flashes and crashes.
- Respect DPI and the monitor work area. Anchor the tray panel to its icon rectangle, not the cursor.
- `−` minimizes to the taskbar, `X` hides to the tray, and Exit in the tray ends the process.

## 6. Git and releases

- Two developers work in parallel. Keep native, `engine/` and `studio-ui/` changes in separate commits where practical. Do not format or touch a directory outside the task. A coordinated version bump may update the legacy banner link.
- Changes to `PROTOCOL.md` and to this file need explicit developer approval.
- Write complete code with strict types. Leave no placeholders and add no unneeded abstraction.
- Keep the version consistent in `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `README.md`, `SECURITY.md`, the migration banner and both `docs/*_RELEASE_NOTES_v<version>.md` files.
- Ship a beta from a clean `beta/*` branch with `scripts/ship-beta.ps1`, which runs in Windows PowerShell 5.1 or PowerShell 7. It validates, pushes, waits for CI, merges, tags, and checks the signed pre-release. Never move a published tag.

## 7. Required checks

Reproduce the problem first, keep the change focused, then run these without warnings:

```powershell
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm --prefix studio-ui run build
npm --prefix studio-ui run test:velocity
actionlint
```
