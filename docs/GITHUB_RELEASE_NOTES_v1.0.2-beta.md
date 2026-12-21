# R&A Studio Velocity v1.0.2-beta

- Check for signed updates in **Settings → About**. Enable **Early Access** there to receive pre-releases.
- Create and switch between encrypted local profiles from the sign-in screen.
- See clearer integrity and feedback-relay results in Security Center.

## Windows x64 downloads

- **Installer.exe** opens the guided native installer.
- **Setup.exe** opens the standard Windows setup.
- **Portable.zip** runs after extraction.

`SHA256SUMS.txt` lists the download hashes. The in-app updater verifies its detached Ed25519 signature in `manifest.sig` and checks the installer hash before launch. For builds that predate the updater, download an installer from this release.
