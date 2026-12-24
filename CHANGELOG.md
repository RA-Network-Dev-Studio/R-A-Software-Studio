# Changelog

## v1.0.3-beta

- Refine voice controls and add private microphone monitoring.
- Add generated stereo chimes and a floating call overlay.
- Animate notification expansion and refine installer transitions.
- Consolidate AI agent rules in AGENTS.md and remove superseded reports and release notes.

## v1.0.2-beta

- Add signed in-app updates with a stable default channel and per-profile early access.
- Add isolated local profiles, a profile switcher, and a clearer sign-in layout.
- Clarify Security Center results for Ed25519-signed builds and local builds without a feedback relay.
- Brand feedback relayed to Discord and preserve supported media attachments.

## v1.0.1-beta

- Add typed bilingual messages, isolated peer identifiers, and copyable diagnostic summaries.
- Add keyboard focus traversal in shared controls, installer navigation, and an optional high-contrast theme.
- Lock on Windows session lock or configured inactivity. Sensitive clipboard entries expire after 30 seconds if unchanged.
- Include the signed integrity manifest workflow, portable recovery, and built-in cryptographic self-tests from the hardening branch.

## v1.0.0-beta.1

- Added optional Windows-bound sign-in with explicit revocation on lock.
- Preserved Live Sync baselines and rapid edits across reopens.
- Updated the native installer, solo voice presence and Windows verification workflows.

## v1.0.0-beta · Windows x64 staff preview

- Adopted the Velocity brand across the native client, notification windows, executable resources and installers.
- Added the animated GPUI installer introduction, standard setup and portable archive. Alpha remains separate.
- Restored taskbar minimize, tray-only close, monitor work-area positioning and a taller tray layout.
- Added a Direct3D backdrop pass and refined Hebrew feedback layout.
- Updated DTLS key exchange dependencies. See [vendor changes](vendor/README.md).
- Prepared an optional Alpha migration banner and publication media slots.

## Native development milestones

| Build | Change |
| --- | --- |
| 1.0.0.9 | Argon2id profile migration, encrypted local data, Noise XX, eight security checks |
| 1.0.0.8 | Welcome screen, password slider, network settings and theme icons |
| 1.0.0.7 | Security Center, desktop notification stack and sound controls |
| 1.0.0.6 | Text selection, search transitions, dropdowns and restart shortcut |
| 1.0.0.5 | On-demand feedback composer with attachments |
| 1.0.0.4 | Login, chat, localization and navigation polish |
| 1.0.0.3 | Native capture and sharing picker, portable packaging |

## 1.0.0-alpha.3 · Legacy

The Electron renderer and Go engine remain available independently. Native profiles and the encrypted peer protocol are not backward-compatible.
