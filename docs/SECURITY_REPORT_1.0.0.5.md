# R&A Studio (v1.0.0.5, Rust + GPUI) — Security & Cryptography Remediation Plan for Codex

## Scope & Execution Rules for Codex
- **Target codebase:** `ra-studio` v1.0.0.5 (Rust 2024 + GPUI desktop app, Windows x64).
- **Goal:** Upgrade the application from its current state (6.2/10 — encrypted profile + WebRTC media, but plaintext workspace/vault and unauthenticated `ws://` P2P) to a **High-Assurance / Zero-Trust** cryptographic standard.
- **Strict workflow constraints:**
  - Work **strictly step-by-step**, implementing **one item at a time**.
  - Do **not** alter unrelated UI, GPUI layouts, themes, tray/overlay window behavior, or working features.
  - Preserve `zeroize` / `Zeroizing` discipline across all new secret buffers, keys, and derived subkeys.
  - Maintain backward-compatible migration paths for existing `profile.rastudio` and `localStorage.json` files where applicable.
  - After every change, verify all checks pass cleanly:
    - `cargo fmt --check`
    - `cargo check --locked` (or update `Cargo.lock` cleanly when adding crates)
    - `cargo clippy --locked --all-targets -- -D warnings`
    - `cargo test --locked`

---

## Current Audit Summary (Verified Findings)

### Already Strong (Preserve As-Is)
- **`src/auth.rs:156-220`**: Profile identity encrypted with `AES-256-GCM`, 96-bit OS CSPRNG nonces (`getrandom::fill`), username-bound AAD (`RA-STUDIO-VAULT-V2:<username>`), and atomic writes (`NamedTempFile` + `sync_all` + `persist`).
- **`src/auth.rs`, `src/account.rs:43-46`, `src/feedback/transport.rs`**: Consistent `zeroize` / `Zeroizing` scrubbing of keys, password inputs, DPAPI buffers before `LocalFree`, and `Identity::drop`.
- **`src/media/rtc.rs:88-126`**: WebRTC media uses standard `DTLS` + `SRTP` with strict `set_ip_filter` bound to the Tailscale IP.
- **`src/engine/files.rs:31-81, 254-298`**: Solid anti-path-traversal validation, Windows symlink/reparse-point rejection (`0x400`), reserved device name blocking, `canonicalize()` containment checks, and SHA-256 verification on incoming files.
- **`src/feedback/transport.rs:202-214`**: `reqwest` with `rustls-tls`, `https_only(true)`, `no_proxy()`, and `redirect::Policy::none()`.
- **`src/engine/network.rs:242`**: Constant-time UI token comparison (`subtle::ConstantTimeEq`).

### Gaps to Remediate (4 Priority Tiers)

---

## Tier 1 · Critical Fixes (Must Implement First)

### 1.1 Encrypt Local Workspace Storage, Code Vault, Sync Outbox & Snapshots at Rest
- **Files:** `src/storage.rs:203-282`, `src/engine/files.rs:150-165, 385-447`, `src/engine/mod.rs:719-729`, `src/auth.rs`
- **Problem:**
  - `localStorage.json` stores `ra_studio_code_vault_v1` (Code & Command Vault), `BOARD`, `TIMELINE`, and `NOTIFY` in **plaintext JSON**.
  - `.ra-studio-sync-outbox-v2.json` stores queued synced files as **unencrypted Base64**.
  - `.studio-snapshots/*.zip` archives are **unencrypted ZIP files**.
- **Required Fix:**
  1. Add `hkdf = "0.12"` (with existing `sha2`) to `Cargo.toml`.
  2. Derive domain-separated 256-bit subkeys from the active `Session` master key in `src/auth.rs` using `HKDF-SHA256`:
     - `info = b"RA-STUDIO/storage/v1"` for `localStorage` (`vault`, `board`, `timeline`, `prefs`)
     - `info = b"RA-STUDIO/outbox/v1"` for `.ra-studio-sync-outbox-v2.json`
     - `info = b"RA-STUDIO/snapshot/v1"` for `.studio-snapshots/*.zip.enc` (optional/configurable or default encrypted envelope)
  3. Encrypt `localStorage` on disk with `AES-256-GCM` (random 96-bit nonce per write, AAD binding file purpose + format version) using atomic writes.
     - Keep non-sensitive pre-login UI preferences (`ra_studio_language`, `ra_studio_theme_mode_v3`) readable before unlock if needed, or split them into a tiny unencrypted `ui_prefs.json` while encrypting all workspace/vault data in `workspace.vault.enc`.
     - Implement one-time migration from plaintext `localStorage.json` on first unlock, then securely remove the plaintext file.
  4. Encrypt `.ra-studio-sync-outbox-v2.json` with the derived outbox subkey (only load/write once unlocked; zeroize in memory on lock).
  5. Encrypt snapshot archives on creation (AEAD chunked or whole-file envelope) or provide authenticated encryption wrapper + decrypt helper for restore/export.
- **Tests:** Round-trip encrypt/decrypt, wrong-key rejection, tampered ciphertext/AAD rejection, and automatic migration from legacy plaintext `localStorage.json`.

### 1.2 Add Application-Layer E2EE & Cryptographic Peer Authentication to P2P Engine
- **Files:** `src/engine/mod.rs:509-545, 680`, `src/engine/network.rs:207-214, 318-370`, `src/auth.rs:81, 337`
- **Problem:**
  - Engine binds to `0.0.0.0:8765` (all network interfaces, not just Tailscale).
  - Peer connections use plaintext `ws://{ip}:{port}` (`src/engine/network.rs:326`) with no application-layer encryption or cryptographic peer authentication; trust relies solely on Tailscale IP matching (`self.known(&ip)`).
  - `Identity.identity_key_hex` (`src/auth.rs:81, 337`) is generated and stored in the encrypted profile, **but never used anywhere in the codebase**.
  - Locking the profile (`auth.lock()`) stops media but does **not** disconnect/stop active P2P file syncing.
- **Required Fix:**
  1. **Bind strictly to the Tailscale interface IP** (plus `127.0.0.1` only if loopback UI/tests require it), never `0.0.0.0`.
  2. **Implement authenticated E2EE transport** over the P2P WebSocket using the Noise Protocol (`snow` crate, e.g., `Noise_XX_25519_ChaChaPoly_SHA256` or `AESGCM`) or `x25519-dalek` + `ed25519-dalek` + `AES-256-GCM` with forward secrecy:
     - Derive the persistent peer static keypair from `Identity.identity_key_hex` (via HKDF domain separation, e.g., `b"RA-STUDIO/p2p-identity/v1"`).
     - Perform mutual cryptographic handshake on connect before accepting any `FILE_SYNC_EVENT`, `VAULT_SYNC`, `BOARD_SYNC`, `CHAT_MESSAGE`, or `WEBRTC_SIGNAL` frames.
     - Implement Trust-On-First-Use (TOFU) peer public-key pinning (stored inside the encrypted workspace storage) and expose peer fingerprint verification in the UI/status; reject connections if a known peer's public key changes unexpectedly.
     - Encrypt every P2P message frame after handshake (including WebRTC SDP/ICE signaling so DTLS fingerprints cannot be MITM'd).
  3. **Enforce lock state:** When `auth.lock()` is invoked, immediately disconnect active P2P peer sessions, clear derived subkeys from the engine, and pause folder sync until unlocked.
- **Tests:** Two-instance P2P handshake & encrypted message exchange, MITM/tampered frame rejection, pinned-key mismatch rejection, and sync halt on `auth.lock()`.

---

## Tier 2 · High-Priority Cryptographic Upgrades

### 2.1 Upgrade Password KDF from `scrypt (N=16384)` to `Argon2id` (RFC 9106)
- **Files:** `src/auth.rs:103-193`, `Cargo.toml`
- **Problem:**
  - New profiles use `scrypt` with `N=16384`, `r=8`, `p=1` (~16 MiB RAM), which is below 2026 high-assurance recommendations against GPU/ASIC offline brute-force.
  - `derive()` caps `N` at `32768` and memory at 64 MiB.
  - Legacy `PBKDF2-HMAC-SHA512` allows down to `100,000` iterations (below OWASP's `210,000+` baseline), and `RA-STUDIO-VAULT-V1` allows empty AAD.
- **Required Fix:**
  1. Add `argon2 = "0.5"` to `Cargo.toml`.
  2. Introduce `RA-STUDIO-VAULT-V3` using **Argon2id** with strong parameters:
     - Memory: `65536 KiB` (64 MiB) or `131072 KiB` (128 MiB)
     - Iterations (`t_cost`): `3`
     - Parallelism (`p_cost`): `1` (or `4` capped safely)
     - Output: 32 bytes, 32-byte random salt from `getrandom::fill`.
  3. On successful login with legacy `V1` / `V2` (`scrypt` or `PBKDF2`), **automatically re-encrypt and re-seal** `profile.rastudio` to `V3` (`Argon2id` + mandatory non-empty AAD) and refresh `session.dpapi` if enabled.
  4. Keep strict upper bounds in `derive()` to prevent DoS via malicious imported `.rastudio` files (e.g., max 256 MiB RAM, max 10 iterations for Argon2id).
- **Tests:** Register/login/change-password with Argon2id V3, automatic upgrade from V2/PBKDF2 fixture to V3, and rejection of out-of-bounds KDF parameters.

---

## Tier 3 · Medium Hardening Improvements

### 3.1 Eliminate Modulo Bias in Password Generator
- **File:** `src/live.rs:215-226`
- **Problem:** `chars[*x as usize % chars.len()]` with `chars.len() == 67` introduces modulo bias (`256 % 67 = 55`), making the first 55 characters ~33% more likely than the last 12.
- **Required Fix:** Replace modulo indexing with **Rejection Sampling**:
  - Compute `limit = (256 / chars.len()) * chars.len()` (`= 201` for 67 chars).
  - Draw random bytes via `getrandom::fill`, discard bytes `>= limit`, and map `chars[byte as usize % chars.len()]` until `n` unbiased characters are collected.
  - Zeroize temporary byte buffers on drop.
- **Tests:** Verify exact length bounds (12–64), valid alphabet membership, and uniform distribution sanity check.

### 3.2 Harden Windows DPAPI Session Storage & File ACLs
- **File:** `src/auth.rs:38-76, 282-285`
- **Problem:** `CryptProtectData` / `CryptUnprotectData` passes `pOptionalEntropy = null()`, and `security/` files inherit default directory ACLs.
- **Required Fix:**
  - Pass a fixed application-specific `CRYPT_INTEGER_BLOB` as `pOptionalEntropy` (e.g., `b"RA-Studio/dpapi-session/v2"`) with fallback read for existing `null()` tokens during migration.
  - Set restrictive Windows ACLs on the `security/` directory (current user SID full control only, removing inherited broad access) when creating it.

### 3.3 Move Feedback Delivery Behind a Server-Side Proxy (Remove Embedded Webhook)
- **Files:** `src/feedback/secret.rs`, `src/feedback/transport.rs`, `build.rs`
- **Problem:** `feedback.bin` embeds `[32-byte AES key || 12-byte nonce || ciphertext]` inside the binary — this is obfuscation, not secrecy; anyone with `RA-Studio.exe` can extract the Discord webhook URL and abuse it.
- **Required Fix:**
  - Replace direct Discord webhook submission with a lightweight HTTPS proxy endpoint (e.g., Cloudflare Worker) that holds the real Discord webhook server-side, enforces rate limits, validates payload schema/size, and strips sensitive metadata.
  - Keep `rustls-tls`, `https_only(true)`, `no_proxy()`, and `redirect::Policy::none()` in `src/feedback/transport.rs`.

---

## Tier 4 · Bonus Additions & Supply-Chain Hardening

### 4.1 Restrict `TAILSCALE_BIN` Override to Debug/Test Builds
- **File:** `src/engine/network.rs:77, 116-143`
- **Problem:** In release builds, setting the `TAILSCALE_BIN` environment variable causes the app to spawn an arbitrary external executable instead of using the protected Windows Tailscale named pipe (`\\.\pipe\ProtectedPrefix\Administrators\Tailscale\tailscaled`).
- **Required Fix:** Gate the `TAILSCALE_BIN` CLI fallback behind `#[cfg(any(debug_assertions, test))]` so production release binaries strictly use the protected local service named pipe.

### 4.2 Add Authenticode Code Signing to Release Packaging
- **File:** `installer/package.ps1`
- **Problem:** `RA-Studio.exe` and the NSIS installer (`RA-Studio-1.0.0.5-x64.exe`) are unsigned.
- **Required Fix:** Add optional/CI `signtool.exe` signing steps (SHA-256 + RFC 3161 timestamp server) for both `target/release/ra-studio.exe` and the generated NSIS installer before computing `SHA256SUMS.txt`.

### 4.3 Add Automated Dependency Security Audits to Build Pipeline
- **File:** `installer/package.ps1`
- **Required Fix:** Add `cargo audit` (and optionally `cargo deny check advisories`) to the release verification pipeline to catch vulnerable Rust/C/C++ crates (`webrtc`, `openh264`, `opus`, `reqwest`, `axum`) before packaging.
