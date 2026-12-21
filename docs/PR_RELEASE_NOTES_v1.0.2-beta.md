# R&A Studio Velocity v1.0.2-beta

## Changes

- Adds an asynchronous GitHub Releases updater with a stable default channel and per-profile early access. Startup and manual checks share version selection. Downloads show progress and open the native installer after verification.
- Verifies the detached Ed25519 signature over `SHA256SUMS.txt`, then checks the downloaded installer against the exact versioned asset entry. The release workflow publishes the detached `manifest.sig` alongside the checksum file, both installers and the portable ZIP.
- Adds isolated local accounts and profile switching from the redesigned sign-in screen. Existing profiles retain their storage location.
- Reports valid Ed25519 integrity and missing local relay configuration accurately in Security Center.
- Adds server-owned Discord embed branding to the feedback relay and preserves sanitized media attachments.
- Points the Alpha migration banner to the new beta installers.

## Release verification

- Build with the configured release signing key. Confirm the GitHub Release contains all five assets and that checksums match.
- From an older updater-enabled build, enable Early Access and confirm the new beta is offered. Download it and verify the native installer starts. With Early Access disabled, the beta should be excluded.
