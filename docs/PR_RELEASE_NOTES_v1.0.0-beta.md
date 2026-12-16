# R&A Studio Velocity · v1.0.0-beta

**Base** `main` · **Head** `beta/v1.0.0-beta` · **Audience** Windows 11 x64 staff testers

## Review summary

The native application now lives at the repository root. The Electron client, Go components, Node build and legacy installer sources remain in place. The new PowerShell entry point builds Velocity. The former helper is preserved as `scripts/build-alpha.ps1`. After login, Alpha now displays a dismissible Velocity announcement. Downloading requires a choice and an explicit click. There is no automatic update.

## Architecture and review map

| Area | Implementation and review focus |
| --- | --- |
| Interaction | GPUI shell, bilingual editing and selection, board, quick chat, command palette, developer tools and profile workflows |
| Engine | Tokio tasks, bounded messages, peer identity, reconnects, file receipts and integrity checks in src/engine |
| Media | Native device handling, Opus, WebRTC, screen capture and camera paths. Validate device switching and physical calls separately |
| Storage | Authenticated local workspace, outbox and encrypted snapshot formats. Working files and exported ZIPs remain plaintext |
| Feedback | Optional, account-bound delivery configuration, attachment checks and direct HTTPS submission. Do not put real credentials in PRs |
| Windows | Two icon families generated at 15 sizes per theme. Preloaded HICON handles update the shell and both WM_SETICON slots. Three release runs measured 0.558, 0.702, 0.833, 0.450, 0.749 and 0.623 ms for theme switches. The 0.5 ms target was missed in five of six samples, excluding shell repaint |
| UI rendering | Direct3D 11 samples a temporary copy of the current window for a small blur under the feedback, welcome and screen-picker overlays. Desktop pixels outside the application are never sampled |
| Packaging | Size-oriented Rust release profile, fat LTO, one codegen unit, stripped symbols. Both packages use solid LZMA and the same application payload |

## Final Windows polish

- Velocity uses its own AppUserModelID on the process, main window and installer-created shortcuts. A pin created for the previous identity may need to be recreated from the new shortcut.
- The tray queries the registered notification icon rectangle and clamps the centered popup to the monitor work area. A language-aware fallback covers unavailable icon bounds.
- Desktop alerts wait for a presented Direct3D frame before appearing and hide before swapchain teardown. Check animation edges on physical Windows displays.
- The bilingual About panel separates mixed-direction terms. Diagnostics shows private working set, uptime, runtime task count and connection state. Filtered JSON exports use a bounded event vocabulary and omit workspace paths, message contents and credentials.
- Security Center can harden supported local files, migrate recognized legacy data, clear preview caches and rescan. Missing integrity sidecars can be restored only from a previously verified, protected digest matching the executable. Existing mismatches and ambiguous rollback cases require manual review.

## Compatibility and security

- The V3 profile uses Argon2id, 64 MiB, three passes and one lane. A password-authenticated upgrade can migrate older profiles. Remembered login alone cannot upgrade password material.
- User-bound DPAPI protects Windows key material. AES-256-GCM covers local data. Old workspaces are converted on opening. Same-user processes are within the DPAPI trust boundary.
- Noise XX authenticates encrypted peer traffic after first-contact pinning. Compare identities through an independent channel. Media signaling uses the encrypted channel. Both endpoints need compatible native builds.
- [Historical security audit](SECURITY_AUDIT_1.0.0.9.md) and [dependency notes](../vendor/README.md) describe separate review scopes. The beta updates the vendored DTLS adapter to x25519-dalek 3.0.0. Cargo.lock resolves only curve25519-dalek 5.1.0. RustSec reported zero known vulnerabilities without ignores. Seven unmaintained dependency warnings remain for audiopus_sys, chrono, paste, ttf-parser, zbus_names, zvariant and zvariant_derive.
- No signing certificate was supplied. The release checksum and local sidecar detect inconsistencies, without establishing publisher identity.

## Deployment and rollback

1. Store private backups of both application data and source folders before opening Velocity. Stop Alpha during the initial copy. Existing Electron storage is read through a temporary copy. No automatic removal or forced upgrade.
2. Choose the standard wizard, the GPUI onboarding path or the portable folder. The animated variant extracts the application and runtimes into the NSIS temporary directory, runs only the isolated introduction, and proceeds on explicit confirmation. Licensing, directory selection, shortcuts and uninstallation share the NSIS implementation. Startup is opt-in. Both installers use a dedicated Velocity installation directory, uninstall and startup names.
3. Use disposable test projects. Avoid simultaneous editors or clients synchronizing the same paths. Verify both ends and do not reuse native data in Alpha.
4. To roll back, exit the native tray process, uninstall only Velocity or remove the extracted folder, and reopen Alpha with its original data. Preserve the Windows account and export any encrypted work that must be transferred first. Uninstallation retains user data.

## Automation

- CI retains Go and Node checks and adds cached Windows Rust builds for main and beta branches. The CI artifact contains the executable, its integrity sidecar and a SHA-256 manifest.
- The PR and weekly audit check Rust advisories, the checked-out Git index and common plaintext credential patterns in the built executable. Two exact test fixtures are recognized by digest. This is not a full history or entropy audit.
- A version tag or manual dispatch builds from Cargo metadata and checks the release notes. Only the publication job has write access. Tag runs preserve an existing, verified CLI upload. A manual run can replace the four matching assets for the same commit.

## Verification

- Passed cargo fmt --check, cargo check --locked, cargo clippy --locked --all-targets -- -D warnings, cargo build --release --locked and cargo test --locked (65 tests).
- Tested the installation logic in both standard and animated modes before final packaging into fresh temporary directories using the VERIFY switch. Compared installed executable bytes, checked the two runtimes and sidecar, then uninstalled. Registry and shortcut changes intentionally excluded from that exercise.
- Tested both TypeScript configurations, the production Alpha build and the [migration banner](../legacy-electron-migration-banner/README.md) in an isolated Electron window using both languages and a mock bridge. Publish both assets before distributing the updated Alpha client.
- System-command testing verified taskbar minimization, hiding on close and clean exit from the tray. Repeated openings returned identical popup bounds of 282 × 410 at 100% scale, centered at x = 1679 with a 10 px gap above the reported icon rectangle on the test display. Check secondary displays and alternate taskbar positions separately.
- Captured 41 release views with an isolated profile, including diagnostics, repair results, the Hebrew feedback form and the tray. Both single and stacked alerts reported visible before capture. A 1.59 s toast observation found no uniformly bright triplets across 37 valid three-point samples within the alert. This does not cover every frame. A temporary shortcut returned the expected Velocity AppUserModelID. Media publication remains a separate editorial step.

## Benchmarks and limits

The earlier beta benchmark recorded one process. In tests/native-media.ps1, 14 board samples averaged 26.21 MiB private working set, 80.54 MiB total working set and 0.0615% CPU. The voice screen averaged 28.50 MiB private, 83.10 MiB total and 0.0293% CPU across 12 samples with microphone and playback inactive. The two rendering runs measured 74.64 and 74.97 FPS. Draw p95 was 0.767 and 0.945 ms. Full frame intervals at p95 were 13.50 and 13.52 ms.

| Release output | Bytes |
| --- | ---: |
| ra-studio.exe | 25,830,400 |
| RA-Studio-Velocity-1.0.0-beta-Setup.exe | 8,317,005 |
| RA-Studio-Velocity-1.0.0-beta-Installer.exe | 8,322,456 |
| RA-Studio-Velocity-1.0.0-beta-Portable.zip | 10,956,588 |

Both PE icon groups contain 15 sizes from 16 to 256 px. FileVersion and ProductVersion strings use v1.0.0-beta. The four numeric Windows resource fields represent 1.0.0.10. The three prepared asset hashes match SHA256SUMS.txt, and the extracted executable matches the release binary. Recreate the manifest after any rebuild or signing.

The earlier 1.0.0.9 baseline measured 25.91 MiB idle private working set and 28.36 MiB on the voice screen without a live call. The two idle CPU observations were 0.0487% and 0.0809% of total logical processor capacity. Team-provided Alpha estimates of 250+ MB idle and 320+ MB in a call were not re-measured on matching hardware. The comparison percentages in onboarding are illustrative. Cold boot under one second and sustained 120 Hz are targets.

Review hardware-specific memory, long calls, two-host synchronization, startup behavior, signed updates, setup shortcuts, tray anchoring across DPI changes and feedback provisioning before expanding beyond the staff group. Do not claim a matched active-session benchmark or universal zero overhead.
