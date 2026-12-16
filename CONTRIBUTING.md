# Working on Velocity

Use a Windows 11 x64 development machine with stable Rust MSVC (tested with 1.100.1), Visual Studio 2022 C++ Build Tools, the Windows SDK including fxc, CMake, PowerShell 7 and NSIS 3 Unicode. Install cargo-audit for release review. Tailscale and a second test machine are needed for physical peer tests.

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo install cargo-audit --locked
cargo fmt --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo audit
cargo build --release --locked
./scripts/build-release.ps1 -AllowUnconfigured
```

Use a disposable Windows account or point RA_STUDIO_DATA_DIR at a fresh test directory. Do not test rollback on migrated data. The last command permits an offline build without a configured feedback destination. See [feedback setup](docs/FEEDBACK.md) for authorized local configuration. Set RA_AUDIT_DEPENDENCIES=1 to require audit during packaging. Never commit private endpoints, deployment keys, telemetry, QA profiles or target output.

## Review rules

1. Branch from the agreed base. Keep Electron Alpha in studio-ui, engine and go-core independent. Its historical build helper is scripts/build-alpha.ps1. The optional migration banner has its own integration guide.
2. Match rustfmt, keep UI updates on GPUI and move blocking I/O off its render path. Avoid new idle polling, permanent image caches and unnecessary secret copies. Test cancellation, authentication failures, Arabic/Hebrew direction where applicable and English layout. Document any unsafe boundary and its lifetime.
3. Run tests and measure idle private working set and normalized CPU after warm-up. Use tests/native-media.ps1 on an isolated desktop for call-screen and frame timings. Record display frequency, call state, build and sample length. A drawing benchmark alone cannot establish refresh rate.
4. Update [vendor notes](vendor/README.md) for path patches. Regenerate icons with scripts/velocity-icons.ps1 from the two master PNGs. Include regression tests and sanitized screenshots for visible changes.
5. Review git diff --cached, commit only related files and open a focused PR. Include risk, rollback, checks and media provenance. Do not upload binaries to Git history. Confirm your rights to submit under the project terms. Maintainer review is required for distribution.

Report vulnerabilities privately via [SECURITY.md](SECURITY.md).
