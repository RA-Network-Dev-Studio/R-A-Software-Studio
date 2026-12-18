# R&A Studio Velocity v1.0.0-beta.1

## Stabilization

- Compare actual file state rather than discarding every event for 2.5 seconds after an incoming sync operation. Store the acknowledged content baseline by workspace and peer in the encrypted outbox.
- Drain the background workspace writer before rereading the vault. Guard length reads in the native DTLS parser.
- Keep the optional saved session in an ACL-protected DPAPI record bound to the current Windows user. The record contains the vault data key and the profile wrapping key needed to restore the existing encrypted identity. Both are checked against the current profile. Lock, sign-out, password changes and forgetting the device revoke the previous record. An opted-in password change can create a new record.
- Address the CMake 4 policy compatibility failure for bundled Opus on Windows runners. Add dependency review, Rust CodeQL and installer smoke coverage.

- Archive the prior encrypted profile, workspace and outbox before starting a clean workspace. Existing snapshots in linked folders remain in place, and their metadata is preserved in the archived workspace.
- Restore the previous native installation, shortcuts and registry values when a post-copy step fails. Check executable usage through Windows Restart Manager before removal, and report the result from the detached helper.
- Use a public HTTPS feedback relay. Refuse direct webhook embedding unless explicitly building a local private executable.

The native installer shares the application executable. The local Windows test covers extraction, SHA-256, shortcuts, registration and removal. Loopback tests cover encrypted voice presence, and physical two-PC media and 120 Hz performance verification remain open.
