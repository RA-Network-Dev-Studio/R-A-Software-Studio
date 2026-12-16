# R&A Software Studio · Logic specification

Version 1.0.0-alpha.3 · Static analysis of R-A-Software-Studio-main (3).zip

## How to use this specification

Start with the process map and message tables. Use [Data contracts](#data-contracts) for field types, [File, IPC and timer call sites](#file-ipc-and-timer-call-sites) for side effects, and [Operation index](#operation-index) for each handler's ordered conditions, exact expressions, defaults and errors. Find a component by its file path and match the line numbers to [DESIGN_TOKENS.md](DESIGN_TOKENS.md). The final sections identify existing tests and release configuration. Source behavior takes precedence over descriptions in README and PROTOCOL. No running network, devices, profile or installation were used for verification.

**The production sync service is TypeScript.** Electron starts two processes. The renderer authenticates to the Node engine on 8765. Go on 8766 provides independent diagnostics, optional Tailscale monitoring and file metadata events. The supplied renderer fetches Go health. There is no active consumer of Go /ws in the submitted application. Porting Go alone would omit peer sessions, data transfer, acknowledgments, conflict detection, snapshots and collaboration.

Conventions throughout are Unix epoch milliseconds unless otherwise specified, JavaScript UTF-16 string lengths, JSON objects with omitted undefined properties, null where explicit, and native paths except where the protocol requires forward slashes. Serialized size limits based on JSON.stringify count characters. File size limits count bytes. IDs, timestamps and random values vary per run.

## Lifecycle and background work

1. On Windows set the desktop app ID to com.rastudio.desktop. Generate a fresh 32-byte random hex engine token. On ready, schedule Go after 1000 ms, launch Node immediately, register IPC, open Studio, initialize tray and display capture, and construct the notification manager. Its window is lazy. Activation reopens or shows Studio. Normal close hides the window and leaves engine, tray and renderer running.
2. Packaged paths are resources/engine/ra-studio-engine.exe and resources/go-core/ra-core.exe. Development checks engine/dist/index.js before src/index.ts with tsx, and go-core/bin/ra-core.exe. See sidecar.ts for platform-specific commands and missing-file exits. Child streams are prefixed on the parent console. Go receives RA_CORE_TAILSCALE_POLL=off. A missing or exited Go binary leaves diagnostics unavailable and is not automatically retried.
3. Node boot constructs discovery, sync, snapshot and hub, begins loading the outbox, discovery and monitoring, then listens. UI admission can precede first discovery. Inbound peer sockets pause until it settles. Emit RA_STUDIO_ENGINE_READY on stdout after start. Fatal startup exits 1. SIGINT/SIGTERM stop watching and hub once, close UI sockets with 1001, allow 750 ms before force closing and exit 0.
4. Electron detects split readiness markers, allows 12 seconds to start, checks loopback HTTP every 15 seconds with a 1500 ms timeout, and kills the current engine on startup failure or two consecutive unsuccessful checks. HTTP 200 resets the counter. Retry after 1, 2 and 4 seconds. A run ready for at least 60 seconds resets the retry budget on close. Stop clears pending timers and supervision, signals both children concurrently and escalates after 1800 ms. Quit destroys auxiliary windows, waits for stop and exits. Restart also calls relaunch.
5. Renderer connects to ws://127.0.0.1:8765?role=ui, requests the token and sends UI_AUTH first. Wait for ENGINE_HELLO before ordinary sends. On hello request peers, hydrate reported state, reset retries and restore last confirmed folder only if the engine reports none. Reapply differing preferred poll interval. On close clear readiness, active peer, self, peers, popout and displayed folder. Fast retry delays are 150, 350, 750 and 1500 ms then 3000 ms. Discard stale sockets. sendRaw overwrites timestamp and silently drops while unavailable. Engine launch port overrides do not change the renderer URL or fixed diagnostics URL.
6. Authentication gates the visual shell. The studio hook is initialized before auth loading and locked returns. Locking the profile does not itself terminate sidecars or erase board, timeline or snippet storage. The hook's connection effect depends on recovery and sendRaw. Values captured when connecting, including displayName for inbound snapshot history, may differ from a later profile name.

## Go service

### Transport and commands

Use RA_CORE_ADDR, else 127.0.0.1 plus RA_CORE_PORT or 8766. Split host and port and require a parsed loopback IP. Hostnames including localhost fail this check. Invalid bind or unexpected server failure is fatal. HTTP header timeout 5 s. Interrupt or SIGTERM cancels polling, allows a 2 s server shutdown and closes watcher.

GET /health returns JSON with no-store and nosniff. Other methods get 405. HealthPayload fields are service="ra-core", version="1.0.0-alpha.3", uptimeSeconds truncated, memoryAllocMB and memorySysMB divided by 1048576, goroutines, watchedFolder (empty when stopped), tailscaleReady, peerCount and connectedClients. Zero snapshot values are normal when polling is off.

Upgrade /ws with 4096-byte read and 8192-byte write buffers. Trim and lowercase Origin. Allow absent/empty, null, file://, http://127.0.0.1:5173 and http://localhost:5173. Read limit 65536 bytes, deadline 60 s renewed by WebSocket pong. Control ping every 25 s. Serialize writes per connection, timeout 2 s. Snapshot client list before broadcasting a marshaled text frame. Drop failed clients. Ignore invalid JSON, unsupported command types and invalid optional values. No initial state replay. Commands affect one shared watcher and monitor across clients.

|Inbound JSON type and extra fields|Result|
|---|---|
|PING|Direct PONG with timestamp and payload null. Independent of socket control pings.|
|WATCH_FOLDER, path string|Empty does nothing. Otherwise replace watch. On returned failure broadcast ERROR with payload {scope:"watcher",error:string}. Success has no acknowledgment.|
|UNWATCH_FOLDER|Stop and clear root and pending timers.|
|POLL_TAILSCALE|Asynchronous immediate poll even if automatic polling is off. A matching signature is silent.|
|SET_POLL_INTERVAL, intervalMs integer|Accept inclusive 2000–60000. Current wait continues. Does not start a disabled loop.|

All Go events have {type,timestamp,payload}. FILE_EVENT carries FileChangeEvent with its own timestamp. TAILSCALE_STATE carries TailscaleSnapshot. See JSON tags below.

### Go file events

Stop old watcher first. Clean path without requiring absolute form. Walk directories, register root and descendants, skip nested .git, node_modules, dist, dist-release, dist-electron, release, build, .ra-snapshots, .next and target. Ignore per-entry walk/add errors and watcher error events. A missing path may therefore appear watched. Close new watcher on a returned walk failure. Existing files produce no initial events.

Derive relative slash path. Drop failed paths, any prefix of two dots, or any ignored segment. Create wins and becomes add, or addDir with one extra watch if stat finds a directory. Remove and rename become unlink even for directories. Write becomes change. Ignore remaining events. Last event per path wins after 120 ms. For add/change open and stat, stream SHA-256 with 32 KiB buffer and lowercase hex digest. Failed open/stat or directory yields size 0 and no sha256. Copy failure retains size only. Directory creation and deletion also omit hash and report 0. No content transfer. Stop closes channel and watcher, stops outstanding timers and empties root.

### Go discovery

Unless RA_CORE_TAILSCALE_POLL equals off, poll immediately and wait 4 s after each scan by default. Run tailscale status --json under a 3 s context with hidden Windows console. Start with connected=false, backendState=Stopped, peers=[], checkedAt=now. On invalid output keep defaults. For Self use first IP or empty, copy ID/host/DNS/OS/online, force active=true. Connected requires Running and nonempty self IP. Include only online peers with at least one IP, taking the first and copying Active. Always replace latest. Broadcast only on change to serialized connected, backend state, count or ordered peers. Self-only and checkedAt changes do not trigger. Map iteration can reorder peers.

## Node engine and peer protocol

HTTP binds 0.0.0.0 on Number(ENGINE_PORT or 8765). Ordinary requests from loopback get 200 JSON {service:"ra-studio-engine",version,port,status:"ok"} with no-store and nosniff, other addresses 404. Server WebSocket payload cap 21 MiB. Normalize IPv4-mapped prefix, brackets and whitespace. UI requires loopback and role=ui, then {type:"UI_AUTH",token} within 5000 ms. Compare nonempty equal-length UTF-8 token against ENGINE_LOCAL_TOKEN with timing-safe equality. Rejection closes 1008. UI gets ENGINE_HELLO with version, port, self, watchedFolder, connectedPeer, pollIntervalMs and timestamp.

Discovery uses TAILSCALE_BIN first, platform candidates then PATH. Run status --json, timeout 5500 ms, max buffer 4 MiB. Concurrent scans share one promise. Default interval 10000 ms, rounded and clamped 5000–60000. Select first IPv4-looking address. Strip final DNS dot, prefer host then DNS prefix, reject self IP, missing addresses and placeholder hosts. Filter online, deduplicate by IP and case-insensitive host, sort by host. First successful scan establishes baseline. Later new online IPs emit PEER_ONLINE_EVENT unless already connected. Each success publishes peers. Failure retains cached values and returns error. Renderer filters again and reports Tailscale connected only with online self and IP.

Peer admission requires role=peer and cached online source IP. A supplied nonempty ip must agree. Trust discovery for host, prefer claimed displayName for presentation. Outbound URL uses the same port and encoded host, displayName and ip. Handshake timeout 6000 ms. Only one attached peer. Replacement closes old socket with 1000. Only the current socket's close clears status. Distinguish requested connection alerts in App from actual PEER_STATUS confirmation.

### Message matrix

After authentication require a JSON object, string type and finite numeric timestamp. Per socket allow 120 parsed frames in a 1000 ms window, close 1008 on excess. Malformed UI JSON gives ENGINE_ERROR with "Malformed JSON payload received from UI." Other invalid UI frames give "Invalid or rate-limited message." Invalid peer frames are logged and dropped. A bounded string may be empty unless otherwise specified. Fields below supplement type and timestamp. For full optionality see EngineMessage and isAllowedMessage.

|Type and input|Route and effect|
|---|---|
|ENGINE_CONFIG, optional finite pollIntervalMs 5000–60000|UI updates discovery if given. No direct acknowledgment.|
|PING / PONG|PING returns PONG to requesting UI or active peer. PONG has no further action.|
|PEER_LIST_REQUEST|Scan and broadcast PEER_LIST_RESPONSE {self,peers,error?}. A successful scan can also trigger the discovery broadcast.|
|CONNECT_PEER, peerIp ≤64, peerHostName? ≤255, localDisplayName? ≤80|Unknown IP → error status. Otherwise disconnect previous, emit connecting then connected or error. PEER_STATUS includes status, peer or null, optional reason.|
|DISCONNECT_PEER|Close attached session and broadcast disconnected with reason when applicable.|
|WATCH_FOLDER, folderPath length 1–4096|Wait for outbox load. On success resume workspace and broadcast WATCH_STATUS {active:true,folderPath}. Failure gives false, null and error.|
|UNWATCH_FOLDER|Stop watcher, broadcast inactive with null folder. No dedicated stop button in the current Studio hook.|
|SNAPSHOT_CREATE|Broadcast SNAPSHOT_RESULT {success,fileName?,filePath?,sizeBytes?,error?}. No folder returns "No repository folder is currently selected for sync."|
|BOARD_SYNC|upsert, delete or full-sync. Optional cardId ≤128, card serialized ≤50000, cards array ≤200 and serialized ≤2000000, senderHost ≤255. Full-sync replaces renderer array.|
|VAULT_SYNC|upsert or delete. Optional snippetId ≤128, senderHost ≤255, snippet non-null object with id ≤128 and serialized length ≤100000.|
|CHAT_MESSAGE|id ≤128, sender ≤80, text ≤10000, codeSnippet? ≤20000, language? ≤64.|
|WEBRTC_SIGNAL|offer, answer, ice-candidate or hangup. mediaKind voice or screen. Optional senderHost ≤255, sdp object ≤100000 serialized, candidate object ≤10000. Voice alone permits boolean cameraSupported and cameraId matching hexadecimal 8-4-4-4-12.|
|FILE_SYNC_EVENT|Engine-produced or peer input. Actions add/change/unlink/addDir/unlinkDir. relativePath ≤4096, originHost ≤255, optional contentBase64 ≤20971520 characters and hash 64 hex. Application has stricter checks below.|
|SYNC_READY / SYNC_ACK|Peer readiness replays scoped events. ACK has syncId ≤128 and commits a matching pending event only.|
|SYNC_CONFLICT_EVENT|relativePath ≤4096, localHash and remoteHash ≤64 each, originHost ≤255, numeric detectedAt. Broadcast locally and to peer on conflict. Peer reports reach local UI.|

UI board, snippet, chat and media messages relay to the open peer and other UI sockets excluding sender. Peer copies fan out to all UI clients. They have no disk outbox or delivery receipt. The file transfer path is separate. Validation and dispatch differ. A message accepted by validation but missing a role-specific handler does nothing. The renderer does not automatically reconcile all board or snippet history when a peer joins.

## File synchronization and snapshots

### Watch and send

Resolve and stat requested folder before stopping the old watch. Invalid selection can emit inactive while the prior engine watch remains. Stop increments generation, closes chokidar and clears root, known and synchronized hashes and suppression deadlines. Watch persistently with ignoreInitial=true, followSymlinks=false and 160 ms write stability sampled every 50 ms. Ignore path segments .git, node_modules, dist, .next, .studio-snapshots, .DS_Store and Thumbs.db. No initial tree copy. Serialize operations sharing path prefixes. Reject empty or two-dot-prefixed local relative paths. Suppression expires when now exceeds the recorded time plus 2500 ms. It can suppress a rapid real edit too.

For local add/change lstat regular nonsymlink files up to 15 MiB. Read bytes, SHA-256, skip identical known digest, update known map and emit full base64 plus hash. Unlink drops known hash. Directory and removal events carry metadata. Assign random UUID syncId and outbound direction. UI feed excludes contentBase64. Local activity appears even without a peer binding.

### Durable queue

Home file .ra-studio-sync-outbox-v2.json contains {workspaces:[[absolutePath,peerId],…],events:[{workspace,peerId,message},…]}. It contains actual pending file contents in JSON. Load once, skip malformed entries, ignore ENOENT and warn on other failures. Store bindings by workspace and pending messages by syncId. A workspace without prior peer binding does not queue changes. With a binding, enqueue even offline. Serialize writes through a promise chain, create parent, exclusive random sibling temp mode 0600, rename, remove failed temp and log. Caught write failure can still allow sending.

On peer attach or folder selection with both present, remember current peer ID, send SYNC_READY and replay matching events. Replay also occurs on peer readiness. Require same current open socket, workspace and peer ID for replay and ACK. Repeats are possible. ACK commits hash only if still known equal, or forgets synchronized hash on acknowledged unlink if still absent, then removes entry and persists. No periodic retry timer. Hash baselines are memory-only.

### Receive and settle

1. Capture watch generation before waiting for path locks. Reject stale generation, missing root, invalid action, ignored path or unsafe target. Enforce 1024-character application limit, no NUL, native absolute path, drive prefix, UNC, empty, dot or parent segment. Normalize separators for traversal. Resolve real root, lstat existing components, reject links, require resolved descendant. Missing components may be created.
2. Add/change requires canonical padded base64, decode/re-encode equality, ≤15 MiB decoded, matching SHA-256 and existing target absent or regular and within size. Hash current disk bytes. If equal to incoming, refresh both maps and succeed. Otherwise compare disk to last synchronized hash, with absent and unknown represented by null. If different, emit conflict, preserve disk, return false without ACK. A preexisting different file with no baseline therefore conflicts.
3. Suppress, create parents, revalidate generation, target and parent real path. Write exclusive 0600 temporary sibling with PID and random suffix, recheck target, rename into place and clean temp in finally. Update both hashes. Failure returns false.
4. Unlink clears both hashes and force removes file. addDir recursively creates. unlinkDir recursively force removes. These suppress the target and check generation but bypass the content conflict comparison. Successful apply broadcasts inbound event and returns ACK when syncId is truthy. Failed apply does neither.

### ZIP archive

Require directory, create .studio-snapshots beneath it. Filename is sanitized basename (replace each character outside ASCII alphanumeric, underscore and hyphen with underscore, first 32, fallback repo), then -snapshot-YYYYMMDD-HHmmss-UUID.zip in local time. Use unique .pending- staging directory and exclusive output. ZIP level 6, include dotfiles, case-insensitive glob on Windows, exclude ignored directories above plus .git files and both OS metadata files. Treat archive warnings as errors. Await pipeline and finalization, rename to final and return archive byte pointer. Recursively clean staging even after failure. No restore, pruning or ZIP deletion operation. Timeline removal from memory does not remove archives.

## Electron IPC and local identity

Studio preload exposes window.studioBridge. Invokes return promises, sends are one-way and listeners return unsubscribe functions. Require the sender's main frame and matching development origin or file URL with basename index.html, tray.html or notification.html. Reject untrusted invokes with "IPC request rejected: untrusted renderer frame." Prevent untrusted sends. Main window denies new windows and limits navigation. These checks are separate from local identity state.

|Channel|Request → response or effect|
|---|---|
|app:get-version / engine:get-token|No arguments → display version / per-launch token string.|
|system:clear-cache|Clear default session HTTP cache → {cleared:true,timestamp}. Application state remains.|
|dialog:select-folder|First selected directory or null on cancel.|
|dialog:select-image|Single png/jpg/jpeg/webp → {dataUrl} using PNG, WebP or fallback JPEG MIME. Above 2621440 bytes → {error:"IMAGE_TOO_LARGE"}. Cancel → {canceled:true}. Browser fallback uses file input and FileReader.|
|shell:show-in-folder|Nonblank path string → reveal and true. Invalid → false. The boolean reports dispatch.|
|screen:get-sources|Screen and window sources with 400 × 225 requested thumbnails → array {id,name,thumbnailDataUrl}. Default display-media handler offers first video source or empty object on error/empty list.|
|window:minimize / window:maximize / window:close|Minimize, toggle maximization or hide Studio.|
|window:open-studio / app:quit|Hide tray then create or show and focus Studio / enter quit lifecycle.|
|tray:sync-state → tray:state-updated|Forward TraySyncPayload on changes. Tray uses default state until received.|
|tray:shown|Send current timestamp on show for animation. Both mouse buttons toggle. Blur hides unless developer tools are open.|
|tray:action → studio:tray-action|open-studio hides popover and shows/focuses main. restart and quit handled in main. Forward remaining actions to live Studio. Renderer handles toggle-mic and create-snapshot.|
|notify:push → notify:show|Queue DesktopNotificationPayload until overlay ready. Cancel pending hide/destruction. Reposition and show inactive, always on top. Drain FIFO.|
|notify:empty|Hide after 320 ms then destroy after 8000 ms idle.|
|auth:status|No args → {hasVault,savedUsername,keepSignedInAvailable,autoUnlocked,identity}. Null identity if locked or absent.|
|auth:register|{username,password,keepSignedIn} → {success:true,identity} or {success:false,error}.|
|auth:login|{password,keepSignedIn} → same plus optional retryAfterSec on failure.|
|auth:lock|Clear active identity and key, remove saved session, resolve void.|
|auth:update-profile|{username?,avatarDataUrl?,bannerDataUrl?} → success with identity or error. Explicit null clears an image.|
|auth:change-password|{currentPassword,newPassword} → {success,error?}.|
|auth:delete-profile|{currentPassword} → {success,error?}.|
|auth:export|Save dialog default ra-studio-profile.rastudio. Copy encrypted file → {success,error?}.|
|auth:import|{password} and open .rastudio dialog → {success,username?,backupPath?,error?}. Both dialogs can return {success:false,canceled:true}.|

### Vault compatibility

Electron userData/security/profile.rastudio plus optional session.dpapi. No application SQL database or cloud login appears in the archive. Code Vault snippets are separate plain browser data.

- Accept RA-STUDIO-VAULT-V1 or RA-STUDIO-VAULT-V2, AES-256-GCM. See authVault.ts contract below. Require username length 2–32, IV 24 hex characters, tag 32, salt 64, even ciphertext hex up to 20971520 characters. scrypt N is 16384 or 32768, integer r 1–16, p 1–4. Legacy PBKDF2 uses SHA-512 and integer 100000–1000000 iterations. Both derive 32 bytes. V2 authenticates UTF-8 format, colon and username as additional data. V1 omits this. Plaintext is UTF-8 JSON. Fresh random 12-byte IV per encryption.
- Register trims username, allows Unicode letters and numbers, underscore, dot, space and hyphen, else INVALID_USERNAME. Password length 12–1024 inclusive, else PASSWORD_TOO_SHORT even if too long. Generate independent random 32-byte salt and identityKeyHex source, createdAt now, images null. Write V2 scrypt N=16384 r=8 p=1 maxmem=64 MiB. Directory 0700. Pretty JSON to exclusive random 0600 temp then rename. Registration itself has no existing-file guard.
- Persist key hex through Electron safeStorage when requested and available, using another exclusive temp and rename. Opt-out clears session. Status treats unreadable, malformed or invalid vault as absent. Prefer active identity, then try saved 32-byte key. A recovered key failing vault authentication clears saved session. Availability reflects safeStorage.
- Login checks in-memory cooldown before reading vault. Missing gives NO_VAULT. First bad password → INVALID_PASSWORD. Failure n ≥2 gives RATE_LIMITED with delay min(30, 2^(n−2)) seconds, rounding remaining seconds up on premature retries. Success resets counters, updates session choice and active key. Other password checks do not use this login counter.
- Profile edit needs active identity and key or SESSION_LOCKED. Preserve omitted fields. Rename checks trimmed minimum two (USERNAME_TOO_SHORT) without full registration guard. Re-encrypt as V2 with existing KDF and active key, update updatedAt, directly overwrite JSON. Too-long username can fail later validation. Password change checks new length then verifies old password, rotates salt and key, rewrites V2 and updates existing saved session. Delete requires valid current password, clears session, force removes profile and resets active state and lockout. Backups and unrelated local data remain.
- Import UI calls window.prompt before file picker. Null cancels, empty or >1024 yields PASSWORD_REQUIRED. Native prompt availability is unverified. Parse, validate and authenticate. Require matching username, 64-hex identity key and finite creation time. Decryption/identity failure → PROFILE_DECRYPTION_FAILED. Stage exclusive random .import.tmp, re-read and validate. Back up existing file to .backup- plus ISO date with colons and periods replaced by hyphens, move original to .pre-import.tmp, promote stage then remove prior temp. On swap failure remove stage, restore prior file or copy backup if needed. Invalid input and caught I/O failures → INVALID_PROFILE_FILE. Success clears active session, keeps backup and refreshes status.

## Renderer state and features

|localStorage key|Value and fallback|
|---|---|
|ra_studio_language|he default or en. Set document lang and direction. English fallback for missing translation.|
|ra_studio_theme_mode_v3|dark default, cycle light, system, dark. Follow OS media changes in system.|
|ra_studio_board_cards_v2|BoardCard JSON array.|
|ra_studio_code_vault_v1|VaultSnippet JSON array.|
|ra_studio_snapshot_timeline_v1|Snapshot history array. Latest 50 on insert.|
|ra_studio_onboarding_done_v2|Truthy marker skips automatic tour. Finish stores "1".|
|ra_studio_show_floating_call_bar_v1|Absent or read failure → true. Otherwise "1" enables, "0" disables.|
|ra_studio_notif_settings_v1|Merge parsed object over {position:"bottom-right",soundPreset:"cyber-chime",accentColor:"cyan"}. Parse failure uses defaults.|

Arrays load empty on missing, invalid or non-array data. Element types assumed. Persist on change, tolerate write failures. No per-user or per-folder key prefix. Chat, activity, conflicts, diagnostics, poll preference, selected folder recovery and resource toggle are in memory.

### Interaction rules

- Start at Workspace, expanded navigation, General settings. Keep eight views mounted while authenticated. Ctrl/Cmd+K or search click expands and schedules focus after 40 ms. Search snapshot, mic, language, theme, lock, general/security/network/performance settings, cards and distinct recent paths. Trim and lowercase substring match label, sublabel or group. Empty shows first seven, otherwise up to nine. Query resets index, arrows wrap, Enter selects, Escape clears and collapses, outside click closes. Card and file hits navigate to their view. CommandSearchModal is separate and unused.
- After identity appears without completion marker, wait 350 ms. Missions record any card upsert, move to in_progress and opening search. First two select Workspace. Highlight target, play preset at completion and advance after 1050 ms. Skip/finish stores completion. General can replay.
- Workspace note or code, column todo/in_progress/done. Require trimmed title. Trim body, use ts for code, current username, updatedAt now. Reuse edited ID or generate prefix, time and four random base-36 characters. Clear fields on submit. Drag text/plain ID to change column and timestamp. Upsert replaces in place or prepends, delete filters by ID. Send BOARD_SYNC. Copy feedback 1500 ms. Chat auto-scrolls on next animation frame while open. Ignore blank input. Append before send, optional nonblank code snippet, default language ts. Keep last 80 messages. No history fetch or deduplication.
- Code Vault filters by all/code/command/template and lowercase title, content or language. Defaults command and powershell. Choose ts/js/bash/powershell/json/sql/css/python. Require trimmed title and content, create vault ID and author/time, clear and close. Copy content for 1500 ms feedback. Upsert/delete locally and relay. Stored code is never executed.
- Live Sync opens directory picker, watches selection and requests snapshots. Latest 50 activities newest first, fallback peer origin and inbound direction. Keep 50 conflicts separately. Latest detectedAt triggers preservation alert once. Peer discovery can show both a connect popout and desktop alert.
- Timeline passes trimmed note via one pending ref and sends snapshot command without note. Concurrent requests may overwrite that slot. Success with filename consumes note and prepends author, time, name, path and size. Failure still updates last result. Alert once per timestamp. Filter filename, note and author using current locale. Edit notes locally, reveal ZIP via shell. Nonpositive size shows dash, below 1024 bytes show B, below one MiB one decimal KB, otherwise two decimals MB.
- Developer utilities parse JSON and stringify compact or two-space indented, displaying errors. Generate 12–64 characters, default 24, using cryptographic random bytes mapped modulo the charset in generateSecureString, or lowercase hex truncated to length. Base64 encodes UTF-8 and decodes trimmed atob bytes with TextDecoder. Nonblank finite Unix input uses seconds below absolute 10^12, otherwise milliseconds. Reject invalid dates and show local he-IL/en-US and derived formats. Copy feedback 1400 ms.
- Settings includes identity/appearance, notification preview and test, network status and discovery information, performance intervals 5000/10000/20000 and lowResourceMode default true. No engine tuning beyond interval is wired to this toggle. About shows product metadata. Password form checks confirmation. See control events for inline feedback.
- Diagnostics requests http://127.0.0.1:8766/health while active and visible, on visibility change, every 6000 ms and manually. Abort after 1400 ms and clean pending requests on deactivation. Keep 100 newest diagnostic logs and allow clearing. Cache feedback lasts 3200 ms even when bridge call fails.
- Overlay and browser fallback retain at most three items. Desktop lifetime defaults 4800 ms, fallback 4500 ms. Explicit dismiss removes by ID. Presets tactile-pulse, cyber-chime, minimal-soft and mute use a shared Web Audio context. See sound.ts for oscillator shapes, amplitudes, frequency ramps and envelope timing. Tray snapshot pulse lasts 1200 ms.

### Voice, screen and camera

Use current connected peer IP as media key while engine is online. Voice and screen reuse a connection with empty ICE server list. Send candidates with connection's initial mediaKind and self display name. Incoming tracks need a stream. Audio uses an autoplay element, video becomes remote screen until ended. Set remote description for offer, create and set answer and send, or apply received answer/candidate. Capture and signaling failures are logged. Peer loss/change invalidates generation, stops tracks and clears connection and camera state. Late capture results stop their tracks.

Voice requests audio with echo cancellation, noise suppression and automatic gain control, video false. Send offer with cameraSupported=true. Track local call time each second. Speaking monitor uses FFT 256, mean byte frequency >14 every 150 ms on live enabled track. Mic mute toggles track and speaking indication. Deafen mutes playback and remembers previous mic state before forcing mute. Undeafen restores it. Explicit unmute also clears deafen. Voice hangup stops local audio, camera and monitor, resets timer, mute and deafen and detaches remote audio. Screen has separate hangup and cleanup.

Screen button requires local voice. Active sharing stops on repeat. Desktop picker lists sources or uses browser display capture without bridge. Selected desktop source uses mandatory ID, maximum 1920 × 1080 at 30 fps. Browser fallback requests ideal/max 30 fps. Replace existing video sender or add track and renegotiate. Track end stops sharing. Prefer incoming stream over local preview. Floating call controls appear only during local voice outside communications when enabled.

Camera signaling uses voice frames with cameraId. Require matching peer capability and local or remote voice. Separate incoming and outgoing CameraLink connections. One pending capture, no audio, user-facing preferred, ideal/max 1280 × 720 and 24 fps. Random UUID per outgoing session, bitrate cap 1500000 and max 24 fps. Queue up to 64 candidates per direction until description announced or installed. Connection and disconnection timeout 15000 ms. Ignore stale IDs and duplicate offers for a known link. Answer targets outgoing only. Hangup closes matching link. Reset on loss of eligibility.

## Windows setup and release

Native NSIS and custom portable installer are separate release paths. Release script packages engine, Go and Studio, produces x64 NSIS and win-unpacked, archives payload.zip, builds wizard and packages portable executable. See build-release.mjs operations and final builder manifests. NSIS is per-user with directory choice, shortcuts, license, launch after finish and retained app data.

|Installer channel|Contract|
|---|---|
|installer:default-dir|Return LOCALAPPDATA/RA-Studio or home/AppData/Local/RA-Studio.|
|installer:browse-dir|Current path → selected folder or null.|
|installer:check-tailscale|Check known binary locations then PATH. Version timeout 4 s, status JSON 5 s. Return installation, running state, optional version, IPv4, host and detail. Missing and installed-but-stopped are distinct. Welcome allows continuation.|
|installer:open-tailscale-url|Open https://tailscale.com/download/windows externally.|
|installer:start|Require trusted installer main frame, absolute non-root targetDir and booleans createDesktopShortcut and launchOnStartup, both initially true. Invalid options return failed result with empty target. Concurrent start returns failure for selected target. Block closing while installing.|
|installer:progress|Main sends {percent,stage,logLine} to live sender. Keep previous 100 lines plus newest.|
|installer:launch-and-quit|Trusted idle installer only, use remembered executable from successful install. Return false if missing or launch fails. On success quit and return true.|
|installer:minimize / installer:close|Minimize or quit.|

Resolve target, create directory at 4%, read bundled payload.zip at 10%. Require root RA-Studio.exe. Strip leading separators, resolve entries and require target or descendant. Make directories and write file bytes, recording relative paths and total bytes. At zero-based index divisible by six or last emit rounded 12 + 66 × (index+1)/count. At 82 create Start Menu/Programs/RA-Studio/R&A Studio.lnk under roaming Microsoft/Windows. At 87 optionally create home/Desktop shortcut. At 91 update current-user Run value TailStudio. At 95 generate uninstaller and register current-user Uninstall/RA-Studio metadata. At 100 return InstallResult or failure with error. Partial extraction has no general rollback.

Uninstaller writes UTF-8 BOM uninstall-ra-studio.ps1 plus uninstall-ra-studio.cmd. Embedded installed-file list limits removal. Reject redirected path components, delete listed ordinary files and attempt deepest-first empty parent removal without recursively clearing destination. Remove recorded shortcuts, startup value and uninstall key. Script removes itself on success, launcher then self-deletes. On failure report incomplete removal and retain launcher for retry.

## Parity checks

- Start with no Tailscale, absent Go, delayed discovery and delayed engine marker. Verify UI readiness, cached peer fallback and separate health display. Hide, reopen, restart and quit during a pending retry.
- Test registration, invalid legacy envelope, two failures, cooldown, auto-unlock, opt-out, failed import, replacement backup and session invalidation. Verify profile deletion leaves unrelated local arrays.
- Exercise two workspaces and peers, offline changes, stale ACK, duplicate delivery, unchanged hash, unknown baseline, divergent file, deletion, symlink, empty file, size boundary and generation change. Confirm exact output directions and disk contents.
- Request concurrent snapshots, archive warning and invalid folder. Check exclusion patterns, final names, note association and temp cleanup. Test card reorder, chat cap, RTL filtering and disconnected edits.
- Exercise simultaneous media, early camera ICE, denial, deafen restoration, track end and peer replacement. Check installer cancellation, invalid archive, failed launch and unrelated files surviving uninstall.


## Data contracts

Field spellings, optional markers, literal unions and callback results follow the declarations. Runtime acceptance is defined by the validation steps below. Go JSON tags give wire names. A question mark permits omission.

### studio-ui/electron/authVault.ts


~~~~text
export interface EncryptedVaultFile {
  format: typeof VAULT_FORMAT_V2 | typeof VAULT_FORMAT_V1;
  username: string;
  kdf: {
    algorithm: "scrypt" | "PBKDF2";
    N?: number;
    r?: number;
    p?: number;
    digest?: "sha512";
    iterations?: number;
    saltHex: string;
  };
  cipher: "AES-256-GCM";
  ivHex: string;
  authTagHex: string;
  ciphertextHex: string;
  updatedAt: number;
}

export interface DecryptedIdentity {
  username: string;
  identityKeyHex: string;
  createdAt: number;
  avatarDataUrl?: string | null;
  bannerDataUrl?: string | null;
}

export interface AuthStatus {
  hasVault: boolean;
  savedUsername: string | null;
  keepSignedInAvailable: boolean;
  autoUnlocked: boolean;
  identity: DecryptedIdentity | null;
}
~~~~


### studio-ui/electron/notificationWindow.ts


~~~~text
export type NotificationPosition = "bottom-right" | "bottom-left" | "top-right" | "top-left";

export interface DesktopNotificationPayload {
  id: string;
  title: string;
  detail?: string;
  variant?: "info" | "success" | "error";
  position: NotificationPosition;
  accentColor: "cyan" | "electric" | "emerald" | "amber";
  soundPreset: "tactile-pulse" | "cyber-chime" | "minimal-soft" | "mute";
  language: "he" | "en";
  durationMs?: number;
}
~~~~


### studio-ui/electron/preload.ts


~~~~text
export interface TraySyncPayload {
  tailscaleConnected: boolean;
  engineOnline: boolean;
  selfHost: string;
  displayName: string;
  language: "he" | "en";
  themeMode: "dark" | "system" | "light";
  selfIp: string;
  connectedPeerHost: string | null;
  connectedPeerIp: string | null;
  micMuted: boolean;
  voiceActive: boolean;
  watchedFolder: string | null;
  lastSnapshotName: string | null;
}

export interface DesktopNotificationPayload {
  id: string;
  title: string;
  detail?: string;
  variant?: "info" | "success" | "error";
  position: "bottom-right" | "bottom-left" | "top-right" | "top-left";
  accentColor: "cyan" | "electric" | "emerald" | "amber";
  soundPreset: "tactile-pulse" | "cyber-chime" | "minimal-soft" | "mute";
  language: "he" | "en";
  durationMs?: number;
}
~~~~


### studio-ui/src/components/ActiveCallFloatingBar.tsx


~~~~text
interface ActiveCallFloatingBarProps {
  visible: boolean;
  callStartedAt: number | null;
  username: string;
  avatarDataUrl?: string | null;
  connectedPeer: PeerInfo | null;
  localSpeaking: boolean;
  micMuted: boolean;
  deafened: boolean;
  onToggleMic: () => void;
  onToggleDeafen: () => void;
  onReturnToCall: () => void;
  onHangup: () => void;
}
~~~~


### studio-ui/src/components/AuthGate.tsx


~~~~text
interface AuthGateProps {
  status: AuthStatus;
  onRegister: (
    username: string,
    password: string,
    keepSignedIn: boolean
  ) => Promise<{ success: boolean; error?: string; retryAfterSec?: number }>;
  onLogin: (
    password: string,
    keepSignedIn: boolean
  ) => Promise<{ success: boolean; error?: string; retryAfterSec?: number }>;
  onImportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
}
~~~~


### studio-ui/src/components/CommandSearchModal.tsx


~~~~text
interface SearchResultItem {
  id: string;
  label: string;
  sublabel: string;
  group: string;
  icon: React.ReactNode;
  onSelect: () => void;
}

interface CommandSearchModalProps {
  open: boolean;
  onClose: () => void;
  cards: BoardCard[];
  activities: FileActivityItem[];
  onNavigate: (nav: NavCategory, settingsTab?: SettingsCategory) => void;
  onCreateSnapshot: () => void;
  onToggleMic: () => void;
  onCycleTheme: () => void;
  onToggleLanguage: () => void;
  onLockStudio: () => void;
}
~~~~


### studio-ui/src/components/NavSidebar.tsx


~~~~text
interface NavSidebarProps {
  activeNav: NavCategory;
  onSelectNav: (nav: NavCategory) => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
  username: string;
  avatarDataUrl?: string | null;
  connectedPeer: PeerInfo | null;
  onLock: () => void;
}
~~~~


### studio-ui/src/components/OnboardingTour.tsx


~~~~text
export interface OnboardingProgress {
  createdCard: boolean;
  movedToInProgress: boolean;
  openedSearch: boolean;
}

interface MissionStep {
  id: keyof OnboardingProgress;
  selector: string;
  titleKey: TranslationKey;
  bodyKey: TranslationKey;
  actionHintKey: TranslationKey;
  navTarget?: NavCategory;
}

interface OnboardingTourProps {
  open: boolean;
  progress: OnboardingProgress;
  onSelectNav: (nav: NavCategory) => void;
  onStepCompleteSound: () => void;
  onFinish: () => void;
}
~~~~


### studio-ui/src/components/PeerPopoutToast.tsx


~~~~text
interface PeerPopoutToastProps {
  peer: PeerInfo | null;
  onConnect: (peer: PeerInfo) => void;
  onDismiss: () => void;
}
~~~~


### studio-ui/src/components/ScreenPickerModal.tsx


~~~~text
export interface ScreenSourceItem {
  id: string;
  name: string;
  thumbnailDataUrl: string;
}

interface ScreenPickerModalProps {
  open: boolean;
  sources: ScreenSourceItem[];
  loading: boolean;
  onSelect: (sourceId: string) => void;
  onClose: () => void;
}
~~~~


### studio-ui/src/components/ScreenShareStage.tsx


~~~~text
interface ScreenShareStageProps {
  stream: MediaStream | null;
  peerLabel: string;
  isLocalPreview: boolean;
  onClose: () => void;
}
~~~~


### studio-ui/src/components/ToastContainer.tsx


~~~~text
export interface StudioToast {
  id: string;
  title: string;
  detail?: string;
  variant: "info" | "success" | "error";
}

interface ToastContainerProps {
  toasts: StudioToast[];
  onDismiss: (id: string) => void;
}
~~~~


### studio-ui/src/components/TopBar.tsx


~~~~text
interface SearchResultItem {
  id: string;
  label: string;
  sublabel: string;
  group: string;
  icon: React.ReactNode;
  onSelect: () => void;
}

interface TopBarProps {
  engineOnline: boolean;
  tailscaleConnected: boolean;
  cards: BoardCard[];
  activities: FileActivityItem[];
  onNavigate: (nav: NavCategory, settingsTab?: SettingsCategory) => void;
  onCreateSnapshot: () => void;
  onToggleMic: () => void;
  onCycleTheme: () => void;
  onToggleLanguage: () => void;
  onLockStudio: () => void;
  onSearchOpened?: () => void;
}
~~~~


### studio-ui/src/hooks/cameraLink.ts


~~~~text
export type CameraSignal = WebRTCSignalMessage & { cameraId: string };

type SendCameraSignal = (signal: CameraSignal) => void;
~~~~


### studio-ui/src/hooks/useCallCamera.ts


~~~~text
interface CameraOptions {
  allowed: boolean;
  peerKey?: string;
  sendSignal: (signal: CameraSignal) => void;
}
~~~~


### studio-ui/src/hooks/useWebRTC.ts


~~~~text
export interface WebRTCSignalMessage {
  type: "WEBRTC_SIGNAL";
  signalType: "offer" | "answer" | "ice-candidate" | "hangup";
  mediaKind: "voice" | "screen";
  sdp?: RTCSessionDescriptionInit;
  candidate?: RTCIceCandidateInit;
  cameraSupported?: boolean;
  cameraId?: string;
  senderHost?: string;
  timestamp: number;
}

interface UseWebRTCOptions {
  sendSignal: (signal: WebRTCSignalMessage) => void;
  selfHost: string;
  peerKey?: string;
}
~~~~


### studio-ui/src/i18n/translations.ts


~~~~text
export type Language = "he" | "en";

export type TranslationKey = keyof typeof TRANSLATIONS.en;
~~~~


### studio-ui/src/i18n/useI18n.tsx


~~~~text
interface I18nContextValue {
  language: Language;
  dir: "rtl" | "ltr";
  setLanguage: (lang: Language) => void;
  t: (key: TranslationKey) => string;
}
~~~~


### studio-ui/src/types/studio.ts


~~~~text
export type ThemeMode = "dark" | "system" | "light";

export type NavCategory =
  | "workspace"
  | "sync"
  | "comms"
  | "vault"
  | "timeline"
  | "devtools"
  | "settings"
  | "diagnostics";

export type SettingsCategory =
  | "general"
  | "notifications"
  | "security"
  | "network"
  | "performance"
  | "about";

export type NotificationPosition = "bottom-right" | "bottom-left" | "top-right" | "top-left";

export type NotificationAccent = "cyan" | "electric" | "emerald" | "amber";

export interface NotificationSettings {
  position: NotificationPosition;
  soundPreset: NotificationSoundPreset;
  accentColor: NotificationAccent;
}

export interface DesktopNotificationPayload {
  id: string;
  title: string;
  detail?: string;
  variant?: "info" | "success" | "error";
  position: NotificationPosition;
  accentColor: NotificationAccent;
  soundPreset: NotificationSoundPreset;
  language: Language;
  durationMs?: number;
}

export interface DecryptedIdentity {
  username: string;
  identityKeyHex: string;
  createdAt: number;
  avatarDataUrl?: string | null;
  bannerDataUrl?: string | null;
}

export interface AuthStatus {
  hasVault: boolean;
  savedUsername: string | null;
  keepSignedInAvailable: boolean;
  autoUnlocked: boolean;
  identity: DecryptedIdentity | null;
}

export interface PeerInfo {
  id: string;
  hostName: string;
  displayName?: string;
  dnsName: string;
  tailscaleIp: string;
  os: string;
  online: boolean;
  active: boolean;
  lastSeen?: string;
}

export type PeerConnectionStatus = "disconnected" | "connecting" | "connected" | "error";

export type BoardColumnId = "todo" | "in_progress" | "done";

export interface BoardCard {
  id: string;
  column: BoardColumnId;
  kind: "note" | "code";
  title: string;
  body: string;
  language?: string;
  tag?: string;
  author: string;
  updatedAt: number;
}

export interface VaultSnippet {
  id: string;
  title: string;
  kind: "code" | "command" | "template";
  language: string;
  content: string;
  author: string;
  updatedAt: number;
}

export interface SnapshotRecord {
  id: string;
  fileName: string;
  filePath?: string;
  sizeBytes?: number;
  author: string;
  note: string;
  timestamp: number;
}

export interface SyncConflict {
  relativePath: string;
  localHash: string;
  remoteHash: string;
  originHost: string;
  detectedAt: number;
}

export interface FileActivityItem {
  id: string;
  action: "add" | "change" | "unlink" | "addDir" | "unlinkDir";
  relativePath: string;
  originHost: string;
  direction: "outbound" | "inbound";
  timestamp: number;
}

export interface ChatMessage {
  id: string;
  sender: string;
  text: string;
  codeSnippet?: string;
  language?: string;
  timestamp: number;
}

export interface DiagnosticLogEntry {
  id: string;
  level: "info" | "success" | "warn" | "error";
  source: "Engine" | "GoCore" | "Tailscale" | "Voice" | "System";
  message: string;
  timestamp: number;
}

export interface SnapshotNotification {
  success: boolean;
  fileName?: string;
  filePath?: string;
  sizeBytes?: number;
  error?: string;
  timestamp: number;
}

export interface TraySyncState {
  tailscaleConnected: boolean;
  engineOnline: boolean;
  selfHost: string;
  displayName: string;
  language: Language;
  themeMode: ThemeMode;
  selfIp: string;
  connectedPeerHost: string | null;
  connectedPeerIp: string | null;
  micMuted: boolean;
  voiceActive: boolean;
  watchedFolder: string | null;
  lastSnapshotName: string | null;
}

export interface StudioBridgeAPI {
  getVersion: () => Promise<string>;
  getEngineToken: () => Promise<string>;
  clearAppCache: () => Promise<{ cleared: boolean; timestamp: number }>;
  selectFolder: () => Promise<string | null>;
  showItemInFolder: (filePath: string) => Promise<boolean>;
  selectImage: () => Promise<{ dataUrl?: string; canceled?: boolean; error?: string }>;
  getScreenSources: () => Promise<Array<{ id: string; name: string; thumbnailDataUrl: string }>>;

  authGetStatus: () => Promise<AuthStatus>;
  authRegister: (
    username: string,
    password: string,
    keepSignedIn: boolean
  ) => Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string; retryAfterSec?: number }>;
  authLogin: (
    password: string,
    keepSignedIn: boolean
  ) => Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string; retryAfterSec?: number }>;
  authLock: () => Promise<void>;
  authUpdateProfile: (payload: {
    username?: string;
    avatarDataUrl?: string | null;
    bannerDataUrl?: string | null;
  }) => Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string }>;
  authChangePassword: (
    currentPassword: string,
    newPassword: string
  ) => Promise<{ success: boolean; error?: string }>;
  authDeleteProfile: (currentPassword: string) => Promise<{ success: boolean; error?: string }>;
  authExportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  authImportProfile: (password: string) => Promise<{
    success: boolean;
    canceled?: boolean;
    username?: string;
    error?: string;
  }>;

  pushDesktopNotification: (payload: DesktopNotificationPayload) => void;
  notifyOverlayEmpty: () => void;
  onDesktopNotification: (callback: (payload: DesktopNotificationPayload) => void) => () => void;

  minimizeWindow: () => void;
  toggleMaximizeWindow: () => void;
  closeWindow: () => void;
  openStudioWindow: () => void;
  quitApp: () => void;
  syncTrayState: (state: TraySyncState) => void;
  requestTrayAction: (
    action: "toggle-mic" | "create-snapshot" | "open-studio" | "restart" | "quit"
  ) => void;
  onTrayStateUpdate: (callback: (state: TraySyncState) => void) => () => void;
  onTrayAction: (callback: (action: string) => void) => () => void;
  onTrayShown: (callback: (timestamp: number) => void) => () => void;
}
~~~~


### studio-ui/src/utils/sound.ts


~~~~text
export type NotificationSoundPreset = "tactile-pulse" | "cyber-chime" | "minimal-soft" | "mute";
~~~~


### studio-ui/src/components/views/CodeVaultView.tsx


~~~~text
interface CodeVaultViewProps {
  snippets: VaultSnippet[];
  username: string;
  onUpsertSnippet: (snippet: VaultSnippet) => void;
  onDeleteSnippet: (id: string) => void;
}
~~~~


### studio-ui/src/components/views/DevUtilitiesView.tsx


~~~~text
type ToolTab = "json" | "secrets" | "encoding";
~~~~


### studio-ui/src/components/views/DiagnosticsView.tsx


~~~~text
interface GoCoreHealth {
  service: string;
  version: string;
  uptimeSeconds: number;
  memoryAllocMB: number;
  memorySysMB: number;
  goroutines: number;
  watchedFolder: string;
  tailscaleReady: boolean;
  peerCount: number;
  connectedClients: number;
}

interface DiagnosticsViewProps {
  active: boolean;
  engineOnline: boolean;
  tailscaleConnected: boolean;
  voiceActive: boolean;
  selfIp?: string;
  watchedFolder: string | null;
  logs: DiagnosticLogEntry[];
  onClearLogs: () => void;
  onCacheCleared: () => void;
}
~~~~


### studio-ui/src/components/views/LiveSyncView.tsx


~~~~text
interface LiveSyncViewProps {
  watchedFolder: string | null;
  lastSnapshot: SnapshotNotification | null;
  activities: FileActivityItem[];
  onSelectFolder: () => void;
  onCreateSnapshot: () => void;
}
~~~~


### studio-ui/src/components/views/SettingsView.tsx


~~~~text
interface SettingsViewProps {
  activeTab: SettingsCategory;
  onSelectTab: (tab: SettingsCategory) => void;
  themeMode: ThemeMode;
  onSetThemeMode: (mode: ThemeMode) => void;
  notifSettings: NotificationSettings;
  onUpdateNotifSettings: (patch: Partial<NotificationSettings>) => void;
  onSendTestNotification: () => void;
  identity: DecryptedIdentity;
  onUpdateProfile: (updates: {
    username?: string;
    avatarDataUrl?: string | null;
    bannerDataUrl?: string | null;
  }) => Promise<{ success: boolean; error?: string }>;
  onChangePassword: (
    currentPassword: string,
    newPassword: string
  ) => Promise<{ success: boolean; error?: string }>;
  onDeleteProfile: (currentPassword: string) => Promise<{ success: boolean; error?: string }>;
  selfIp?: string;
  tailscaleConnected: boolean;
  pollIntervalMs: number;
  onChangePollInterval: (ms: number) => void;
  lowResourceMode: boolean;
  onToggleLowResource: () => void;
  onExportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  onImportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  onLockAndSignOut: () => void;
  showFloatingCallBar: boolean;
  onToggleFloatingCallBar: () => void;
  onReplayOnboarding: () => void;
}
~~~~


### studio-ui/src/components/views/SnapshotsTimelineView.tsx


~~~~text
interface SnapshotsTimelineViewProps {
  watchedFolder: string | null;
  snapshots: SnapshotRecord[];
  onCreateSnapshot: (note?: string) => void;
  onUpdateNote: (id: string, note: string) => void;
}
~~~~


### studio-ui/src/components/views/VoiceScreenView.tsx


~~~~text
interface VoiceScreenViewProps {
  active: boolean;
  camera: ReturnType<typeof useCallCamera>;
  cameraAvailable: boolean;
  username: string;
  avatarDataUrl?: string | null;
  tailscaleConnected: boolean;
  onOpenNetworkSettings: () => void;
  peers: PeerInfo[];
  connectedPeer: PeerInfo | null;
  peerStatus: PeerConnectionStatus;
  voiceActive: boolean;
  callStartedAt: number | null;
  localSpeaking: boolean;
  micMuted: boolean;
  deafened: boolean;
  isSharingScreen: boolean;
  activeScreenStream: MediaStream | null;
  isLocalScreenPreview: boolean;
  onRefreshPeers: () => void;
  onConnectPeer: (peer: PeerInfo) => void;
  onDisconnectPeer: () => void;
  onStartVoice: () => void;
  onStopVoice: () => void;
  onToggleMic: () => void;
  onToggleDeafen: () => void;
  onStartScreenShare: (sourceId?: string) => void;
  onStopScreenShare: () => void;
}
~~~~


### studio-ui/src/components/views/WorkspaceView.tsx


~~~~text
interface WorkspaceViewProps {
  cards: BoardCard[];
  messages: ChatMessage[];
  username: string;
  onUpsertCard: (card: BoardCard) => void;
  onMoveCard: (cardId: string, col: BoardColumnId) => void;
  onDeleteCard: (cardId: string) => void;
  onSendMessage: (text: string, codeSnippet?: string) => void;
}
~~~~


### installer/electron/tailscaleCheck.ts


~~~~text
export interface TailscalePreflightResult {
  installed: boolean;
  running: boolean;
  version?: string;
  tailscaleIp?: string;
  hostName?: string;
  detail: string;
}
~~~~


### installer/electron/windowsInstaller.ts


~~~~text
export interface InstallOptions {
  targetDir: string;
  createDesktopShortcut: boolean;
  launchOnStartup: boolean;
}

export interface InstallProgressEvent {
  percent: number;
  stage: string;
  logLine: string;
}

export interface InstallResult {
  success: boolean;
  executablePath?: string;
  targetDir: string;
  error?: string;
}
~~~~


### installer/src/components/InstallerApp.tsx


~~~~text
type WizardStep = "welcome" | "options" | "installing" | "complete";
~~~~


### installer/src/components/StepComplete.tsx


~~~~text
interface StepCompleteProps {
  result: InstallResult;
  onLaunch: () => Promise<boolean>;
  onClose: () => void;
}
~~~~


### installer/src/components/StepInstalling.tsx


~~~~text
interface StepInstallingProps {
  percent: number;
  stage: string;
  logs: string[];
}
~~~~


### installer/src/components/StepOptions.tsx


~~~~text
interface StepOptionsProps {
  targetDir: string;
  createDesktopShortcut: boolean;
  launchOnStartup: boolean;
  onChangeTargetDir: (dir: string) => void;
  onBrowseDir: () => void;
  onToggleDesktop: () => void;
  onToggleStartup: () => void;
  onBack: () => void;
  onStartInstall: () => void;
}
~~~~


### installer/src/components/StepWelcome.tsx


~~~~text
interface StepWelcomeProps {
  tailscale: TailscalePreflightResult | null;
  checking: boolean;
  onRecheck: () => void;
  onDownloadTailscale: () => void;
  onNext: () => void;
}
~~~~


### installer/src/types/installer.ts


~~~~text
export interface TailscalePreflightResult {
  installed: boolean;
  running: boolean;
  version?: string;
  tailscaleIp?: string;
  hostName?: string;
  detail: string;
}

export interface InstallProgressEvent {
  percent: number;
  stage: string;
  logLine: string;
}

export interface InstallResult {
  success: boolean;
  executablePath?: string;
  targetDir: string;
  error?: string;
}

export interface InstallerBridgeAPI {
  getDefaultDir: () => Promise<string>;
  browseDirectory: (currentPath: string) => Promise<string | null>;
  checkTailscale: () => Promise<TailscalePreflightResult>;
  openTailscaleDownload: () => void;
  startInstall: (options: {
    targetDir: string;
    createDesktopShortcut: boolean;
    launchOnStartup: boolean;
  }) => Promise<InstallResult>;
  launchStudioAndQuit: () => Promise<boolean>;
  minimizeWindow: () => void;
  closeWindow: () => void;
  onProgress: (callback: (evt: InstallProgressEvent) => void) => () => void;
}
~~~~


### engine/src/services/snapshotService.ts


~~~~text
export interface SnapshotOutput {
  success: boolean;
  fileName?: string;
  filePath?: string;
  sizeBytes?: number;
  error?: string;
}
~~~~


### engine/src/services/tailscaleDiscovery.ts


~~~~text
interface TailscaleNodeRaw {
  ID?: string;
  HostName?: string;
  DNSName?: string;
  OS?: string;
  TailscaleIPs?: string[];
  Online?: boolean;
  Active?: boolean;
  LastSeen?: string;
}

interface TailscaleStatusJson {
  BackendState?: string;
  Self?: TailscaleNodeRaw;
  Peer?: Record<string, TailscaleNodeRaw>;
}

export interface DiscoveryResult {
  self: PeerInfo | null;
  peers: PeerInfo[];
  error?: string;
}
~~~~


### engine/src/services/wsHub.ts


~~~~text
type FileSyncMessage = Extract<EngineMessage, { type: "FILE_SYNC_EVENT" }>;

interface ScopedFileEvent {
  workspace: string;
  peerId: string;
  message: FileSyncMessage;
}
~~~~


### engine/src/types/protocol.ts


~~~~text
export interface PeerInfo {
  id: string;
  hostName: string;
  displayName?: string;
  dnsName: string;
  tailscaleIp: string;
  os: string;
  online: boolean;
  active: boolean;
  lastSeen?: string;
}

export type FileSyncAction = "add" | "change" | "unlink" | "addDir" | "unlinkDir";

export interface FileSyncPayload {
  action: FileSyncAction;
  relativePath: string;
  contentBase64?: string;
  hash?: string;
  originHost: string;
  direction?: "outbound" | "inbound";
  timestamp: number;
  syncId?: string;
}

export type WebRTCSignalType = "offer" | "answer" | "ice-candidate" | "hangup";

export interface BoardCardPayload {
  id: string;
  column: "todo" | "in_progress" | "done";
  kind: "note" | "code";
  title: string;
  body: string;
  language?: string;
  tag?: string;
  author: string;
  updatedAt: number;
}

export type EngineMessage =
  | { type: "SYNC_ACK"; syncId: string; timestamp: number }
  | { type: "SYNC_READY"; timestamp: number }
  | { type: "SYNC_CONFLICT_EVENT"; relativePath: string; localHash: string; remoteHash: string; originHost: string; detectedAt: number; timestamp: number }
  | {
      type: "ENGINE_HELLO";
      version: string;
      port: number;
      self: PeerInfo | null;
      watchedFolder: string | null;
      connectedPeer: PeerInfo | null;
      pollIntervalMs: number;
      timestamp: number;
    }
  | {
      type: "ENGINE_CONFIG";
      pollIntervalMs?: number;
      timestamp: number;
    }
  | {
      type: "PEER_LIST_REQUEST";
      timestamp: number;
    }
  | {
      type: "PEER_LIST_RESPONSE";
      self: PeerInfo | null;
      peers: PeerInfo[];
      error?: string;
      timestamp: number;
    }
  | {
      type: "PEER_ONLINE_EVENT";
      peer: PeerInfo;
      timestamp: number;
    }
  | {
      type: "CONNECT_PEER";
      peerIp: string;
      peerHostName?: string;
      localDisplayName?: string;
      timestamp: number;
    }
  | {
      type: "DISCONNECT_PEER";
      timestamp: number;
    }
  | {
      type: "PEER_STATUS";
      status: "disconnected" | "connecting" | "connected" | "error";
      peer: PeerInfo | null;
      reason?: string;
      timestamp: number;
    }
  | {
      type: "WATCH_FOLDER";
      folderPath: string;
      timestamp: number;
    }
  | {
      type: "UNWATCH_FOLDER";
      timestamp: number;
    }
  | {
      type: "WATCH_STATUS";
      active: boolean;
      folderPath: string | null;
      error?: string;
      timestamp: number;
    }
  | {
      type: "SYNC_CONFLICT_EVENT";
      relativePath: string;
      localHash: string;
      remoteHash: string;
      originHost: string;
      detectedAt: number;
      timestamp: number;
    }
  | ({ type: "FILE_SYNC_EVENT" } & FileSyncPayload)
  | {
      type: "SNAPSHOT_CREATE";
      timestamp: number;
    }
  | {
      type: "SNAPSHOT_RESULT";
      success: boolean;
      fileName?: string;
      filePath?: string;
      sizeBytes?: number;
      error?: string;
      timestamp: number;
    }
  | {
      type: "WEBRTC_SIGNAL";
      signalType: WebRTCSignalType;
      mediaKind: "voice" | "screen";
      cameraSupported?: boolean;
      cameraId?: string;
      sdp?: unknown;
      candidate?: unknown;
      senderHost?: string;
      timestamp: number;
    }
  | {
      type: "BOARD_SYNC";
      action: "upsert" | "delete" | "full-sync";
      card?: BoardCardPayload;
      cardId?: string;
      cards?: BoardCardPayload[];
      senderHost?: string;
      timestamp: number;
    }
  | {
      type: "VAULT_SYNC";
      action: "upsert" | "delete";
      snippet?: { id: string; title: string; code: string; language?: string; description?: string; tags?: string[]; updatedAt?: number; [key: string]: unknown };
      snippetId?: string;
      senderHost?: string;
      timestamp: number;
    }
  | {
      type: "CHAT_MESSAGE";
      id: string;
      sender: string;
      text: string;
      codeSnippet?: string;
      language?: string;
      timestamp: number;
    }
  | {
      type: "ENGINE_ERROR";
      message: string;
      timestamp: number;
    }
  | {
      type: "PING";
      timestamp: number;
    }
  | {
      type: "PONG";
      timestamp: number;
    };
~~~~


### engine/src/utils/logger.ts


~~~~text
type LogLevel = "INFO" | "WARN" | "ERROR" | "DEBUG";
~~~~


### go-core/ipc.go


~~~~text
type InboundCommand struct {
	Type       string `json:"type"`
	Path       string `json:"path,omitempty"`
	IntervalMs int    `json:"intervalMs,omitempty"`
}

type OutboundMessage struct {
	Type      string      `json:"type"`
	Timestamp int64       `json:"timestamp"`
	Payload   interface{} `json:"payload"`
}
~~~~


### go-core/main.go


~~~~text
type HealthPayload struct {
	Service        string  `json:"service"`
	Version        string  `json:"version"`
	UptimeSeconds  int64   `json:"uptimeSeconds"`
	MemoryAllocMB  float64 `json:"memoryAllocMB"`
	MemorySysMB    float64 `json:"memorySysMB"`
	Goroutines     int     `json:"goroutines"`
	WatchedFolder  string  `json:"watchedFolder"`
	TailscaleReady bool    `json:"tailscaleReady"`
	PeerCount      int     `json:"peerCount"`
	ConnectedClients int   `json:"connectedClients"`
}
~~~~


### go-core/tailscale.go


~~~~text
type TailscalePeer struct {
	ID          string `json:"id"`
	HostName    string `json:"hostName"`
	DNSName     string `json:"dnsName"`
	TailscaleIP string `json:"tailscaleIp"`
	OS          string `json:"os"`
	Online      bool   `json:"online"`
	Active      bool   `json:"active"`
}

type TailscaleSnapshot struct {
	Connected    bool            `json:"connected"`
	BackendState string          `json:"backendState"`
	Self         *TailscalePeer  `json:"self,omitempty"`
	Peers        []TailscalePeer `json:"peers"`
	CheckedAt    int64           `json:"checkedAt"`
}

type rawTailscaleStatus struct {
	BackendState string `json:"BackendState"`
	Self         *struct {
		ID           string   `json:"ID"`
		HostName     string   `json:"HostName"`
		DNSName      string   `json:"DNSName"`
		TailscaleIPs []string `json:"TailscaleIPs"`
		OS           string   `json:"OS"`
		Online       bool     `json:"Online"`
	} `json:"Self"`
	Peer map[string]struct {
		ID           string   `json:"ID"`
		HostName     string   `json:"HostName"`
		DNSName      string   `json:"DNSName"`
		TailscaleIPs []string `json:"TailscaleIPs"`
		OS           string   `json:"OS"`
		Online       bool     `json:"Online"`
		Active       bool     `json:"Active"`
	} `json:"Peer"`
}
~~~~


### go-core/watcher.go


~~~~text
type FileChangeEvent struct {
	Action       string `json:"action"`
	RelativePath string `json:"relativePath"`
	SizeBytes    int64  `json:"sizeBytes"`
	Sha256       string `json:"sha256,omitempty"`
	Timestamp    int64  `json:"timestamp"`
}
~~~~


## File, IPC and timer call sites

Line numbers are local to each source. A callback points to the matching event in the following operation index.


~~~~text
studio-ui/vite.config.ts
12 path.resolve(__dirname, "index.html")
13 path.resolve(__dirname, "tray.html")
14 path.resolve(__dirname, "notification.html")

studio-ui/electron/authVault.ts
51 path.join(app.getPath("userData"), "security")
55 path.join(getVaultDir(), "profile.rastudio")
59 path.join(getVaultDir(), "session.dpapi")
169 fs.existsSync(vp)
171 fsp.readFile(vp, "utf-8")
180 safeStorage.isEncryptionAvailable()
181 fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 })
182 safeStorage.encryptString(key.toString("hex"))
184 fsp.writeFile(tempPath, encrypted, { mode: 0o600, flag: "wx" })
185 fsp.rename(tempPath, getSessionTokenPath())
190 fs.existsSync(sp)
191 fsp.rm(sp, { force: true })
197 fs.existsSync(sp)
197 safeStorage.isEncryptionAvailable()
199 fsp.readFile(sp)
200 safeStorage.decryptString(blob)
250 fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 })
252 fsp.writeFile(tempPath, JSON.stringify(vaultFile, null, 2), { encoding: "utf-8", mode: 0o600, flag: "wx" })
253 fsp.rename(tempPath, getVaultPath())
258 safeStorage.isEncryptionAvailable()
420 fsp.writeFile(getVaultPath(), JSON.stringify(updatedVault, null, 2), "utf-8")
440 fs.existsSync(getSessionTokenPath())
458 fs.existsSync(vp)
459 fsp.rm(vp, { force: true })
477 fs.existsSync(vp)
478 fsp.copyFile(vp, destFilePath)
487 fsp.readFile(sourceFilePath, "utf-8")
502 fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 })
508 fsp.writeFile(stagedPath, stagedContent, { encoding: "utf-8", mode: 0o600, flag: "wx" })
509 fsp.readFile(stagedPath, "utf-8")
511 fsp.rm(stagedPath, { force: true })
519 fs.existsSync(vaultPath)
521 fsp.copyFile(vaultPath, backupPath, fs.constants.COPYFILE_EXCL)
522 fsp.rename(vaultPath, `${vaultPath}.pre-import.tmp`)
527 fsp.rename(stagedPath, vaultPath)
528 fsp.rm(previousPath, { force: true })
530 fsp.rm(stagedPath, { force: true }).catch(callback)
530 fsp.rm(stagedPath, { force: true })
532 fs.existsSync(previousPath)
532 fs.existsSync(vaultPath)
533 fsp.rename(previousPath, vaultPath).catch(callback)
533 fsp.rename(previousPath, vaultPath)
535 fs.existsSync(vaultPath)
535 fs.existsSync(backupPath)
536 fsp.copyFile(backupPath, vaultPath).catch(callback)
536 fsp.copyFile(backupPath, vaultPath)

studio-ui/electron/engineMonitor.ts
20 setTimeout(callback, STARTUP_TIMEOUT_MS)
64 setInterval(probe, HEALTH_INTERVAL_MS)

studio-ui/electron/main.ts
18 path.join(app.getAppPath(), "assets", "icon.ico")
19 path.join(app.getAppPath(), "assets", "icon.png")
20 path.resolve(__dirname, "..", "assets", "icon.ico")
21 path.resolve(__dirname, "..", "assets", "icon.png")
24 fs.existsSync(p)
32 path.resolve(__dirname, "..", "dist")
33 path.resolve(__dirname, "preload.js")
54 path.basename(decodeURIComponent(senderUrl.pathname)).toLowerCase()
54 path.basename(decodeURIComponent(senderUrl.pathname))
65 ipcMain.handle(channel, callback)
77 ipcMain.on(channel, callback)
117 path.join(DIST_DIR, "index.html")
133 secureHandle("app:get-version", callback)
134 secureHandle("engine:get-token", callback)
135 secureHandle("system:clear-cache", callback)
141 secureHandle("auth:status", callback)
142 secureHandle("auth:register", callback)
147 secureHandle("auth:login", callback)
152 secureHandle("auth:lock", callback)
154 secureHandle("auth:update-profile", callback)
162 secureHandle("auth:change-password", callback)
168 secureHandle("auth:delete-profile", callback)
173 secureHandle("auth:export", callback)
174 dialog.showSaveDialog({ title: "Export Encrypted R&A Studio Profile", defaultPath: "ra-studio-profile.rastudio", filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }], })
183 secureHandle("auth:import", callback)
184 dialog.showOpenDialog({ title: "Import Encrypted R&A Studio Profile", properties: ["openFile"], filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }], })
196 secureHandle("dialog:select-image", callback)
197 dialog.showOpenDialog({ title: "Select Profile Image", properties: ["openFile"], filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }], })
205 fsp.stat(filePath)
210 path.extname(filePath).toLowerCase().replace(".", "")
210 path.extname(filePath).toLowerCase()
210 path.extname(filePath)
212 fsp.readFile(filePath)
216 secureHandle("shell:show-in-folder", callback)
218 shell.showItemInFolder(targetPath)
224 secureHandle("dialog:select-folder", callback)
225 dialog.showOpenDialog({ title: "Select Local Repository Folder to Sync", properties: ["openDirectory"], })
233 secureHandle("screen:get-sources", callback)
234 desktopCapturer.getSources({ types: ["screen", "window"], thumbnailSize: { width: 400, height: 225 }, })
246 secureOn("notify:push", callback)
250 secureOn("notify:empty", callback)
254 secureOn("window:minimize", callback)
255 secureOn("window:maximize", callback)
260 secureOn("window:close", callback)
262 secureOn("window:open-studio", callback)
272 secureOn("app:quit", callback)
277 secureOn("tray:sync-state", callback)
281 secureOn("tray:action", callback)
310 path.resolve(__dirname, "..")
322 desktopCapturer.getSources({ types: ["screen", "window"] })

studio-ui/electron/notificationWindow.ts
83 path.join(this.distDir, "notification.html")
117 setTimeout(callback, 320)
123 setTimeout(callback, IDLE_DESTROY_MS)

studio-ui/electron/preload.ts
32 ipcRenderer.invoke("app:get-version")
33 ipcRenderer.invoke("engine:get-token")
35 ipcRenderer.invoke("system:clear-cache")
36 ipcRenderer.invoke("dialog:select-folder")
38 ipcRenderer.invoke("shell:show-in-folder", filePath)
40 ipcRenderer.invoke("dialog:select-image")
42 ipcRenderer.invoke("screen:get-sources")
45 ipcRenderer.invoke("auth:status")
47 ipcRenderer.invoke("auth:register", { username, password, keepSignedIn })
49 ipcRenderer.invoke("auth:login", { password, keepSignedIn })
50 ipcRenderer.invoke("auth:lock")
55 ipcRenderer.invoke("auth:update-profile", payload)
57 ipcRenderer.invoke("auth:change-password", { currentPassword, newPassword })
59 ipcRenderer.invoke("auth:delete-profile", { currentPassword })
60 ipcRenderer.invoke("auth:export")
61 ipcRenderer.invoke("auth:import", { password })
65 ipcRenderer.send("notify:push", payload)
66 ipcRenderer.send("notify:empty")
72 ipcRenderer.on("notify:show", listener)
73 ipcRenderer.removeListener("notify:show", listener)
77 ipcRenderer.send("window:minimize")
78 ipcRenderer.send("window:maximize")
79 ipcRenderer.send("window:close")
80 ipcRenderer.send("window:open-studio")
81 ipcRenderer.send("app:quit")
83 ipcRenderer.send("tray:sync-state", state)
86 ipcRenderer.send("tray:action", action)
90 ipcRenderer.on("tray:state-updated", listener)
91 ipcRenderer.removeListener("tray:state-updated", listener)
96 ipcRenderer.on("studio:tray-action", listener)
97 ipcRenderer.removeListener("studio:tray-action", listener)
102 ipcRenderer.on("tray:shown", listener)
103 ipcRenderer.removeListener("tray:shown", listener)

studio-ui/electron/sidecar.ts
23 setTimeout(callback, 1000)
32 path.join(process.resourcesPath, "go-core", "ra-core.exe")
33 path.resolve(appRootDir, "..", "go-core", "bin", "ra-core.exe")
35 fs.existsSync(goExe)
41 spawn(goExe, [], { cwd: path.dirname(goExe), stdio: ["ignore", "pipe", "pipe"], windowsHide: true, env: { ...process.env, RA_CORE_PORT: process.env.RA_CORE_PORT || "8766", RA_CORE_TAILSCALE_POLL: "off", }, })
42 path.dirname(goExe)
79 path.join(process.resourcesPath, "engine", "ra-studio-engine.exe")
80 fs.existsSync(bundledExe)
86 path.dirname(bundledExe)
89 path.resolve(appRootDir, "..", "engine")
90 path.join(engineDir, "dist", "index.js")
91 path.join(engineDir, "src", "index.ts")
93 fs.existsSync(engineDir)
101 fs.existsSync(builtEntry)
105 fs.existsSync(sourceEntry)
108 path.resolve(engineDir, "node_modules", "tsx", "dist", "cli.mjs")
109 fs.existsSync(tsxCli)
128 spawn(command, args, { cwd, stdio: ["ignore", "pipe", "pipe"], windowsHide: true, env: { ...environment, ENGINE_PORT: process.env.ENGINE_PORT || "8765", ENGINE_LOCAL_TOKEN: engineLocalToken, RA_CORE_PORT: process.env.RA_CORE_PORT || "8766", }, })
198 setTimeout(callback, delay)
210 setTimeout(callback, 1800)
213 spawn("taskkill", ["/pid", String(proc.pid), "/T", "/F"], { windowsHide: true })

studio-ui/electron/trayWindow.ts
67 path.join(this.distDir, "tray.html")

studio-ui/src/components/ActiveCallFloatingBar.tsx
59 window.setInterval(callback, 1000)

studio-ui/src/components/App.tsx
44 localStorage.getItem(NOTIF_SETTINGS_KEY)
76 localStorage.getItem(FLOATING_CALL_BAR_KEY)
87 localStorage.setItem(FLOATING_CALL_BAR_KEY, next ? "1" : "0")
134 localStorage.setItem(NOTIF_SETTINGS_KEY, JSON.stringify(next))
164 window.setTimeout(callback, 4500)
223 localStorage.getItem(ONBOARDING_STORAGE_KEY)
224 window.setTimeout(callback, 350)
233 localStorage.setItem(ONBOARDING_STORAGE_KEY, "1")

studio-ui/src/components/DesktopNotificationOverlay.tsx
53 window.setTimeout(callback, duration)

studio-ui/src/components/OnboardingTour.tsx
90 window.setTimeout(measure, 120)
106 window.setTimeout(callback, 1050)

studio-ui/src/components/TopBar.tsx
73 window.setTimeout(callback, 40)
279 window.setTimeout(callback, 40)

studio-ui/src/components/TrayPopover.tsx
51 window.setTimeout(callback, 1200)

studio-ui/src/hooks/cameraLink.ts
34 window.setTimeout(callback, CONNECT_TIMEOUT_MS)
51 window.setTimeout(callback, CONNECT_TIMEOUT_MS)

studio-ui/src/hooks/useCallCamera.ts
61 navigator.mediaDevices.getUserMedia(CAMERA_CONSTRAINTS)

studio-ui/src/hooks/useStudioEngine.ts
26 localStorage.getItem(key)
37 localStorage.getItem(BOARD_STORAGE_KEY)
109 localStorage.setItem(BOARD_STORAGE_KEY, JSON.stringify(cards))
117 localStorage.setItem(VAULT_STORAGE_KEY, JSON.stringify(vaultSnippets))
125 localStorage.setItem(SNAPSHOTS_STORAGE_KEY, JSON.stringify(snapshotHistory))
164 window.setTimeout(callback, 3000)
352 window.setTimeout(callback, firstRetry)
356 window.setTimeout(callback, 3000)

studio-ui/src/hooks/useSystemTheme.ts
15 localStorage.getItem(STORAGE_KEY)
23 localStorage.setItem(STORAGE_KEY, themeMode)

studio-ui/src/hooks/useWebRTC.ts
88 window.setInterval(callback, 150)
218 navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true, }, video: false, })
326 navigator.mediaDevices.getUserMedia({ audio: false, video: { mandatory: { chromeMediaSource: "desktop", chromeMediaSourceId: selectedSourceId, maxFrameRate: 30, maxWidth: 1920, maxHeight: 1080, }, } as unknown as MediaTrackConstraints, })
339 navigator.mediaDevices.getDisplayMedia({ video: { frameRate: { ideal: 30, max: 30 } }, audio: false, })

studio-ui/src/i18n/useI18n.tsx
21 localStorage.getItem(LANG_STORAGE_KEY)
30 localStorage.setItem(LANG_STORAGE_KEY, language)

studio-ui/src/components/views/CodeVaultView.tsx
59 navigator.clipboard.writeText(item.content)
61 window.setTimeout(callback, 1500)

studio-ui/src/components/views/DevUtilitiesView.tsx
46 navigator.clipboard.writeText(value)
48 window.setTimeout(callback, 1400)

studio-ui/src/components/views/DiagnosticsView.tsx
64 window.setTimeout(callback, 1400)
92 window.setInterval(refreshWhenVisible, 6000)
109 window.setTimeout(callback, 3200)

studio-ui/src/components/views/VoiceScreenView.tsx
101 window.setInterval(callback, 1000)

studio-ui/src/components/views/WorkspaceView.tsx
91 navigator.clipboard.writeText(card.body)
93 window.setTimeout(callback, 1500)

installer/electron/main.ts
13 path.resolve(__dirname, "..", "dist")
14 path.resolve(__dirname, "preload.js")
16 path.join(DIST_DIR, "index.html")
42 path.isAbsolute(options.targetDir)
43 path.resolve(options.targetDir)
44 path.parse(target)
86 ipcMain.handle("installer:default-dir", callback)
88 ipcMain.handle("installer:browse-dir", callback)
89 dialog.showOpenDialog({ title: "Select TailStudio Installation Directory", defaultPath: currentPath || getDefaultInstallDir(), properties: ["openDirectory", "createDirectory"], })
98 ipcMain.handle("installer:check-tailscale", callback)
102 ipcMain.on("installer:open-tailscale-url", callback)
103 shell.openExternal("https://tailscale.com/download/windows")
106 ipcMain.handle("installer:start", callback)
127 ipcMain.handle("installer:launch-and-quit", callback)
134 ipcMain.on("installer:minimize", callback)
135 ipcMain.on("installer:close", callback)

installer/electron/preload.ts
4 ipcRenderer.invoke("installer:default-dir")
6 ipcRenderer.invoke("installer:browse-dir", currentPath)
7 ipcRenderer.invoke("installer:check-tailscale")
8 ipcRenderer.send("installer:open-tailscale-url")
13 ipcRenderer.invoke("installer:start", options)
14 ipcRenderer.invoke("installer:launch-and-quit")
15 ipcRenderer.send("installer:minimize")
16 ipcRenderer.send("installer:close")
24 ipcRenderer.on("installer:progress", listener)
25 ipcRenderer.removeListener("installer:progress", listener)

installer/electron/tailscaleCheck.ts
22 fs.existsSync(p)
32 execFileAsync(binary, ["version"], { timeout: 4000, windowsHide: true })
36 execFileAsync(binary, ["status", "--json"], { timeout: 5000, windowsHide: true, maxBuffer: 2 * 1024 * 1024, })

installer/electron/windowsInstaller.ts
41 path.join(os.homedir(), "AppData", "Local")
42 path.join(localAppData, "RA-Studio")
47 path.join(process.resourcesPath, "payload.zip")
49 path.resolve(__dirname, "..", "resources", "payload.zip")
60 execFileAsync("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script], { timeout: 15000, windowsHide: true })
90 path.join(targetDir, UNINSTALL_LAUNCHER)
91 path.join(targetDir, UNINSTALL_SCRIPT)
151 fsp.writeFile(scriptPath, `\uFEFF${script}`, "utf-8")
152 fsp.writeFile(uninstallerPath, launcher, "utf-8")
196 path.resolve(options.targetDir)
206 fsp.mkdir(targetDir, { recursive: true })
208 fs.existsSync(payloadPath)
217 path.basename(payloadPath)
232 path.resolve(targetDir, normalized)
240 fsp.mkdir(outPath, { recursive: true })
242 fsp.mkdir(path.dirname(outPath), { recursive: true })
242 path.dirname(outPath)
245 fsp.writeFile(outPath, data)
246 path.relative(targetDir, outPath)
260 path.join(targetDir, "RA-Studio.exe")
261 path.join(os.homedir(), "AppData", "Roaming")
262 path.join(appData, "Microsoft", "Windows", "Start Menu", "Programs", "RA-Studio")
263 path.join(startMenuDir, "R&A Studio.lnk")
264 path.join(os.homedir(), "Desktop", "R&A Studio.lnk")
272 fsp.mkdir(startMenuDir, { recursive: true })
331 fs.existsSync(executablePath)
333 spawn(executablePath, [], { cwd: path.dirname(executablePath), detached: true, stdio: "ignore", })
334 path.dirname(executablePath)

engine/src/services/snapshotService.ts
46 fsp.stat(sourceFolder)
51 path.join(sourceFolder, SNAPSHOT_DIR_NAME)
52 fsp.mkdir(snapshotsDir, { recursive: true })
54 path .basename(sourceFolder) .replace(/[^a-zA-Z0-9_-]/g, "_") .slice(0, 32)
54 path .basename(sourceFolder) .replace(/[^a-zA-Z0-9_-]/g, "_")
54 path .basename(sourceFolder)
59 path.join(snapshotsDir, fileName)
61 fsp.mkdtemp(path.join(snapshotsDir, ".pending-"))
61 path.join(snapshotsDir, ".pending-")
62 path.join(stagingDir, fileName)
66 fs.createWriteStream(stagingPath, { flags: "wx" })
83 fsp.rename(stagingPath, filePath)
86 fsp.rm(stagingDir, { recursive: true, force: true }).catch(callback)
86 fsp.rm(stagingDir, { recursive: true, force: true })

engine/src/services/syncEngine.ts
16 path.relative(rootDir, absolutePath).split(path.sep).join("/")
16 path.relative(rootDir, absolutePath).split(path.sep)
16 path.relative(rootDir, absolutePath)
89 path.resolve(folderPath)
90 fsp.stat(resolved)
161 path.isAbsolute(relativePath)
177 fsp.realpath(this.watchedFolder)
180 path.join(cursor, segment)
182 fsp.lstat(cursor)
192 path.resolve(root, ...segments)
228 fsp.lstat(absolutePath)
241 fsp.readFile(absolutePath)
340 fsp.lstat(targetPath).catch(callback)
340 fsp.lstat(targetPath)
370 fsp.mkdir(path.dirname(targetPath), { recursive: true })
370 path.dirname(targetPath)
374 fsp.realpath(path.dirname(targetPath))
374 path.dirname(targetPath)
375 fsp.realpath(this.watchedFolder)
380 fsp.writeFile(tempPath, buffer, { flag: "wx", mode: 0o600 })
383 fsp.rename(tempPath, targetPath)
385 fsp.rm(tempPath, { force: true }).catch(callback)
385 fsp.rm(tempPath, { force: true })
398 fsp.rm(targetPath, { force: true })
406 fsp.mkdir(targetPath, { recursive: true })
413 fsp.rm(targetPath, { recursive: true, force: true })

engine/src/services/tailscaleDiscovery.ts
67 fs.existsSync(candidate)
173 setInterval(callback, this.pollIntervalMs)
196 execFileAsync(this.binaryPath, ["status", "--json"], { timeout: 5500, windowsHide: true, maxBuffer: 4 * 1024 * 1024, })

engine/src/services/wsHub.ts
42 path.join(os.homedir(), ".ra-studio-sync-outbox-v2.json")
171 setTimeout(callback, 750)
253 setTimeout(callback, 5000)
715 fsp.readFile(this.outboxPath, "utf-8")
723 path.isAbsolute(workspace)
731 path.isAbsolute(entry.workspace)
747 fsp.mkdir(path.dirname(this.outboxPath), { recursive: true })
747 path.dirname(this.outboxPath)
749 fsp.writeFile(temp, JSON.stringify(data), { mode: 0o600, flag: "wx" })
750 fsp.rename(temp, this.outboxPath)
752 fsp.rm(temp, { force: true }).catch(callback)
752 fsp.rm(temp, { force: true })

engine/src/utils/hash.ts
9 fs.readFile(filePath)

scripts/build-release.mjs
8 path.dirname(__filename)
9 path.resolve(__dirname, "..")
11 path.join(ROOT_DIR, "go-core")
12 path.join(ROOT_DIR, "engine")
13 path.join(ROOT_DIR, "studio-ui")
14 path.join(ROOT_DIR, "installer")
15 fs.readFileSync(path.join(ROOT_DIR, "package.json"), "utf-8")
15 path.join(ROOT_DIR, "package.json")
16 path.join(ROOT_DIR, "release", `v${version}`)
27 path.relative(ROOT_DIR, cwd)
49 fs.mkdirSync(path.dirname(outZipPath), { recursive: true })
49 path.dirname(outZipPath)
50 fs.createWriteStream(outZipPath)
68 fs.mkdirSync(RELEASE_DIR, { recursive: true })
69 fs.mkdirSync(path.join(GO_CORE_DIR, "bin"), { recursive: true })
69 path.join(GO_CORE_DIR, "bin")
93 path.join(ENGINE_DIR, "bin", "ra-studio-engine.exe")
94 fs.existsSync(engineExe)
102 path.join(INSTALLER_DIR, "electron-builder.setup.yml")
110 path.join(STUDIO_UI_DIR, "dist-release", SETUP_NAME)
111 path.join(RELEASE_DIR, SETUP_NAME)
112 fs.existsSync(setupSource)
115 fs.copyFileSync(setupSource, setupDest)
119 path.join(STUDIO_UI_DIR, "dist-release", "win-unpacked")
120 path.join(INSTALLER_DIR, "resources", "payload.zip")
121 fs.existsSync(unpackedDir)
130 path.join(INSTALLER_DIR, "electron-builder.installer.yml")
138 path.join(INSTALLER_DIR, "dist-release", PORTABLE_NAME)
139 path.join(RELEASE_DIR, PORTABLE_NAME)
140 fs.existsSync(customSource)
143 fs.copyFileSync(customSource, customDest)
~~~~


## Operation index

| Area | Jump to a source entry |
|---|---|
| studio-ui/electron | [authVault](#entry-1) · [engineMonitor](#entry-2) · [main](#entry-3) · [notificationWindow](#entry-4) · [preload](#entry-5) · [sidecar](#entry-6) · [trayWindow](#entry-7) |
| studio-ui/src | [main](#entry-8) · [notification-main](#entry-9) · [trayMain](#entry-10) |
| studio-ui/src/components | [ActiveCallFloatingBar](#entry-11) · [App](#entry-12) · [AuthGate](#entry-13) · [CallCameraVideo](#entry-14) · [CommandSearchModal](#entry-15) · [DesktopNotificationOverlay](#entry-16) · [NavSidebar](#entry-17) · [OnboardingTour](#entry-18) · [PeerPopoutToast](#entry-19) · [ScreenPickerModal](#entry-20) · [ScreenShareStage](#entry-21) · [ToastContainer](#entry-22) · [TopBar](#entry-23) · [TrayPopover](#entry-24) |
| studio-ui/src/data | [mockData](#entry-25) |
| studio-ui/src/hooks | [cameraLink](#entry-26) · [engineRecovery](#entry-27) · [useAuthVault](#entry-28) · [useCallCamera](#entry-29) · [useStudioEngine](#entry-30) · [useSystemTheme](#entry-31) · [useWebRTC](#entry-32) |
| studio-ui/src/i18n | [useI18n](#entry-33) |
| studio-ui/src/types | [studio](#entry-34) |
| studio-ui/src/utils | [sound](#entry-35) |
| studio-ui/src/components/views | [CodeVaultView](#entry-36) · [DevUtilitiesView](#entry-37) · [DiagnosticsView](#entry-38) · [LiveSyncView](#entry-39) · [SettingsView](#entry-40) · [SnapshotsTimelineView](#entry-41) · [VoiceScreenView](#entry-42) · [WorkspaceView](#entry-43) |
| installer/electron | [main](#entry-44) · [preload](#entry-45) · [tailscaleCheck](#entry-46) · [windowsInstaller](#entry-47) |
| installer/src | [main](#entry-48) |
| installer/src/components | [InstallerApp](#entry-49) · [StepComplete](#entry-50) · [StepInstalling](#entry-51) · [StepOptions](#entry-52) · [StepWelcome](#entry-53) |
| installer/src/hooks | [useSystemTheme](#entry-54) |
| engine/src | [index](#entry-55) |
| engine/src/services | [snapshotService](#entry-56) · [syncEngine](#entry-57) · [tailscaleDiscovery](#entry-58) · [wsHub](#entry-59) |
| engine/src/types | [protocol](#entry-60) |
| engine/src/utils | [hash](#entry-61) · [logger](#entry-62) |
| scripts | [build-release.mjs](#entry-63) |

Read top to bottom within each named operation. Numbers identify original source lines. Indentation indicates a branch or callback body. ↴ introduces a deferred body, including event listeners and cleanup. Bind records a value or default. Do records an effect. Output ends the current operation or callback. Expressions preserve exact field selection, patterns, ordering, error strings and numeric limits. 〈view〉 refers to the matching tree in DESIGN_TOKENS.md. For callback arguments in the UI see control events under each component.

<a id="entry-1"></a>

### studio-ui/electron/authVault.ts


~~~~text
   7  Bind  VAULT_FORMAT_V2 = "RA-STUDIO-VAULT-V2"
   8  Bind  VAULT_FORMAT_V1 = "RA-STUDIO-VAULT-V1"
   9  Bind  KEY_LEN = 32
  10  Bind  SCRYPT_N = 16384
  11  Bind  SCRYPT_R = 8
  12  Bind  SCRYPT_P = 1
  13  Bind  SCRYPT_MAXMEM = 64 * 1024 * 1024
  50  Operation  function getVaultDir(): string
  51    Output  path.join(app.getPath("userData"), "security")
  54  Operation  function getVaultPath(): string
  55    Output  path.join(getVaultDir(), "profile.rastudio")
  58  Operation  function getSessionTokenPath(): string
  59    Output  path.join(getVaultDir(), "session.dpapi")
  62  Operation  function deriveKeyScrypt( password: string, salt: Buffer, N = SCRYPT_N, r = SCRYPT_R, p = SCRYPT_P ): Promise<Buffer>
  69    Output  new Promise((resolve, reject) => ↴)
  70      Do  crypto.scrypt(password, salt, KEY_LEN, { N, r, p, maxmem: SCRYPT_MAXMEM }, (err, derived) => ↴)
  71        When  err
  71          Do  reject(err)
  72        Otherwise
  72          Do  resolve(derived)
  77  Operation  function deriveKeyPbkdf2(password: string, salt: Buffer, iterations: number): Promise<Buffer>
  78    Output  new Promise((resolve, reject) => ↴)
  79      Do  crypto.pbkdf2(password, salt, iterations, KEY_LEN, "sha512", (err, derived) => ↴)
  80        When  err
  80          Do  reject(err)
  81        Otherwise
  81          Do  resolve(derived)
  86  Operation  function buildAad(format: string, username: string): Buffer
  87    Output  Buffer.from(`${format}:${username}`, "utf-8")
  90  Operation  function encryptPayload( key: Buffer, payload: DecryptedIdentity ): { ivHex: string; authTagHex: string; ciphertextHex: string }
  94    Bind  iv = crypto.randomBytes(12)
  95    Bind  cipher = crypto.createCipheriv("aes-256-gcm", key, iv)
  96    Do  cipher.setAAD(buildAad(VAULT_FORMAT_V2, payload.username))
  98    Bind  plaintext = Buffer.from(JSON.stringify(payload), "utf-8")
  99    Bind  encrypted = Buffer.concat([cipher.update(plaintext), cipher.final()])
 100    Bind  authTag = cipher.getAuthTag()
 102    Output  { ivHex: iv.toString("hex"), authTagHex: authTag.toString("hex"), ciphertextHex: encrypted.toString("hex"), }
 109  Operation  function decryptPayload(key: Buffer, vault: EncryptedVaultFile): DecryptedIdentity
 110    Bind  iv = Buffer.from(vault.ivHex, "hex")
 111    Bind  authTag = Buffer.from(vault.authTagHex, "hex")
 112    Bind  ciphertext = Buffer.from(vault.ciphertextHex, "hex")
 114    Bind  decipher = crypto.createDecipheriv("aes-256-gcm", key, iv)
 115    When  vault.format === VAULT_FORMAT_V2
 116      Do  decipher.setAAD(buildAad(VAULT_FORMAT_V2, vault.username))
 118    Do  decipher.setAuthTag(authTag)
 120    Bind  decrypted = Buffer.concat([decipher.update(ciphertext), decipher.final()])
 121    Output  JSON.parse(decrypted.toString("utf-8")) as DecryptedIdentity
 124  Operation  function isValidEncryptedVault(value: unknown): value is EncryptedVaultFile
 125    When  !value || typeof value !== "object"
 125      Output  false
 126    Bind  vault = value as Partial<EncryptedVaultFile>
 127    When  (vault.format !== VAULT_FORMAT_V2 && vault.format !== VAULT_FORMAT_V1) || vault.cipher !== "AES-256-GCM" || typeof vault.username !== "string" || vault.username.length < 2 || vault.username.length > 32 || typeof vault.ivHex !== "string" || !/^[a-f0-9]{24}$/i.test(vault.ivHex) || typeof vault.authTagHex !== "string" || !/^[a-f0-9]{32}$/i.test(vault.authTagHex) || typeof vault.ciphertextHex !== "string" || vault.ciphertextHex.length > 20 * 1024 * 1024 || vault.ciphertextHex.length % 2 !== 0 || !/^[a-f0-9]*$/i.test(vault.ciphertextHex) || !vault.kdf || typeof vault.kdf.saltHex !== "string" || !/^[a-f0-9]{64}$/i.test(vault.kdf.saltHex)
 145      Output  false
 148    When  vault.kdf.algorithm === "scrypt"
 149      Bind  n = vault.kdf.N
 150      Bind  r = vault.kdf.r
 151      Bind  p = vault.kdf.p
 152      When  !Number.isInteger(n) || n! < 16384 || n! > 32768 || (n! & (n! - 1)) !== 0 || !Number.isInteger(r) || r! < 1 || r! > 16 || !Number.isInteger(p) || p! < 1 || p! > 4
 156        Output  false
 157    Otherwise
 157      When  vault.kdf.algorithm === "PBKDF2"
 158        Bind  iterations = vault.kdf.iterations
 159        When  !Number.isInteger(iterations) || iterations! < 100000 || iterations! > 1000000
 159          Output  false
 160      Otherwise
 161        Output  false
 164    Output  true
 167  Operation  async function readVaultFile(): Promise<EncryptedVaultFile | null>
 168    Bind  vp = getVaultPath()
 169    When  !fs.existsSync(vp)
 169      Output  null
 170    Attempt
 171      Bind  raw = await fsp.readFile(vp, "utf-8")
 172      Bind  parsed: unknown = JSON.parse(raw)
 173      Output  isValidEncryptedVault(parsed) ? parsed : null
 174    Failure
 175      Output  null
 179  Operation  async function persistSessionKey(key: Buffer): Promise<void>
 180    When  !safeStorage.isEncryptionAvailable()
 180      Output  return
 181    Do  await fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 })
 182    Bind  encrypted = safeStorage.encryptString(key.toString("hex"))
 183    Bind  tempPath = `${getSessionTokenPath()}.${crypto.randomBytes(8).toString("hex")}.tmp`
 184    Do  await fsp.writeFile(tempPath, encrypted, { mode: 0o600, flag: "wx" })
 185    Do  await fsp.rename(tempPath, getSessionTokenPath())
 188  Operation  async function clearSessionKey(): Promise<void>
 189    Bind  sp = getSessionTokenPath()
 190    When  fs.existsSync(sp)
 191      Do  await fsp.rm(sp, { force: true })
 195  Operation  async function tryLoadSessionKey(): Promise<Buffer | null>
 196    Bind  sp = getSessionTokenPath()
 197    When  !fs.existsSync(sp) || !safeStorage.isEncryptionAvailable()
 197      Output  null
 198    Attempt
 199      Bind  blob = await fsp.readFile(sp)
 200      Bind  hex = safeStorage.decryptString(blob)
 201      Bind  key = Buffer.from(hex, "hex")
 202      Output  key.length === KEY_LEN ? key : null
 203    Failure
 204      Output  null
 208  Service  AuthVaultService
 209    Bind  private activeIdentity: DecryptedIdentity | null = null
 210    Bind  private activeKey: Buffer | null = null
 211    Bind  private failedAttempts = 0
 212    Bind  private lockedUntilMs = 0
 214    Operation  private async verifyPasswordAgainstVault( password: string, vault: EncryptedVaultFile ): Promise<{ key: Buffer; identity: DecryptedIdentity } | null>
 218      Attempt
 219        Bind  salt = Buffer.from(vault.kdf.saltHex, "hex")
 220        Bind  key = vault.kdf.algorithm === "scrypt" ? await deriveKeyScrypt(password, salt, vault.kdf.N, vault.kdf.r, vault.kdf.p) : await deriveKeyPbkdf2(password, salt, vault.kdf.iterations || 310000)
 225        Bind  identity = decryptPayload(key, vault)
 226        Output  { key, identity }
 227      Failure
 228        Output  null
 232    Operation  private async writeVaultV2(key: Buffer, saltHex: string, identity: DecryptedIdentity): Promise<void>
 233      Bind  encrypted = encryptPayload(key, identity)
 234      Bind  vaultFile: EncryptedVaultFile = { format: VAULT_FORMAT_V2, username: identity.username, kdf: { algorithm: "scrypt", N: SCRYPT_N, r: SCRYPT_R, p: SCRYPT_P, saltHex, }, cipher: "AES-256-GCM", ivHex: encrypted.ivHex, authTagHex: encrypted.authTagHex, ciphertextHex: encrypted.ciphertextHex, updatedAt: Date.now(), }
 250      Do  await fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 })
 251      Bind  tempPath = `${getVaultPath()}.${crypto.randomBytes(8).toString("hex")}.tmp`
 252      Do  await fsp.writeFile(tempPath, JSON.stringify(vaultFile, null, 2), { encoding: "utf-8", mode: 0o600, flag: "wx" })
 253      Do  await fsp.rename(tempPath, getVaultPath())
 256    Operation  public async getStatus(): Promise<AuthStatus>
 257      Bind  vault = await readVaultFile()
 258      Bind  keepSignedInAvailable = safeStorage.isEncryptionAvailable()
 260      When  !vault
 261        Output  { hasVault: false, savedUsername: null, keepSignedInAvailable, autoUnlocked: false, identity: null, }
 270      When  this.activeIdentity
 271        Output  { hasVault: true, savedUsername: vault.username, keepSignedInAvailable, autoUnlocked: true, identity: this.activeIdentity, }
 280      Bind  savedKey = await tryLoadSessionKey()
 281      When  savedKey
 282        Attempt
 283          Bind  identity = decryptPayload(savedKey, vault)
 284          Do  this.activeIdentity = identity
 285          Do  this.activeKey = savedKey
 286          Output  { hasVault: true, savedUsername: vault.username, keepSignedInAvailable, autoUnlocked: true, identity, }
 293        Failure
 294          Do  await clearSessionKey()
 298      Output  { hasVault: true, savedUsername: vault.username, keepSignedInAvailable, autoUnlocked: false, identity: null, }
 307    Operation  public async register( username: string, password: string, keepSignedIn: boolean ): Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string }>
 312      Bind  cleanUser = username.trim()
 313      When  cleanUser.length < 2 || cleanUser.length > 32 || !/^[\p{L}\p{N}_. -]+$/u.test(cleanUser)
 314        Output  { success: false, error: "INVALID_USERNAME" }
 316      When  password.length < 12 || password.length > 1024
 316        Output  { success: false, error: "PASSWORD_TOO_SHORT" }
 318      Bind  salt = crypto.randomBytes(32)
 319      Bind  key = await deriveKeyScrypt(password, salt)
 321      Bind  identity: DecryptedIdentity = { username: cleanUser, identityKeyHex: crypto.randomBytes(32).toString("hex"), createdAt: Date.now(), avatarDataUrl: null, bannerDataUrl: null, }
 329      Do  await this.writeVaultV2(key, salt.toString("hex"), identity)
 331      When  keepSignedIn
 331        Do  await persistSessionKey(key)
 332      Otherwise
 332        Do  await clearSessionKey()
 334      Do  this.failedAttempts = 0
 335      Do  this.lockedUntilMs = 0
 336      Do  this.activeIdentity = identity
 337      Do  this.activeKey = key
 338      Output  { success: true, identity }
 341    Operation  public async login( password: string, keepSignedIn: boolean ): Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string; retryAfterSec?: number }>
 345      Bind  now = Date.now()
 346      When  now < this.lockedUntilMs
 347        Output  { success: false, error: "RATE_LIMITED", retryAfterSec: Math.ceil((this.lockedUntilMs - now) / 1000), }
 354      Bind  vault = await readVaultFile()
 355      When  !vault
 355        Output  { success: false, error: "NO_VAULT" }
 357      Bind  verified = await this.verifyPasswordAgainstVault(password, vault)
 358      When  verified
 359        Do  this.failedAttempts = 0
 360        Do  this.lockedUntilMs = 0
 361        When  keepSignedIn
 361          Do  await persistSessionKey(verified.key)
 362        Otherwise
 362          Do  await clearSessionKey()
 364        Do  this.activeIdentity = verified.identity
 365        Do  this.activeKey = verified.key
 366        Output  { success: true, identity: verified.identity }
 369      Do  this.failedAttempts += 1
 370      When  this.failedAttempts >= 2
 371        Bind  delayMs = Math.min(30000, Math.pow(2, this.failedAttempts - 2) * 1000)
 372        Do  this.lockedUntilMs = Date.now() + delayMs
 373        Output  { success: false, error: "RATE_LIMITED", retryAfterSec: Math.ceil(delayMs / 1000), }
 379      Output  { success: false, error: "INVALID_PASSWORD" }
 382    Operation  public async updateProfile(updates: { username?: string; avatarDataUrl?: string | null; bannerDataUrl?: string | null; }): Promise<{ success: boolean; identity?: DecryptedIdentity; error?: string }>
 387      When  !this.activeIdentity || !this.activeKey
 388        Output  { success: false, error: "SESSION_LOCKED" }
 390      Bind  vault = await readVaultFile()
 391      When  !vault
 391        Output  { success: false, error: "NO_VAULT" }
 393      Bind  nextUsername = typeof updates.username === "string" ? updates.username.trim() : this.activeIdentity.username
 395      When  nextUsername.length < 2
 396        Output  { success: false, error: "USERNAME_TOO_SHORT" }
 399      Bind  nextIdentity: DecryptedIdentity = { ...this.activeIdentity, username: nextUsername, avatarDataUrl: updates.avatarDataUrl !== undefined ? updates.avatarDataUrl : this.activeIdentity.avatarDataUrl, bannerDataUrl: updates.bannerDataUrl !== undefined ? updates.bannerDataUrl : this.activeIdentity.bannerDataUrl, }
 409      Bind  encrypted = encryptPayload(this.activeKey, nextIdentity)
 410      Bind  updatedVault: EncryptedVaultFile = { ...vault, format: VAULT_FORMAT_V2, username: nextIdentity.username, ivHex: encrypted.ivHex, authTagHex: encrypted.authTagHex, ciphertextHex: encrypted.ciphertextHex, updatedAt: Date.now(), }
 420      Do  await fsp.writeFile(getVaultPath(), JSON.stringify(updatedVault, null, 2), "utf-8")
 421      Do  this.activeIdentity = nextIdentity
 422      Output  { success: true, identity: nextIdentity }
 425    Operation  public async changePassword( currentPassword: string, newPassword: string ): Promise<{ success: boolean; error?: string }>
 429      When  newPassword.length < 12 || newPassword.length > 1024
 429        Output  { success: false, error: "PASSWORD_TOO_SHORT" }
 430      Bind  vault = await readVaultFile()
 431      When  !vault
 431        Output  { success: false, error: "NO_VAULT" }
 433      Bind  verified = await this.verifyPasswordAgainstVault(currentPassword, vault)
 434      When  !verified
 434        Output  { success: false, error: "INVALID_PASSWORD" }
 436      Bind  newSalt = crypto.randomBytes(32)
 437      Bind  newKey = await deriveKeyScrypt(newPassword, newSalt)
 438      Do  await this.writeVaultV2(newKey, newSalt.toString("hex"), verified.identity)
 440      When  fs.existsSync(getSessionTokenPath())
 441        Do  await persistSessionKey(newKey)
 444      Do  this.activeKey = newKey
 445      Do  this.activeIdentity = verified.identity
 446      Output  { success: true }
 449    Operation  public async deleteProfile(currentPassword: string): Promise<{ success: boolean; error?: string }>
 450      Bind  vault = await readVaultFile()
 451      When  !vault
 451        Output  { success: false, error: "NO_VAULT" }
 453      Bind  verified = await this.verifyPasswordAgainstVault(currentPassword, vault)
 454      When  !verified
 454        Output  { success: false, error: "INVALID_PASSWORD" }
 456      Do  await clearSessionKey()
 457      Bind  vp = getVaultPath()
 458      When  fs.existsSync(vp)
 459        Do  await fsp.rm(vp, { force: true })
 462      Do  this.activeIdentity = null
 463      Do  this.activeKey = null
 464      Do  this.failedAttempts = 0
 465      Do  this.lockedUntilMs = 0
 466      Output  { success: true }
 469    Operation  public async lockAndSignOut(): Promise<void>
 470      Do  this.activeIdentity = null
 471      Do  this.activeKey = null
 472      Do  await clearSessionKey()
 475    Operation  public async exportEncryptedProfile(destFilePath: string): Promise<{ success: boolean; error?: string }>
 476      Bind  vp = getVaultPath()
 477      When  !fs.existsSync(vp)
 477        Output  { success: false, error: "NO_VAULT" }
 478      Do  await fsp.copyFile(vp, destFilePath)
 479      Output  { success: true }
 482    Operation  public async importEncryptedProfile( sourceFilePath: string, password: string ): Promise<{ success: boolean; username?: string; backupPath?: string; error?: string }>
 486      Attempt
 487        Bind  raw = await fsp.readFile(sourceFilePath, "utf-8")
 488        Bind  parsed: unknown = JSON.parse(raw)
 489        When  !isValidEncryptedVault(parsed)
 490          Output  { success: false, error: "INVALID_PROFILE_FILE" }
 494        Bind  verifiedImport = await this.verifyPasswordAgainstVault(password, parsed)
 495        When  !verifiedImport || verifiedImport.identity.username !== parsed.username || typeof verifiedImport.identity.identityKeyHex !== "string" || !/^[a-f0-9]{64}$/i.test(verifiedImport.identity.identityKeyHex) || !Number.isFinite(verifiedImport.identity.createdAt)
 499          Output  { success: false, error: "PROFILE_DECRYPTION_FAILED" }
 502        Do  await fsp.mkdir(getVaultDir(), { recursive: true, mode: 0o700 })
 505        Bind  vaultPath = getVaultPath()
 506        Bind  stagedPath = `${vaultPath}.${crypto.randomBytes(8).toString("hex")}.import.tmp`
 507        Bind  stagedContent = JSON.stringify(parsed, null, 2)
 508        Do  await fsp.writeFile(stagedPath, stagedContent, { encoding: "utf-8", mode: 0o600, flag: "wx" })
 509        Bind  stagedParsed: unknown = JSON.parse(await fsp.readFile(stagedPath, "utf-8"))
 510        When  !isValidEncryptedVault(stagedParsed) || stagedParsed.username !== parsed.username
 511          Do  await fsp.rm(stagedPath, { force: true })
 512          Output  { success: false, error: "INVALID_PROFILE_FILE" }
 516        Bind  backupPath: string | undefined
 517        Bind  movedOriginal = false
 518        Attempt
 519          When  fs.existsSync(vaultPath)
 520            Do  backupPath = `${vaultPath}.backup-${new Date().toISOString().replace(/[:.]/g, "-")}`
 521            Do  await fsp.copyFile(vaultPath, backupPath, fs.constants.COPYFILE_EXCL)
 522            Do  await fsp.rename(vaultPath, `${vaultPath}.pre-import.tmp`)
 523            Do  movedOriginal = true
 526          Bind  previousPath = `${vaultPath}.pre-import.tmp`
 527          Do  await fsp.rename(stagedPath, vaultPath)
 528          When  movedOriginal
 528            Do  await fsp.rm(previousPath, { force: true })
 529        Failure  swapError
 530          Do  await fsp.rm(stagedPath, { force: true }).catch(() => undefined)
 531          Bind  previousPath = `${vaultPath}.pre-import.tmp`
 532          When  movedOriginal && fs.existsSync(previousPath) && !fs.existsSync(vaultPath)
 533            Do  await fsp.rename(previousPath, vaultPath).catch(() => undefined)
 535          When  backupPath && !fs.existsSync(vaultPath) && fs.existsSync(backupPath)
 536            Do  await fsp.copyFile(backupPath, vaultPath).catch(() => undefined)
 538          Reject  swapError
 541        Do  await clearSessionKey()
 542        Do  this.activeIdentity = null
 543        Do  this.activeKey = null
 544        Do  this.failedAttempts = 0
 545        Do  this.lockedUntilMs = 0
 547        Output  { success: true, username: parsed.username, backupPath }
 548      Failure
 549        Output  { success: false, error: "INVALID_PROFILE_FILE" }
~~~~


<a id="entry-2"></a>

### studio-ui/electron/engineMonitor.ts


~~~~text
   4  Bind  READY_MARKER = "RA_STUDIO_ENGINE_READY"
   5  Bind  STARTUP_TIMEOUT_MS = 12_000
   6  Bind  HEALTH_INTERVAL_MS = 15_000
   7  Bind  HEALTH_TIMEOUT_MS = 1_500
   9  Operation  export function monitorEngine( child: ChildProcess, port: number, onReady: () => void, onUnresponsive: (reason: string) => void, ): () => void
  15    Bind  disposed = false
  16    Bind  healthTimer: ReturnType<typeof setInterval> | undefined
  17    Bind  request: ClientRequest | undefined
  18    Bind  consecutiveFailures = 0
  19    Bind  outputTail = ""
  20    Bind  startupTimer = setTimeout(() => fail("startup timed out"), STARTUP_TIMEOUT_MS)
  22    Bind  clean = () => ↴
  23      When  disposed
  23        Output  return
  24      Do  disposed = true
  25      Do  clearTimeout(startupTimer)
  26      Do  clearInterval(healthTimer)
  27      Do  child.stdout?.off("data", waitForReady)
  28      Do  child.off("exit", clean)
  29      Do  child.off("close", clean)
  30      Do  request?.destroy()
  33    Bind  fail = (reason: string) => ↴
  34      When  disposed
  34        Output  return
  35      Do  clean()
  36      Do  onUnresponsive(reason)
  39    Bind  probe = () => ↴
  40      When  disposed || request
  40        Output  return
  41      Bind  complete = (healthy: boolean) => ↴
  42        When  disposed || request !== current
  42          Output  return
  43        Do  request = undefined
  44        Do  consecutiveFailures = healthy ? 0 : consecutiveFailures + 1
  45        When  consecutiveFailures >= 2
  45          Do  fail("health endpoint stopped responding")
  47      Bind  current = get({ host: "127.0.0.1", port, path: "/health", agent: false }, (response) => ↴)
  48        Do  response.resume()
  49        Do  complete(response.statusCode === 200)
  51      Do  request = current
  52      Do  current.setTimeout(HEALTH_TIMEOUT_MS, () => current.destroy(new Error("Health probe timed out")))
  53      Do  current.once("error", () => complete(false))
  56    Bind  waitForReady = (chunk: Buffer) => ↴
  57      Bind  output = outputTail + chunk.toString()
  58      When  !output.includes(READY_MARKER + "\n") && !output.includes(READY_MARKER + "\r\n")
  59        Do  outputTail = output.slice(-(READY_MARKER.length + 2))
  60        Output  return
  62      Do  child.stdout?.off("data", waitForReady)
  63      Do  clearTimeout(startupTimer)
  64      Do  healthTimer = setInterval(probe, HEALTH_INTERVAL_MS)
  65      Do  onReady()
  68    Do  child.stdout?.on("data", waitForReady)
  69    Do  child.once("exit", clean)
  70    Do  child.once("close", clean)
  71    Output  clean
~~~~


<a id="entry-3"></a>

### studio-ui/electron/main.ts


~~~~text
  11  Bind  APP_DISPLAY_VERSION = "1.0.0-alpha.3"
  12  When  process.platform === "win32"
  13    Do  app.setAppUserModelId("com.rastudio.desktop")
  16  Operation  function resolveAppIcon()
  17    Bind  candidates = [ path.join(app.getAppPath(), "assets", "icon.ico"), path.join(app.getAppPath(), "assets", "icon.png"), path.resolve(__dirname, "..", "assets", "icon.ico"), path.resolve(__dirname, "..", "assets", "icon.png"), ]
  23    Repeat  for (const p of candidates)
  24      When  fs.existsSync(p)
  25        Bind  img = nativeImage.createFromPath(p)
  26        When  !img.isEmpty()
  26          Output  img
  29    Output  undefined
  31  Bind  DEV_SERVER_URL = process.env.VITE_DEV_SERVER_URL
  32  Bind  DIST_DIR = path.resolve(__dirname, "..", "dist")
  33  Bind  PRELOAD_PATH = path.resolve(__dirname, "preload.js")
  34  Bind  MAX_IMAGE_BYTES = 2.5 * 1024 * 1024
  36  Bind  mainWindow: BrowserWindow | null = null
  37  Bind  studioTray: CustomStudioTray | null = null
  38  Bind  desktopNotifications: DesktopNotificationWindow | null = null
  39  Bind  isQuitting = false
  40  Bind  sidecar = new EngineSidecar()
  41  Bind  authVault = new AuthVaultService()
  42  Bind  engineLocalToken = crypto.randomBytes(32).toString("hex")
  44  Operation  function isTrustedIpcSender(event: IpcMainEvent | IpcMainInvokeEvent): boolean
  45    Bind  frame = event.senderFrame
  46    When  !frame || frame !== event.sender.mainFrame
  46      Output  false
  48    Attempt
  49      Bind  senderUrl = new URL(frame.url)
  50      When  DEV_SERVER_URL
  51        Output  senderUrl.origin === new URL(DEV_SERVER_URL).origin
  53      When  senderUrl.protocol !== "file:"
  53        Output  false
  54      Bind  fileName = path.basename(decodeURIComponent(senderUrl.pathname)).toLowerCase()
  55      Output  ["index.html", "tray.html", "notification.html"].includes(fileName)
  56    Failure
  57      Output  false
  61  Operation  function secureHandle( channel: string, handler: (event: IpcMainInvokeEvent, ...args: any[]) => any ): void
  65    Do  ipcMain.handle(channel, (event, ...args) => ↴)
  66      When  !isTrustedIpcSender(event)
  67        Reject  new Error("IPC request rejected: untrusted renderer frame.")
  69      Output  handler(event, ...args)
  73  Operation  function secureOn( channel: string, handler: (event: IpcMainEvent, ...args: any[]) => void ): void
  77    Do  ipcMain.on(channel, (event, ...args) => ↴)
  78      When  !isTrustedIpcSender(event)
  79        Do  event.preventDefault()
  80        Output  return
  82      Do  handler(event, ...args)
  86  Operation  function createMainWindow(): void
  87    Bind  appIcon = resolveAppIcon()
  88    Do  mainWindow = new BrowserWindow({ icon: appIcon, width: 1380, height: 860, minWidth: 1040, minHeight: 660, frame: false, backgroundColor: "#0D0F12", title: `R&A Studio — ${APP_DISPLAY_VERSION}`, webPreferences: { preload: PRELOAD_PATH, contextIsolation: true, nodeIntegration: false, sandbox: true, webSecurity: true, }, })
 106    Do  mainWindow.webContents.setWindowOpenHandler(() => ({ action: "deny" }))
 107    Do  mainWindow.webContents.on("will-navigate", (event, targetUrl) => ↴)
 108      Bind  allowed = DEV_SERVER_URL ? targetUrl.startsWith(new URL(DEV_SERVER_URL).origin) : targetUrl.startsWith("file://")
 111      When  !allowed
 111        Do  event.preventDefault()
 114    When  DEV_SERVER_URL
 115      Do  void mainWindow.loadURL(DEV_SERVER_URL)
 116    Otherwise
 117      Do  void mainWindow.loadFile(path.join(DIST_DIR, "index.html"))
 120    Do  mainWindow.once("ready-to-show", () => ↴)
 121      Do  console.log(`[Startup] Main window ready after ${Math.round(process.uptime() * 1000)} ms.`)
 124    Do  mainWindow.on("close", (event) => ↴)
 125      When  !isQuitting
 126        Do  event.preventDefault()
 127        Do  mainWindow?.hide()
 132  Operation  function registerIpcHandlers(): void
 133    Do  secureHandle("app:get-version", () => APP_DISPLAY_VERSION)
 134    Do  secureHandle("engine:get-token", () => engineLocalToken)
 135    Do  secureHandle("system:clear-cache", async () => ↴)
 136      Do  await session.defaultSession.clearCache()
 137      Output  { cleared: true, timestamp: Date.now() }
 141    Do  secureHandle("auth:status", () => authVault.getStatus())
 142    Do  secureHandle( "auth:register", (_event, payload: { username: string; password: string; keepSignedIn: boolean }) => authVault.register(payload.username, payload.password, payload.keepSignedIn) )
 147    Do  secureHandle( "auth:login", (_event, payload: { password: string; keepSignedIn: boolean }) => authVault.login(payload.password, payload.keepSignedIn) )
 152    Do  secureHandle("auth:lock", () => authVault.lockAndSignOut())
 154    Do  secureHandle( "auth:update-profile", ( _event, payload: { username?: string; avatarDataUrl?: string | null; bannerDataUrl?: string | null } ) => authVault.updateProfile(payload) )
 162    Do  secureHandle( "auth:change-password", (_event, payload: { currentPassword: string; newPassword: string }) => authVault.changePassword(payload.currentPassword, payload.newPassword) )
 168    Do  secureHandle( "auth:delete-profile", (_event, payload: { currentPassword: string }) => authVault.deleteProfile(payload.currentPassword) )
 173    Do  secureHandle("auth:export", async () => ↴)
 174      Bind  result = await dialog.showSaveDialog({ title: "Export Encrypted R&A Studio Profile", defaultPath: "ra-studio-profile.rastudio", filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }], })
 179      When  result.canceled || !result.filePath
 179        Output  { success: false, canceled: true }
 180      Output  authVault.exportEncryptedProfile(result.filePath)
 183    Do  secureHandle("auth:import", async (_event, payload: { password: string }) => ↴)
 184      Bind  result = await dialog.showOpenDialog({ title: "Import Encrypted R&A Studio Profile", properties: ["openFile"], filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }], })
 189      When  result.canceled || result.filePaths.length === 0
 189        Output  { success: false, canceled: true }
 190      When  !payload || typeof payload.password !== "string" || payload.password.length < 1 || payload.password.length > 1024
 191        Output  { success: false, error: "PASSWORD_REQUIRED" }
 193      Output  authVault.importEncryptedProfile(result.filePaths[0], payload.password)
 196    Do  secureHandle("dialog:select-image", async () => ↴)
 197      Bind  result = await dialog.showOpenDialog({ title: "Select Profile Image", properties: ["openFile"], filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }], })
 202      When  result.canceled || result.filePaths.length === 0
 202        Output  { canceled: true }
 204      Bind  filePath = result.filePaths[0]
 205      Bind  stat = await fsp.stat(filePath)
 206      When  stat.size > MAX_IMAGE_BYTES
 207        Output  { error: "IMAGE_TOO_LARGE" }
 210      Bind  ext = path.extname(filePath).toLowerCase().replace(".", "")
 211      Bind  mime = ext === "png" ? "image/png" : ext === "webp" ? "image/webp" : "image/jpeg"
 212      Bind  data = await fsp.readFile(filePath)
 213      Output  { dataUrl: `data:${mime};base64,${data.toString("base64")}` }
 216    Do  secureHandle("shell:show-in-folder", (_event, targetPath: string) => ↴)
 217      When  typeof targetPath === "string" && targetPath.trim()
 218        Do  shell.showItemInFolder(targetPath)
 219        Output  true
 221      Output  false
 224    Do  secureHandle("dialog:select-folder", async () => ↴)
 225      Bind  result = await dialog.showOpenDialog({ title: "Select Local Repository Folder to Sync", properties: ["openDirectory"], })
 229      When  result.canceled || result.filePaths.length === 0
 229        Output  null
 230      Output  result.filePaths[0]
 233    Do  secureHandle("screen:get-sources", async () => ↴)
 234      Bind  sources = await desktopCapturer.getSources({ types: ["screen", "window"], thumbnailSize: { width: 400, height: 225 }, })
 238      Output  sources.map((src) => ({ id: src.id, name: src.name, thumbnailDataUrl: src.thumbnail.toDataURL(), }))
 246    Do  secureOn("notify:push", (_event, payload: DesktopNotificationPayload) => ↴)
 247      Do  desktopNotifications?.push(payload)
 250    Do  secureOn("notify:empty", () => ↴)
 251      Do  desktopNotifications?.hideIfEmpty()
 254    Do  secureOn("window:minimize", () => mainWindow?.minimize())
 255    Do  secureOn("window:maximize", () => ↴)
 256      When  !mainWindow
 256        Output  return
 257      When  mainWindow.isMaximized()
 257        Do  mainWindow.unmaximize()
 258      Otherwise
 258        Do  mainWindow.maximize()
 260    Do  secureOn("window:close", () => mainWindow?.hide())
 262    Do  secureOn("window:open-studio", () => ↴)
 263      Do  studioTray?.hide()
 264      When  !mainWindow || mainWindow.isDestroyed()
 265        Do  createMainWindow()
 266      Otherwise
 267        Do  mainWindow.show()
 268        Do  mainWindow.focus()
 272    Do  secureOn("app:quit", () => ↴)
 273      Do  isQuitting = true
 274      Do  app.quit()
 277    Do  secureOn("tray:sync-state", (_event, state) => ↴)
 278      Do  studioTray?.sendToPopover("tray:state-updated", state)
 281    Do  secureOn("tray:action", (_event, action: string) => ↴)
 282      When  action === "open-studio"
 283        Do  studioTray?.hide()
 284        Do  mainWindow?.show()
 285        Do  mainWindow?.focus()
 286        Output  return
 288      When  action === "restart"
 289        Do  isQuitting = true
 290        Do  studioTray?.destroy()
 291        Do  desktopNotifications?.destroy()
 292        Do  void sidecar.stop().finally(() => ↴)
 293          Do  app.relaunch()
 294          Do  app.exit(0)
 296        Output  return
 298      When  action === "quit"
 299        Do  isQuitting = true
 300        Do  app.quit()
 301        Output  return
 303      When  mainWindow && !mainWindow.isDestroyed()
 304        Do  mainWindow.webContents.send("studio:tray-action", action)
 309  Do  app.whenReady().then(() => ↴)
 310    Bind  studioRoot = path.resolve(__dirname, "..")
 311    Do  sidecar.start(studioRoot, engineLocalToken)
 313    Do  registerIpcHandlers()
 314    Do  createMainWindow()
 316    Do  studioTray = new CustomStudioTray(PRELOAD_PATH, DIST_DIR, DEV_SERVER_URL)
 317    Do  studioTray.init()
 320    Do  session.defaultSession.setDisplayMediaRequestHandler(async (_request, callback) => ↴)
 321      Attempt
 322        Bind  sources = await desktopCapturer.getSources({ types: ["screen", "window"] })
 323        When  sources.length > 0
 324          Do  callback({ video: sources[0] })
 325        Otherwise
 326          Do  callback({})
 328      Failure
 329        Do  callback({})
 334    Do  desktopNotifications = new DesktopNotificationWindow(PRELOAD_PATH, DIST_DIR, DEV_SERVER_URL)
 336    Do  app.on("activate", () => ↴)
 337      When  !mainWindow || mainWindow.isDestroyed()
 337        Do  createMainWindow()
 338      Otherwise
 338        Do  mainWindow.show()
 342  Do  app.on("before-quit", async (event) => ↴)
 343    Do  isQuitting = true
 344    Do  event.preventDefault()
 345    Do  studioTray?.destroy()
 346    Do  desktopNotifications?.destroy()
 347    Do  await sidecar.stop()
 348    Do  app.exit(0)
~~~~


<a id="entry-4"></a>

### studio-ui/electron/notificationWindow.ts


~~~~text
  18  Bind  OVERLAY_WIDTH = 412
  19  Bind  OVERLAY_HEIGHT = 280
  20  Bind  SCREEN_MARGIN = 16
  21  Bind  IDLE_DESTROY_MS = 8000
  23  Service  DesktopNotificationWindow
  24    Bind  private win: BrowserWindow | null = null
  25    Bind  private ready = false
  26    Bind  private pendingQueue: DesktopNotificationPayload[] = []
  27    Bind  private hideTimer: NodeJS.Timeout | null = null
  28    Bind  private idleDestroyTimer: NodeJS.Timeout | null = null
  30    Bind  private readonly preloadPath: string
  31    Bind  private readonly distDir: string
  32    Bind  private readonly devServerUrl?: string
  34    Operation  constructor(preloadPath: string, distDir: string, devServerUrl?: string)
  35      Do  this.preloadPath = preloadPath
  36      Do  this.distDir = distDir
  37      Do  this.devServerUrl = devServerUrl
  40    Operation  private ensureWindow(): void
  41      When  this.win && !this.win.isDestroyed()
  41        Output  return
  43      Do  this.ready = false
  44      Do  this.win = new BrowserWindow({ width: OVERLAY_WIDTH, height: OVERLAY_HEIGHT, show: false, frame: false, transparent: true, alwaysOnTop: true, skipTaskbar: true, focusable: false, resizable: false, movable: false, minimizable: false, maximizable: false, fullscreenable: false, hasShadow: false, backgroundColor: "#00000000", webPreferences: { preload: this.preloadPath, contextIsolation: true, nodeIntegration: false, sandbox: true, webSecurity: true, }, })
  69      Do  this.win.setAlwaysOnTop(true, "screen-saver")
  70      Do  this.win.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true })
  72      Do  this.win.webContents.on("did-finish-load", () => ↴)
  73        Do  this.ready = true
  74        Repeat  while (this.pendingQueue.length > 0)
  75          Bind  next = this.pendingQueue.shift()
  76          When  next
  76            Do  this.dispatchToWindow(next)
  80      When  this.devServerUrl
  81        Do  void this.win.loadURL(`${this.devServerUrl}/notification.html`)
  82      Otherwise
  83        Do  void this.win.loadFile(path.join(this.distDir, "notification.html"))
  87    Operation  public push(payload: DesktopNotificationPayload): void
  88      When  this.idleDestroyTimer
  89        Do  clearTimeout(this.idleDestroyTimer)
  90        Do  this.idleDestroyTimer = null
  92      When  this.hideTimer
  93        Do  clearTimeout(this.hideTimer)
  94        Do  this.hideTimer = null
  97      Do  this.ensureWindow()
  98      When  !this.ready
  99        Do  this.pendingQueue.push(payload)
 100        Output  return
 102      Do  this.dispatchToWindow(payload)
 105    Operation  private dispatchToWindow(payload: DesktopNotificationPayload): void
 106      When  !this.win || this.win.isDestroyed()
 106        Output  return
 107      Do  this.positionWindow(payload.position)
 108      Do  this.win.setAlwaysOnTop(true, "screen-saver")
 109      When  !this.win.isVisible()
 110        Do  this.win.showInactive()
 112      Do  this.win.webContents.send("notify:show", payload)
 115    Operation  public hideIfEmpty(): void
 116      When  this.hideTimer
 116        Do  clearTimeout(this.hideTimer)
 117      Do  this.hideTimer = setTimeout(() => ↴, 320)
 118        When  this.win && !this.win.isDestroyed() && this.win.isVisible()
 119          Do  this.win.hide()
 122        When  this.idleDestroyTimer
 122          Do  clearTimeout(this.idleDestroyTimer)
 123        Do  this.idleDestroyTimer = setTimeout(() => ↴, IDLE_DESTROY_MS)
 124          Do  this.destroy()
 129    Operation  private positionWindow(position: NotificationPosition): void
 130      When  !this.win
 130        Output  return
 131      Bind  { workArea } = screen.getPrimaryDisplay()
 133      Bind  x = position === "bottom-left" || position === "top-left" ? workArea.x + SCREEN_MARGIN : workArea.x + workArea.width - OVERLAY_WIDTH - SCREEN_MARGIN
 138      Bind  y = position === "top-left" || position === "top-right" ? workArea.y + SCREEN_MARGIN : workArea.y + workArea.height - OVERLAY_HEIGHT - SCREEN_MARGIN
 143      Do  this.win.setPosition(Math.round(x), Math.round(y), false)
 146    Operation  public destroy(): void
 147      When  this.hideTimer
 148        Do  clearTimeout(this.hideTimer)
 149        Do  this.hideTimer = null
 151      When  this.idleDestroyTimer
 152        Do  clearTimeout(this.idleDestroyTimer)
 153        Do  this.idleDestroyTimer = null
 155      When  this.win && !this.win.isDestroyed()
 156        Do  this.win.destroy()
 158      Do  this.win = null
 159      Do  this.ready = false
~~~~


<a id="entry-5"></a>

### studio-ui/electron/preload.ts


~~~~text
  31  Bind  studioBridge = { getVersion: (): Promise<string> => ipcRenderer.invoke("app:get-version"), getEngineToken: (): Promise<string> => ipcRenderer.invoke("engine:get-token"), clearAppCache: (): Promise<{ cleared: boolean; timestamp: number }> => ipcRenderer.invoke("system:clear-cache"), selectFolder: (): Promise<string | null> => ipcRenderer.invoke("dialog:select-folder"), showItemInFolder: (filePath: string): Promise<boolean> => ipcRenderer.invoke("shell:show-in-folder", filePath), selectImage: (): Promise<{ dataUrl?: string; canceled?: boolean; error?: string }> => ipcRenderer.invoke("dialog:select-image"), getScreenSources: (): Promise<Array<{ id: string; name: string; thumbnailDataUrl: string }>> => ipcRenderer.invoke("screen:get-sources"), // Local Encrypted Identity Vault IPC authGetStatus: () => ipcRenderer.invoke("auth:status"), authRegister: (username: string, password: string, keepSignedIn: boolean) => ipcRenderer.invoke("auth:register", { username, password, keepSignedIn }), authLogin: (password: string, keepSignedIn: boolean) => ipcRenderer.invoke("auth:login", { password, keepSignedIn }), authLock: () => ipcRenderer.invoke("auth:lock"), authUpdateProfile: (payload: { username?: string; avatarDataUrl?: string | null; bannerDataUrl?: string | null; }) => ipcRenderer.invoke("auth:update-profile", payload), authChangePassword: (currentPassword: string, newPassword: string) => ipcRenderer.invoke("auth:change-password", { currentPassword, newPassword }), authDeleteProfile: (currentPassword: string) => ipcRenderer.invoke("auth:delete-profile", { currentPassword }), authExportProfile: () => ipcRenderer.invoke("auth:export"), authImportProfile: (password: string) => ipcRenderer.invoke("auth:import", { password }), // External Desktop Overlay Notifications IPC pushDesktopNotification: (payload: DesktopNotificationPayload): void => ipcRenderer.send("notify:push", payload), notifyOverlayEmpty: (): void => ipcRenderer.send("notify:empty"), onDesktopNotification: ( callback: (payload: DesktopNotificationPayload) => void ): (() => void) => ↴, // Window & Tray Controls minimizeWindow: (): void => ipcRenderer.send("window:minimize"), toggleMaximizeWindow: (): void => ipcRenderer.send("window:maximize"), closeWindow: (): void => ipcRenderer.send("window:close"), openStudioWindow: (): void => ipcRenderer.send("window:open-studio"), quitApp: (): void => ipcRenderer.send("app:quit"), syncTrayState: (state: TraySyncPayload): void => ipcRenderer.send("tray:sync-state", state), requestTrayAction: ( action: "toggle-mic" | "create-snapshot" | "open-studio" | "restart" | "quit" ): void => ipcRenderer.send("tray:action", action), onTrayStateUpdate: (callback: (state: TraySyncPayload) => void): (() => void) => ↴, onTrayAction: (callback: (action: string) => void): (() => void) => ↴, onTrayShown: (callback: (timestamp: number) => void): (() => void) => ↴, }
  70    Bind  listener = (_event: Electron.IpcRendererEvent, payload: DesktopNotificationPayload) => callback(payload)
  72    Do  ipcRenderer.on("notify:show", listener)
  73    Output  () => ipcRenderer.removeListener("notify:show", listener)
  89    Bind  listener = (_event: Electron.IpcRendererEvent, state: TraySyncPayload) => callback(state)
  90    Do  ipcRenderer.on("tray:state-updated", listener)
  91    Output  () => ipcRenderer.removeListener("tray:state-updated", listener)
  95    Bind  listener = (_event: Electron.IpcRendererEvent, action: string) => callback(action)
  96    Do  ipcRenderer.on("studio:tray-action", listener)
  97    Output  () => ipcRenderer.removeListener("studio:tray-action", listener)
 101    Bind  listener = (_event: Electron.IpcRendererEvent, ts: number) => callback(ts)
 102    Do  ipcRenderer.on("tray:shown", listener)
 103    Output  () => ipcRenderer.removeListener("tray:shown", listener)
 107  Do  contextBridge.exposeInMainWorld("studioBridge", studioBridge)
~~~~


<a id="entry-6"></a>

### studio-ui/electron/sidecar.ts


~~~~text
   7  Service  EngineSidecar
   8    Bind  private child: ChildProcess | null = null
   9    Bind  private goCoreChild: ChildProcess | null = null
  10    Bind  private isStopping = false
  11    Bind  private engineRestartTimer: ReturnType<typeof setTimeout> | null = null
  12    Bind  private engineRestartAttempts = 0
  13    Bind  private goCoreStartTimer: ReturnType<typeof setTimeout> | null = null
  14    Bind  private stopEngineMonitor: (() => void) | null = null
  16    Operation  public start(appRootDir: string, engineLocalToken: string): void
  17      Do  this.startGoCore(appRootDir)
  18      Do  this.startEngine(appRootDir, engineLocalToken)
  21    Operation  private startGoCore(appRootDir: string): void
  22      When  this.goCoreStartTimer || this.goCoreChild
  22        Output  return
  23      Do  this.goCoreStartTimer = setTimeout(() => ↴, 1000)
  24        Do  this.goCoreStartTimer = null
  25        When  !this.isStopping
  25          Do  this.launchGoCore(appRootDir)
  29    Operation  private launchGoCore(appRootDir: string): void
  31      Bind  goExe = app.isPackaged ? path.join(process.resourcesPath, "go-core", "ra-core.exe") : path.resolve(appRootDir, "..", "go-core", "bin", "ra-core.exe")
  35      When  !fs.existsSync(goExe)
  36        Do  console.log(`[Sidecar] Optional Go Core binary not found at ${goExe}. Running in Node Engine mode.`)
  37        Output  return
  40      Do  console.log(`[Sidecar] Launching Go Core performance sidecar: ${goExe}`)
  41      Do  this.goCoreChild = spawn(goExe, [], { cwd: path.dirname(goExe), stdio: ["ignore", "pipe", "pipe"], windowsHide: true, env: { ...process.env, RA_CORE_PORT: process.env.RA_CORE_PORT || "8766", RA_CORE_TAILSCALE_POLL: "off", }, })
  52      Do  this.goCoreChild.stdout?.on("data", (chunk: Buffer) => ↴)
  53        Do  process.stdout.write(`[GoCore] ${chunk.toString()}`)
  56      Do  this.goCoreChild.stderr?.on("data", (chunk: Buffer) => ↴)
  57        Do  process.stderr.write(`[GoCore:err] ${chunk.toString()}`)
  60      Do  this.goCoreChild.on("exit", (code, signal) => ↴)
  61        Do  console.log(`[Sidecar] Go Core exited (code=${code}, signal=${signal})`)
  62        Do  this.goCoreChild = null
  65      Do  this.goCoreChild.on("error", (err) => ↴)
  66        Do  console.warn("[Sidecar] Failed to spawn Go Core:", err.message)
  67        Do  this.goCoreChild = null
  71    Operation  private startEngine(appRootDir: string, engineLocalToken: string): void
  72      When  this.child
  72        Output  return
  74      Bind  command: string
  75      Bind  args: string[]
  76      Bind  cwd: string
  78      When  app.isPackaged
  79        Bind  bundledExe = path.join(process.resourcesPath, "engine", "ra-studio-engine.exe")
  80        When  !fs.existsSync(bundledExe)
  81          Do  console.warn(`[Sidecar] Bundled engine binary not found at ${bundledExe}.`)
  82          Output  return
  84        Do  command = bundledExe
  85        Do  args = []
  86        Do  cwd = path.dirname(bundledExe)
  87        Do  console.log(`[Sidecar] Launching standalone engine binary: ${bundledExe}`)
  88      Otherwise
  89        Bind  engineDir = path.resolve(appRootDir, "..", "engine")
  90        Bind  builtEntry = path.join(engineDir, "dist", "index.js")
  91        Bind  sourceEntry = path.join(engineDir, "src", "index.ts")
  93        When  !fs.existsSync(engineDir)
  94          Do  console.warn(`[Sidecar] Engine directory not found at ${engineDir}. Skipping auto-spawn.`)
  95          Output  return
  98        Bind  isWin = process.platform === "win32"
  99        Do  cwd = engineDir
 101        When  fs.existsSync(builtEntry)
 102          Do  command = "node"
 103          Do  args = [builtEntry]
 104          Do  console.log(`[Sidecar] Launching compiled engine: ${builtEntry}`)
 105        Otherwise
 105          When  fs.existsSync(sourceEntry)
 108            Bind  tsxCli = path.resolve(engineDir, "node_modules", "tsx", "dist", "cli.mjs")
 109            When  !fs.existsSync(tsxCli)
 110              Do  console.warn(`[Sidecar] Local tsx runtime not found at ${tsxCli}. Run npm install in the engine folder.`)
 111              Output  return
 113            Do  command = process.execPath
 114            Do  args = [tsxCli, sourceEntry]
 115            Do  console.log(`[Sidecar] Launching TypeScript engine without a shell: ${sourceEntry}`)
 116          Otherwise
 117            Do  console.warn("[Sidecar] No engine entry file found.")
 118            Output  return
 122      When  this.engineRestartTimer
 122        Output  return
 123      Do  this.isStopping = false
 124      Bind  environment = { ...process.env }
 125      When  !app.isPackaged && command === process.execPath
 126        Do  environment.ELECTRON_RUN_AS_NODE = "1"
 128      Bind  launch = () => spawn(command, args, { cwd, stdio: ["ignore", "pipe", "pipe"], windowsHide: true, env: { ...environment, ENGINE_PORT: process.env.ENGINE_PORT || "8765", ENGINE_LOCAL_TOKEN: engineLocalToken, RA_CORE_PORT: process.env.RA_CORE_PORT || "8766", }, })
 140      Do  this.superviseEngine(launch)
 143    Operation  private superviseEngine(launch: () => ChildProcess): void
 144      Bind  startedAt = performance.now()
 145      Bind  child: ChildProcess
 146      Attempt
 147        Do  child = launch()
 148      Failure  error
 149        Do  console.error("[Sidecar] Could not launch the engine:", error)
 150        Do  this.retryEngine(launch)
 151        Output  return
 153      Do  this.child = child
 154      Bind  port = Number(process.env.ENGINE_PORT || 8765)
 155      Bind  readyAt: number | undefined
 156      Do  this.stopEngineMonitor = monitorEngine(child, port, () => ↴, (reason) => ↴)
 157        Do  readyAt = performance.now()
 158        Do  console.log(`[Sidecar] Engine ready after ${Math.round(readyAt - startedAt)} ms.`)
 160        When  this.child !== child || this.isStopping
 160          Output  return
 161        Do  console.warn(`[Sidecar] Restarting unresponsive engine (${reason}).`)
 162        Do  child.kill("SIGKILL")
 165      Do  child.stdout?.on("data", (chunk: Buffer) => ↴)
 166        Do  process.stdout.write(`[Engine] ${chunk.toString()}`)
 169      Do  child.stderr?.on("data", (chunk: Buffer) => ↴)
 170        Do  process.stderr.write(`[Engine:err] ${chunk.toString()}`)
 173      Do  child.on("error", (err) => ↴)
 174        Do  console.error("[Sidecar] Engine process error:", err.message)
 177      Do  child.once("close", (code, signal) => ↴)
 178        Do  console.log(`[Sidecar] Engine closed (code=${code}, signal=${signal})`)
 179        When  this.child !== child || this.isStopping
 179          Output  return
 180        Do  this.child = null
 181        Do  this.stopEngineMonitor = null
 182        When  readyAt !== undefined && performance.now() - readyAt >= 60_000
 182          Do  this.engineRestartAttempts = 0
 184        Do  this.retryEngine(launch)
 188    Operation  private retryEngine(launch: () => ChildProcess): void
 189      When  this.isStopping
 189        Output  return
 190      When  this.engineRestartAttempts >= 3
 191        Do  console.error("[Sidecar] Engine restart limit reached.")
 192        Output  return
 195      Bind  delay = 1000 * 2 ** this.engineRestartAttempts
 196      Do  this.engineRestartAttempts += 1
 197      Do  console.warn(`[Sidecar] Restarting engine in ${delay}ms.`)
 198      Do  this.engineRestartTimer = setTimeout(() => ↴, delay)
 199        Do  this.engineRestartTimer = null
 200        When  !this.isStopping
 200          Do  this.superviseEngine(launch)
 204    Operation  private stopProcess(proc: ChildProcess | null): Promise<void>
 205      Output  new Promise((resolve) => ↴)
 206        When  !proc || proc.killed
 207          Output  resolve()
 210        Bind  killTimer = setTimeout(() => ↴, 1800)
 211          Attempt
 212            When  process.platform === "win32" && proc.pid
 213              Do  spawn("taskkill", ["/pid", String(proc.pid), "/T", "/F"], { windowsHide: true })
 214            Otherwise
 215              Do  proc.kill("SIGKILL")
 217          Failure
 220          Do  resolve()
 223        Do  proc.once("exit", () => ↴)
 224          Do  clearTimeout(killTimer)
 225          Do  resolve()
 228        Attempt
 229          Do  proc.kill("SIGTERM")
 230        Failure
 231          Do  clearTimeout(killTimer)
 232          Do  resolve()
 237    Operation  public async stop(): Promise<void>
 238      Do  this.isStopping = true
 239      When  this.engineRestartTimer
 239        Do  clearTimeout(this.engineRestartTimer)
 240      Do  this.engineRestartTimer = null
 241      Do  this.engineRestartAttempts = 0
 242      When  this.goCoreStartTimer
 242        Do  clearTimeout(this.goCoreStartTimer)
 243      Do  this.goCoreStartTimer = null
 244      Do  this.stopEngineMonitor?.()
 245      Do  this.stopEngineMonitor = null
 246      Bind  eng = this.child
 247      Bind  goProc = this.goCoreChild
 248      Do  this.child = null
 249      Do  this.goCoreChild = null
 250      Do  await Promise.all([this.stopProcess(eng), this.stopProcess(goProc)])
~~~~


<a id="entry-7"></a>

### studio-ui/electron/trayWindow.ts


~~~~text
   6  Bind  POPOVER_WIDTH = 328
   7  Bind  POPOVER_HEIGHT = 432
   9  Service  CustomStudioTray
  10    Bind  private tray: Tray | null = null
  11    Bind  private popover: BrowserWindow | null = null
  12    Bind  private readonly preloadPath: string
  13    Bind  private readonly devServerUrl?: string
  14    Bind  private readonly distDir: string
  16    Operation  constructor(preloadPath: string, distDir: string, devServerUrl?: string)
  17      Do  this.preloadPath = preloadPath
  18      Do  this.distDir = distDir
  19      Do  this.devServerUrl = devServerUrl
  22    Operation  public init(): void
  23      Bind  icon = nativeImage.createFromDataURL(TRAY_ICON_DATA_URL).resize({ width: 18, height: 18, })
  28      Do  this.tray = new Tray(icon)
  29      Do  this.tray.setToolTip("R&A Studio — 1.0.0-alpha.3")
  33      Do  this.tray.on("click", () => this.togglePopover())
  34      Do  this.tray.on("right-click", () => this.togglePopover())
  36      Do  this.createPopoverWindow()
  39    Operation  private createPopoverWindow(): void
  40      Do  this.popover = new BrowserWindow({ width: POPOVER_WIDTH, height: POPOVER_HEIGHT, show: false, frame: false, transparent: true, resizable: false, movable: false, minimizable: false, maximizable: false, fullscreenable: false, skipTaskbar: true, alwaysOnTop: true, hasShadow: false, backgroundColor: "#00000000", webPreferences: { preload: this.preloadPath, contextIsolation: true, nodeIntegration: false, sandbox: true, webSecurity: true, }, })
  64      When  this.devServerUrl
  65        Do  void this.popover.loadURL(`${this.devServerUrl}/tray.html`)
  66      Otherwise
  67        Do  void this.popover.loadFile(path.join(this.distDir, "tray.html"))
  70      Do  this.popover.on("blur", () => ↴)
  71        When  this.popover && !this.popover.webContents.isDevToolsOpened()
  72          Do  this.popover.hide()
  77    Operation  public togglePopover(): void
  78      When  !this.popover || this.popover.isDestroyed()
  79        Do  this.createPopoverWindow()
  81      When  !this.popover
  81        Output  return
  83      When  this.popover.isVisible()
  84        Do  this.popover.hide()
  85        Output  return
  88      Do  this.positionPopoverNearTray()
  89      Do  this.popover.show()
  90      Do  this.popover.focus()
  91      Do  this.popover.webContents.send("tray:shown", Date.now())
  94    Operation  public hide(): void
  95      When  this.popover && this.popover.isVisible()
  96        Do  this.popover.hide()
 100    Operation  public sendToPopover(channel: string, payload: unknown): void
 101      When  this.popover && !this.popover.isDestroyed()
 102        Do  this.popover.webContents.send(channel, payload)
 106    Operation  private positionPopoverNearTray(): void
 107      When  !this.tray || !this.popover
 107        Output  return
 109      Bind  trayBounds = this.tray.getBounds()
 110      Bind  display = screen.getDisplayNearestPoint({ x: trayBounds.x, y: trayBounds.y, })
 114      Bind  workArea = display.workArea
 117      Bind  x = Math.round(trayBounds.x + trayBounds.width / 2 - POPOVER_WIDTH / 2)
 118      Do  x = Math.max(workArea.x + 10, Math.min(x, workArea.x + workArea.width - POPOVER_WIDTH - 10))
 121      Bind  isTopBar = trayBounds.y < workArea.y + workArea.height / 2
 122      Bind  y = isTopBar ? Math.round(trayBounds.y + trayBounds.height + 8) : Math.round(trayBounds.y - POPOVER_HEIGHT - 8)
 126      Do  y = Math.max(workArea.y + 10, Math.min(y, workArea.y + workArea.height - POPOVER_HEIGHT - 10))
 128      Do  this.popover.setPosition(x, y, false)
 131    Operation  public destroy(): void
 132      When  this.popover && !this.popover.isDestroyed()
 133        Do  this.popover.destroy()
 135      Do  this.popover = null
 136      When  this.tray && !this.tray.isDestroyed()
 137        Do  this.tray.destroy()
 139      Do  this.tray = null
~~~~


<a id="entry-8"></a>

### studio-ui/src/main.tsx


~~~~text
   6  Do  ReactDOM.createRoot(document.getElementById("root")!).render( 〈view〉 )
~~~~


<a id="entry-9"></a>

### studio-ui/src/notification-main.tsx


~~~~text
   6  Do  ReactDOM.createRoot(document.getElementById("notification-root")!).render( 〈view〉 )
~~~~


<a id="entry-10"></a>

### studio-ui/src/trayMain.tsx


~~~~text
   6  Do  ReactDOM.createRoot(document.getElementById("tray-root")!).render( 〈view〉 )
~~~~


<a id="entry-11"></a>

### studio-ui/src/components/ActiveCallFloatingBar.tsx


~~~~text
  30  Operation  function formatDuration(startedAt: number | null, now: number): string
  31    When  !startedAt
  31      Output  "00:00"
  32    Bind  totalSec = Math.max(0, Math.floor((now - startedAt) / 1000))
  33    Bind  mins = Math.floor(totalSec / 60)
  34    Bind  secs = totalSec % 60
  35    Output  `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`
  38  Bind  ActiveCallFloatingBar: React.FC<ActiveCallFloatingBarProps> = React.memo( ({ visible, callStartedAt, username, avatarDataUrl, connectedPeer, localSpeaking, micMuted, deafened, onToggleMic, onToggleDeafen, onReturnToCall, onHangup, }) => ↴ )
  53    Bind  { t } = useI18n()
  54    Bind  [now, setNow] = useState(Date.now())
  56    Do  useEffect(() => ↴, [callStartedAt, visible])
  57      When  !visible || !callStartedAt
  57        Output  return
  58      Do  setNow(Date.now())
  59      Bind  timer = window.setInterval(() => setNow(Date.now()), 1000)
  60      Output  () => window.clearInterval(timer)
  63    Bind  peerName = connectedPeer?.displayName || connectedPeer?.hostName || ""
~~~~

Control events in visual order

~~~~text
152 button · onClick → {onToggleMic}
165 button · onClick → {onToggleDeafen}
182 button · onClick → {onReturnToCall}
191 button · onClick → {onHangup}
~~~~


<a id="entry-12"></a>

### studio-ui/src/components/App.tsx


~~~~text
  32  Bind  ONBOARDING_STORAGE_KEY = "ra_studio_onboarding_done_v2"
  33  Bind  NOTIF_SETTINGS_KEY = "ra_studio_notif_settings_v1"
  34  Bind  FLOATING_CALL_BAR_KEY = "ra_studio_show_floating_call_bar_v1"
  36  Bind  DEFAULT_NOTIF_SETTINGS: NotificationSettings = { position: "bottom-right", soundPreset: "cyber-chime", accentColor: "cyan", }
  42  Operation  function loadNotifSettings(): NotificationSettings
  43    Attempt
  44      Bind  raw = localStorage.getItem(NOTIF_SETTINGS_KEY)
  45      When  !raw
  45        Output  DEFAULT_NOTIF_SETTINGS
  46      Output  { ...DEFAULT_NOTIF_SETTINGS, ...JSON.parse(raw) }
  47    Failure
  48      Output  DEFAULT_NOTIF_SETTINGS
  52  Bind  StudioShell: React.FC = () => ↴
  53    Bind  { language, setLanguage, t } = useI18n()
  54    Bind  { themeMode, setThemeMode, cycleTheme } = useSystemTheme()
  55    Bind  auth = useAuthVault()
  57    Bind  identity = auth.status.identity
  58    Bind  username = identity?.username || "R&A User"
  59    Bind  studio = useStudioEngine(username, themeMode, language)
  61    Bind  [activeNav, setActiveNav] = useState<NavCategory>("workspace")
  62    Bind  [settingsTab, setSettingsTab] = useState<SettingsCategory>("general")
  63    Bind  [sidebarCollapsed, setSidebarCollapsed] = useState(false)
  66    Bind  [tourOpen, setTourOpen] = useState(false)
  67    Bind  [tourProgress, setTourProgress] = useState<OnboardingProgress>({ createdCard: false, movedToInProgress: false, openedSearch: false, })
  74    Bind  [showFloatingCallBar, setShowFloatingCallBar] = useState<boolean>(() => ↴)
  75      Attempt
  76        Bind  saved = localStorage.getItem(FLOATING_CALL_BAR_KEY)
  77        Output  saved === null ? true : saved === "1"
  78      Failure
  79        Output  true
  83    Bind  toggleFloatingCallBar = useCallback(() => ↴, [])
  84      Do  setShowFloatingCallBar((prev) => ↴)
  85        Bind  next = !prev
  86        Attempt
  87          Do  localStorage.setItem(FLOATING_CALL_BAR_KEY, next ? "1" : "0")
  88        Failure
  91        Output  next
  96    Bind  [diagnosticLogs, setDiagnosticLogs] = useState<DiagnosticLogEntry[]>(() => [ { id: `log-boot-${Date.now()}`, level: "info", source: "System", message: "R&A Studio initialized", timestamp: Date.now(), }, ])
 106    Bind  appendDiagLog = useCallback( ( source: DiagnosticLogEntry["source"], level: DiagnosticLogEntry["level"], message: string ) => ↴, [] )
 112      Do  setDiagnosticLogs((prev) => [ { id: `log-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, source, level, message, timestamp: Date.now(), }, ...prev.slice(0, 99), ])
 127    Bind  [notifSettings, setNotifSettings] = useState<NotificationSettings>(() => loadNotifSettings())
 128    Bind  [browserFallbackToasts, setBrowserFallbackToasts] = useState<StudioToast[]>([])
 130    Bind  updateNotifSettings = useCallback((patch: Partial<NotificationSettings>) => ↴, [])
 131      Do  setNotifSettings((prev) => ↴)
 132        Bind  next = { ...prev, ...patch }
 133        Attempt
 134          Do  localStorage.setItem(NOTIF_SETTINGS_KEY, JSON.stringify(next))
 135        Failure
 138        Output  next
 142    Bind  pushDesktopAlert = useCallback( (title: string, detail?: string, variant: "info" | "success" | "error" = "info") => ↴, [language, notifSettings] )
 144      Bind  id = `hud-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`
 146      When  window.studioBridge
 147        Do  window.studioBridge.pushDesktopNotification({ id, title, detail, variant, position: notifSettings.position, accentColor: notifSettings.accentColor, soundPreset: notifSettings.soundPreset, language, durationMs: 4800, })
 158        Output  return
 162      Do  setBrowserFallbackToasts((prev) => [...prev.slice(-2), { id, title, detail, variant }])
 163      Do  playNotificationPreset(notifSettings.soundPreset)
 164      Do  window.setTimeout(() => ↴, 4500)
 165        Do  setBrowserFallbackToasts((prev) => prev.filter((item) => item.id !== id))
 171    Do  useEffect(() => ↴, [appendDiagLog, studio.engineOnline])
 172      Do  appendDiagLog( "Engine", studio.engineOnline ? "success" : "warn", studio.engineOnline ? "Connected to local Studio Engine (:8765)" : "Studio Engine disconnected" )
 179    Do  useEffect(() => ↴, [appendDiagLog, studio.selfPeer?.tailscaleIp, studio.tailscaleConnected])
 180      Do  appendDiagLog( "Tailscale", studio.tailscaleConnected ? "success" : "warn", studio.tailscaleConnected ? `Tailscale mesh active (${studio.selfPeer?.tailscaleIp || "online"})` : "Tailscale mesh offline" )
 189    Bind  lastConflictTs = useRef<number>(0)
 190    Do  useEffect(() => ↴, [pushDesktopAlert, studio.syncConflicts])
 191      Bind  latest = studio.syncConflicts[0]
 192      When  !latest || latest.detectedAt === lastConflictTs.current
 192        Output  return
 193      Do  lastConflictTs.current = latest.detectedAt
 194      Do  pushDesktopAlert("Sync conflict — local file preserved", latest.relativePath + " · remote changes from " + latest.originHost + " were not applied.", "error")
 198    Bind  lastSnapTs = useRef<number>(0)
 199    Do  useEffect(() => ↴, [pushDesktopAlert, studio.lastSnapshot, t])
 200      When  studio.lastSnapshot && studio.lastSnapshot.timestamp !== lastSnapTs.current
 201        Do  lastSnapTs.current = studio.lastSnapshot.timestamp
 202        When  studio.lastSnapshot.success
 203          Do  pushDesktopAlert(t("toastSnapshotSaved"), studio.lastSnapshot.fileName, "success")
 204        Otherwise
 205          Do  pushDesktopAlert(studio.lastSnapshot.error || "Snapshot error", undefined, "error")
 211    Do  useEffect(() => ↴, [pushDesktopAlert, studio.popoutPeer, t])
 212      When  studio.popoutPeer
 213        Do  pushDesktopAlert( t("peerOnlineTitle"), `${studio.popoutPeer.displayName || studio.popoutPeer.hostName} · ${studio.popoutPeer.tailscaleIp}`, "info" )
 222    Do  useEffect(() => ↴, [identity])
 223      When  identity && !localStorage.getItem(ONBOARDING_STORAGE_KEY)
 224        Bind  timer = window.setTimeout(() => ↴, 350)
 225          Do  setTourProgress({ createdCard: false, movedToInProgress: false, openedSearch: false })
 226          Do  setTourOpen(true)
 228        Output  () => window.clearTimeout(timer)
 232    Bind  finishTour = useCallback(() => ↴, [])
 233      Do  localStorage.setItem(ONBOARDING_STORAGE_KEY, "1")
 234      Do  setTourOpen(false)
 235      Do  setActiveNav("workspace")
 238    Bind  replayTour = useCallback(() => ↴, [])
 239      Do  setTourProgress({ createdCard: false, movedToInProgress: false, openedSearch: false })
 240      Do  setActiveNav("workspace")
 241      Do  setTourOpen(true)
 244    Bind  handleUpsertCard = useCallback( (card: BoardCard) => ↴, [studio, tourOpen] )
 246      Do  studio.upsertCard(card)
 247      When  tourOpen
 248        Do  setTourProgress((prev) => ({ ...prev, createdCard: true }))
 254    Bind  handleMoveCard = useCallback( (cardId: string, targetColumn: BoardColumnId) => ↴, [studio, tourOpen] )
 256      Do  studio.moveCard(cardId, targetColumn)
 257      When  tourOpen && targetColumn === "in_progress"
 258        Do  setTourProgress((prev) => ({ ...prev, movedToInProgress: true }))
 264    Bind  handleSearchOpened = useCallback(() => ↴, [tourOpen])
 265      When  tourOpen
 266        Do  setTourProgress((prev) => ({ ...prev, openedSearch: true }))
 270    Bind  handleNavigate = useCallback((nav: NavCategory, tab?: SettingsCategory) => ↴, [])
 271      Do  setActiveNav(nav)
 272      When  tab
 272        Do  setSettingsTab(tab)
 275    When  auth.loading
 279    When  !identity
 290    Bind  activeScreenStream = studio.rtc.remoteScreenStream || studio.rtc.localScreenPreview
 291    Bind  isLocalScreenPreview = !studio.rtc.remoteScreenStream && Boolean(studio.rtc.localScreenPreview)
 293    Bind  viewClass = (nav: NavCategory) => `absolute inset-0 w-full h-full ${activeNav === nav ? "z-10 pointer-events-auto" : "z-0 pointer-events-none"}`
 551  Bind  App: React.FC = () => ( 〈view〉 )
~~~~

Control events in visual order

~~~~text
283 AuthGate · onRegister → {auth.register}
284 AuthGate · onLogin → {auth.login}
285 AuthGate · onImportProfile → {auth.importProfile}
303 TopBar · onNavigate → {handleNavigate}
304 TopBar · onCreateSnapshot → {studio.createSnapshot}
305 TopBar · onToggleMic → {studio.rtc.toggleMicMute}
306 TopBar · onCycleTheme → {cycleTheme}
307 TopBar · onToggleLanguage → {() => setLanguage(language === "he" ? "en" : "he")}
308 TopBar · onLockStudio → {() => void auth.lock()}
309 TopBar · onSearchOpened → {handleSearchOpened}
315 NavSidebar · onSelectNav → {setActiveNav}
317 NavSidebar · onToggleCollapse → {() => setSidebarCollapsed((prev) => !prev)}
321 NavSidebar · onLock → {() => void auth.lock()}
337 WorkspaceView · onUpsertCard → {handleUpsertCard}
338 WorkspaceView · onMoveCard → {handleMoveCard}
339 WorkspaceView · onDeleteCard → {studio.deleteCard}
340 WorkspaceView · onSendMessage → {studio.sendChatMessage}
355 LiveSyncView · onSelectFolder → {() => void studio.selectWatchedFolder()}
356 LiveSyncView · onCreateSnapshot → {studio.createSnapshot}
374 VoiceScreenView · onOpenNetworkSettings → {() => handleNavigate("settings", "network")}
386 VoiceScreenView · onRefreshPeers → {studio.refreshPeers}
387 VoiceScreenView · onConnectPeer → {(peer) => { studio.connectPeer(peer); pushDesktopAlert(t("toastPeerConnected"), peer.displayName || peer.hostName, "success"); }}
391 VoiceScreenView · onDisconnectPeer → {() => { studio.disconnectPeer(); pushDesktopAlert(t("toastPeerDisconnected"), undefined, "info"); }}
395 VoiceScreenView · onStartVoice → {() => void studio.rtc.startVoice()}
396 VoiceScreenView · onStopVoice → {studio.rtc.stopVoice}
397 VoiceScreenView · onToggleMic → {studio.rtc.toggleMicMute}
398 VoiceScreenView · onToggleDeafen → {studio.rtc.toggleDeafen}
399 VoiceScreenView · onStartScreenShare → {(sourceId) => void studio.rtc.startScreenShare(sourceId)}
400 VoiceScreenView · onStopScreenShare → {studio.rtc.stopScreenShare}
414 CodeVaultView · onUpsertSnippet → {studio.upsertVaultSnippet}
415 CodeVaultView · onDeleteSnippet → {studio.deleteVaultSnippet}
429 SnapshotsTimelineView · onCreateSnapshot → {studio.createSnapshot}
430 SnapshotsTimelineView · onUpdateNote → {studio.updateSnapshotNote}
453 SettingsView · onSelectTab → {setSettingsTab}
455 SettingsView · onSetThemeMode → {setThemeMode}
457 SettingsView · onUpdateNotifSettings → {updateNotifSettings}
458 SettingsView · onSendTestNotification → {() => pushDesktopAlert(t("testToastTitle"), t("testToastMessage"), "info") }
462 SettingsView · onUpdateProfile → {auth.updateProfile}
463 SettingsView · onChangePassword → {auth.changePassword}
464 SettingsView · onDeleteProfile → {auth.deleteProfile}
468 SettingsView · onChangePollInterval → {studio.updatePollInterval}
470 SettingsView · onToggleLowResource → {() => studio.setLowResourceMode((prev) => !prev)}
471 SettingsView · onExportProfile → {auth.exportProfile}
472 SettingsView · onImportProfile → {auth.importProfile}
473 SettingsView · onLockAndSignOut → {() => void auth.lock()}
475 SettingsView · onToggleFloatingCallBar → {toggleFloatingCallBar}
476 SettingsView · onReplayOnboarding → {replayTour}
495 DiagnosticsView · onClearLogs → {() => setDiagnosticLogs([])}
496 DiagnosticsView · onCacheCleared → {() => appendDiagLog("System", "success", "Application cache cleared by user") }
507 PeerPopoutToast · onConnect → {(peer) => { studio.connectPeer(peer); setActiveNav("comms"); pushDesktopAlert(t("toastPeerConnected"), peer.displayName || peer.hostName, "success"); }}
512 PeerPopoutToast · onDismiss → {studio.dismissPopout}
519 ToastContainer · onDismiss → {(id) => setBrowserFallbackToasts((prev) => prev.filter((item) => item.id !== id))}
533 ActiveCallFloatingBar · onToggleMic → {studio.rtc.toggleMicMute}
534 ActiveCallFloatingBar · onToggleDeafen → {studio.rtc.toggleDeafen}
535 ActiveCallFloatingBar · onReturnToCall → {() => setActiveNav("comms")}
536 ActiveCallFloatingBar · onHangup → {studio.rtc.stopVoice}
543 OnboardingTour · onSelectNav → {setActiveNav}
544 OnboardingTour · onStepCompleteSound → {() => playNotificationPreset(notifSettings.soundPreset)}
545 OnboardingTour · onFinish → {finishTour}
~~~~


<a id="entry-13"></a>

### studio-ui/src/components/AuthGate.tsx


~~~~text
  34  Bind  FlagIL: React.FC = () => ( 〈view〉 )
  48  Bind  FlagUS: React.FC = () => ( 〈view〉 )
  64  Bind  LANGUAGE_OPTIONS: Array<{ value: Language; label: string; flag: React.ReactNode }> = [ { value: "he", label: "עברית", flag: 〈view〉 }, { value: "en", label: "English", flag: 〈view〉 }, ]
  69  Bind  AuthGate: React.FC<AuthGateProps> = ({ status, onRegister, onLogin, onImportProfile, }) => ↴
  75    Bind  { language, setLanguage, t } = useI18n()
  76    Bind  [username, setUsername] = useState(status.savedUsername || "")
  77    Bind  [password, setPassword] = useState("")
  78    Bind  [showPassword, setShowPassword] = useState(false)
  79    Bind  [keepSignedIn, setKeepSignedIn] = useState(true)
  80    Bind  [submitting, setSubmitting] = useState(false)
  81    Bind  [error, setError] = useState<string | null>(null)
  82    Bind  [langMenuOpen, setLangMenuOpen] = useState(false)
  83    Bind  langMenuRef = useRef<HTMLDivElement | null>(null)
  85    Bind  isReturning = status.hasVault && Boolean(status.savedUsername)
  86    Bind  isRtl = language === "he"
  87    Bind  selectedLang = LANGUAGE_OPTIONS.find((opt) => opt.value === language) ?? LANGUAGE_OPTIONS[0]
  89    Do  useEffect(() => ↴, [langMenuOpen])
  90      When  !langMenuOpen
  90        Output  return
  91      Bind  handleOutside = (e: MouseEvent) => ↴
  92        When  langMenuRef.current && !langMenuRef.current.contains(e.target as Node)
  93          Do  setLangMenuOpen(false)
  96      Do  document.addEventListener("mousedown", handleOutside)
  97      Output  () => document.removeEventListener("mousedown", handleOutside)
 100    Bind  handleSubmit = async (e: React.FormEvent) => ↴
 101      Do  e.preventDefault()
 102      Do  setError(null)
 104      When  !isReturning && username.trim().length < 2
 105        Do  setError(t("usernameTooShort"))
 106        Output  return
 108      When  !isReturning && password.length < 12
 109        Do  setError(t("passwordTooShort"))
 110        Output  return
 113      Do  setSubmitting(true)
 114      Attempt
 115        Bind  res = isReturning ? await onLogin(password, keepSignedIn) : await onRegister(username.trim(), password, keepSignedIn)
 119        When  !res.success
 120          When  res.error === "RATE_LIMITED" && res.retryAfterSec
 121            Do  setError(`${t("rateLimitedPrefix")} ${res.retryAfterSec} ${t("secondsSuffix")}`)
 122          Otherwise
 123            Do  setError(t("invalidPassword"))
 126      Always
 127        Do  setSubmitting(false)
 131    Bind  handleImport = async () => ↴
 132      Do  setError(null)
 133      Bind  res = await onImportProfile()
 134      When  !res.canceled && !res.success
 135        Do  setError(t("importFailed"))
~~~~

Control events in visual order

~~~~text
150 button · onClick → {() => window.studioBridge?.minimizeWindow()}
158 button · onClick → {() => window.studioBridge?.toggleMaximizeWindow()}
166 button · onClick → {() => window.studioBridge?.quitApp()}
204 motion.form · onSubmit → {(e) => void handleSubmit(e)}
242 input · onChange → {(e) => setUsername(e.target.value)}
259 input · onChange → {(e) => setPassword(e.target.value)}
267 button · onClick → {() => setShowPassword((prev) => !prev)}
279 button · onClick → {() => setKeepSignedIn((prev) => !prev)}
317 button · onClick → {() => void handleImport()}
345 button · onClick → {() => { setLanguage(opt.value); setLangMenuOpen(false); }}
369 button · onClick → {() => setLangMenuOpen((prev) => !prev)}
~~~~


<a id="entry-14"></a>

### studio-ui/src/components/CallCameraVideo.tsx


~~~~text
   3  Bind  cameraLabels = { en: { start: "Turn camera on", stop: "Turn camera off", busy: "Starting camera", unavailable: "Camera requires an active call with an updated peer", failed: "Video could not start or stay connected. Check camera access and try again.", local: "Your camera", remote: "Teammate’s camera", }, he: { start: "הפעל מצלמה", stop: "כבה מצלמה", busy: "המצלמה נפתחת", unavailable: "המצלמה זמינה בשיחה פעילה כשלשני הצדדים יש גרסה מעודכנת", failed: "לא הצלחנו להפעיל את הווידאו או לשמור על החיבור. בדקו את הרשאות המצלמה ונסו שוב.", local: "המצלמה שלך", remote: "המצלמה של העמית", }, }
  24  Operation  export function CallCameraVideo({ stream, label, local }: { stream: MediaStream; label: string; local?: boolean })
  25    Bind  videoRef = useRef<HTMLVideoElement>(null)
  26    Do  useEffect(() => ↴, [stream])
  27      Bind  video = videoRef.current
  28      When  !video
  28        Output  return
  29      Do  video.srcObject = stream
  30      Output  () => ↴
  30        Do  video.srcObject = null
~~~~


<a id="entry-15"></a>

### studio-ui/src/components/CommandSearchModal.tsx


~~~~text
  40  Bind  CommandSearchModal: React.FC<CommandSearchModalProps> = ({ open, onClose, cards, activities, onNavigate, onCreateSnapshot, onToggleMic, onCycleTheme, onToggleLanguage, onLockStudio, }) => ↴
  52    Bind  { t } = useI18n()
  53    Bind  [query, setQuery] = useState("")
  54    Bind  [activeIndex, setActiveIndex] = useState(0)
  56    Do  useEffect(() => ↴, [open])
  57      When  open
  58        Do  setQuery("")
  59        Do  setActiveIndex(0)
  63    Bind  allItems = useMemo<SearchResultItem[]>(() => ↴, [ activities, cards, onCreateSnapshot, onCycleTheme, onLockStudio, onNavigate, onToggleLanguage, onToggleMic, t, ])
  64      Bind  items: SearchResultItem[] = [ // Quick Actions { id: "act-snapshot", label: t("saveSnapshot"), sublabel: t("navSync"), group: "ACTIONS", icon: 〈view〉, onSelect: () => ↴, }, { id: "act-mic", label: `${t("trayMuteMic")} / ${t("trayUnmuteMic")}`, sublabel: t("navComms"), group: "ACTIONS", icon: 〈view〉, onSelect: () => onToggleMic(), }, { id: "act-lang", label: `${t("languageLabel")} (HE / EN)`, sublabel: t("settingsGeneral"), group: "ACTIONS", icon: 〈view〉, onSelect: () => onToggleLanguage(), }, { id: "act-theme", label: t("themeLabel"), sublabel: t("settingsGeneral"), group: "ACTIONS", icon: 〈view〉, onSelect: () => onCycleTheme(), }, { id: "act-lock", label: t("signOutAndLock"), sublabel: t("settingsSecurity"), group: "ACTIONS", icon: 〈view〉, onSelect: () => onLockStudio(), }, // Settings Categories { id: "set-general", label: t("settingsGeneral"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "general"), }, { id: "set-security", label: t("settingsSecurity"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "security"), }, { id: "set-network", label: t("settingsNetwork"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "network"), }, { id: "set-perf", label: t("settingsPerformance"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "performance"), }, ]
  73        Do  onCreateSnapshot()
  74        Do  onNavigate("sync")
 145      Repeat  for (const card of cards)
 146        Do  items.push({ id: `card-${card.id}`, label: card.title, sublabel: `${t("navWorkspace")} · ${card.body.slice(0, 48)}`, group: "BOARD", icon: card.kind === "code" ? ( 〈view〉 ) : ( 〈view〉 ), onSelect: () => onNavigate("workspace"), })
 162      Bind  seenPaths = new Set<string>()
 163      Repeat  for (const act of activities)
 164        When  seenPaths.has(act.relativePath)
 164          Do  continue
 165        Do  seenPaths.add(act.relativePath)
 166        Do  items.push({ id: `file-${act.id}`, label: act.relativePath, sublabel: `${t("navSync")} · ${act.originHost}`, group: "FILES", icon: 〈view〉, onSelect: () => onNavigate("sync"), })
 176      Output  items
 189    Bind  filtered = useMemo(() => ↴, [allItems, query])
 190      Bind  q = query.trim().toLowerCase()
 191      When  !q
 191        Output  allItems.slice(0, 10)
 192      Output  allItems .filter( (item) => item.label.toLowerCase().includes(q) || item.sublabel.toLowerCase().includes(q) || item.group.toLowerCase().includes(q) ) .slice(0, 12)
 202    Do  useEffect(() => ↴, [query])
 203      Do  setActiveIndex(0)
 206    Do  useEffect(() => ↴, [activeIndex, filtered, onClose, open])
 207      When  !open
 207        Output  return
 208      Bind  onKeyDown = (e: KeyboardEvent) => ↴
 209        When  e.key === "Escape"
 210          Do  onClose()
 211        Otherwise
 211          When  e.key === "ArrowDown"
 212            Do  e.preventDefault()
 213            Do  setActiveIndex((prev) => (filtered.length ? (prev + 1) % filtered.length : 0))
 214          Otherwise
 214            When  e.key === "ArrowUp"
 215              Do  e.preventDefault()
 216              Do  setActiveIndex((prev) => (filtered.length ? (prev - 1 + filtered.length) % filtered.length : 0))
 217            Otherwise
 217              When  e.key === "Enter" && filtered[activeIndex]
 218                Do  e.preventDefault()
 219                Do  filtered[activeIndex].onSelect()
 220                Do  onClose()
 223      Do  window.addEventListener("keydown", onKeyDown)
 224      Output  () => window.removeEventListener("keydown", onKeyDown)
~~~~

Control events in visual order

~~~~text
235 motion.div · onClick → {onClose}
243 motion.div · onClick → {(e) => e.stopPropagation()}
252 input · onChange → {(e) => setQuery(e.target.value)}
271 button · onMouseEnter → {() => setActiveIndex(idx)}
272 button · onClick → {() => { item.onSelect(); onClose(); }}
~~~~


<a id="entry-16"></a>

### studio-ui/src/components/DesktopNotificationOverlay.tsx


~~~~text
   8  Bind  ACCENT_MAP: Record<NotificationAccent, { bar: string; badgeBg: string; badgeBorder: string }> = { cyan: { bar: "#5B9BD5", badgeBg: "rgba(91, 155, 213, 0.14)", badgeBorder: "rgba(91, 155, 213, 0.35)", }, electric: { bar: "#7BB3E8", badgeBg: "rgba(123, 179, 232, 0.14)", badgeBorder: "rgba(123, 179, 232, 0.35)", }, emerald: { bar: "#10B981", badgeBg: "rgba(16, 185, 129, 0.14)", badgeBorder: "rgba(16, 185, 129, 0.35)", }, amber: { bar: "#F59E0B", badgeBg: "rgba(245, 158, 11, 0.14)", badgeBorder: "rgba(245, 158, 11, 0.35)", }, }
  31  Bind  DesktopNotificationOverlay: React.FC = () => ↴
  32    Bind  [items, setItems] = useState<DesktopNotificationPayload[]>([])
  34    Bind  dismiss = useCallback((id: string) => ↴, [])
  35      Do  setItems((prev) => ↴)
  36        Bind  next = prev.filter((item) => item.id !== id)
  37        When  next.length === 0
  38          Do  window.studioBridge?.notifyOverlayEmpty()
  40        Output  next
  44    Do  useEffect(() => ↴, [dismiss])
  45      Bind  unsub = window.studioBridge?.onDesktopNotification((payload) => ↴)
  46        Do  document.documentElement.lang = payload.language
  47        Do  document.documentElement.dir = payload.language === "he" ? "rtl" : "ltr"
  49        Do  playNotificationPreset(payload.soundPreset)
  50        Do  setItems((prev) => [...prev.slice(-2), payload])
  52        Bind  duration = payload.durationMs ?? 4800
  53        Do  window.setTimeout(() => ↴, duration)
  54          Do  dismiss(payload.id)
  58      Output  () => unsub?.()
  61    Bind  latestPos = items[items.length - 1]?.position ?? "bottom-right"
  62    Bind  isTop = latestPos === "top-left" || latestPos === "top-right"
~~~~

Control events in visual order

~~~~text
128 button · onClick → {() => dismiss(item.id)}
~~~~


<a id="entry-17"></a>

### studio-ui/src/components/NavSidebar.tsx


~~~~text
  30  Bind  NavSidebar: React.FC<NavSidebarProps> = React.memo( ({ activeNav, onSelectNav, collapsed, onToggleCollapse, username, avatarDataUrl, connectedPeer, onLock, }) => ↴ )
  41    Bind  { t } = useI18n()
  43    Bind  studioItems: Array<{ id: NavCategory; label: string; icon: React.ReactNode; tour?: string }> = [ { id: "workspace", label: t("navWorkspace"), icon: 〈view〉 }, { id: "sync", label: t("navSync"), icon: 〈view〉 }, { id: "comms", label: t("navComms"), icon: 〈view〉, tour: "nav-comms" }, { id: "vault", label: t("navVault"), icon: 〈view〉 }, { id: "timeline", label: t("navTimeline"), icon: 〈view〉 }, { id: "devtools", label: t("navDevTools"), icon: 〈view〉 }, ]
  52    Bind  renderButton = (item: { id: NavCategory; label: string; icon: React.ReactNode; tour?: string }) => ↴
  53      Bind  active = activeNav === item.id
~~~~

Control events in visual order

~~~~text
60 button · onClick → {() => onSelectNav(item.id)}
121 motion.button · onClick → {onToggleCollapse}
180 button · onClick → {onLock}
~~~~


<a id="entry-18"></a>

### studio-ui/src/components/OnboardingTour.tsx


~~~~text
  23  Bind  MISSION_STEPS: MissionStep[] = [ { id: "createdCard", selector: '[data-tour="workspace-main"]', titleKey: "tourMission1Title", bodyKey: "tourMission1Body", actionHintKey: "tourMission1Hint", navTarget: "workspace", }, { id: "movedToInProgress", selector: '[data-tour="workspace-main"]', titleKey: "tourMission2Title", bodyKey: "tourMission2Body", actionHintKey: "tourMission2Hint", navTarget: "workspace", }, { id: "openedSearch", selector: '[data-tour="topbar-search"]', titleKey: "tourMission3Title", bodyKey: "tourMission3Body", actionHintKey: "tourMission3Hint", }, ]
  57  Bind  OnboardingTour: React.FC<OnboardingTourProps> = ({ open, progress, onSelectNav, onStepCompleteSound, onFinish, }) => ↴
  64    Bind  { t } = useI18n()
  65    Bind  [stepIdx, setStepIdx] = useState(0)
  66    Bind  [celebrating, setCelebrating] = useState(false)
  67    Bind  [rect, setRect] = useState<DOMRect | null>(null)
  68    Bind  callbacksRef = useRef({ onStepCompleteSound, onFinish })
  69    Do  callbacksRef.current = { onStepCompleteSound, onFinish }
  71    Bind  currentStep = MISSION_STEPS[stepIdx]
  72    Bind  isCurrentDone = currentStep ? progress[currentStep.id] : false
  74    Do  useEffect(() => ↴, [currentStep, onSelectNav, open])
  75      When  !open
  76        Do  setStepIdx(0)
  77        Do  setCelebrating(false)
  78        Output  return
  80      When  currentStep?.navTarget
  81        Do  onSelectNav(currentStep.navTarget)
  84      Bind  measure = () => ↴
  85        When  !currentStep
  85          Output  return
  86        Bind  el = document.querySelector(currentStep.selector)
  87        Do  setRect(el ? el.getBoundingClientRect() : null)
  90      Bind  timer = window.setTimeout(measure, 120)
  91      Do  window.addEventListener("resize", measure)
  92      Output  () => ↴
  93        Do  window.clearTimeout(timer)
  94        Do  window.removeEventListener("resize", measure)
  99    Do  useEffect(() => ↴, [isCurrentDone, open, stepIdx])
 100      When  !open || !isCurrentDone
 100        Output  return
 103      Do  setCelebrating(true)
 104      Do  callbacksRef.current.onStepCompleteSound()
 106      Bind  advanceTimer = window.setTimeout(() => ↴, 1050)
 107        Do  setCelebrating(false)
 108        When  stepIdx >= MISSION_STEPS.length - 1
 109          Do  callbacksRef.current.onFinish()
 110        Otherwise
 111          Do  setStepIdx((prev) => prev + 1)
 115      Output  () => window.clearTimeout(advanceTimer)
 118    When  !open || !currentStep
 118      Output  null
~~~~

Control events in visual order

~~~~text
158 button · onClick → {onFinish}
~~~~


<a id="entry-19"></a>

### studio-ui/src/components/PeerPopoutToast.tsx


~~~~text
  13  Bind  PeerPopoutToast: React.FC<PeerPopoutToastProps> = React.memo( ({ peer, onConnect, onDismiss }) => ↴ )
  15    Bind  { dir, t } = useI18n()
~~~~

Control events in visual order

~~~~text
49 button · onClick → {onDismiss}
60 button · onClick → {() => onConnect(peer)}
68 button · onClick → {onDismiss}
~~~~


<a id="entry-20"></a>

### studio-ui/src/components/ScreenPickerModal.tsx


~~~~text
  20  Bind  ScreenPickerModal: React.FC<ScreenPickerModalProps> = ({ open, sources, loading, onSelect, onClose, }) => ↴
  27    Bind  { t } = useI18n()
~~~~

Control events in visual order

~~~~text
37 motion.div · onClick → {onClose}
45 motion.div · onClick → {(e) => e.stopPropagation()}
57 button · onClick → {onClose}
78 button · onClick → {() => onSelect(src.id)}
~~~~


<a id="entry-21"></a>

### studio-ui/src/components/ScreenShareStage.tsx


~~~~text
  12  Bind  ScreenShareStage: React.FC<ScreenShareStageProps> = ({ stream, peerLabel, isLocalPreview, onClose, }) => ↴
  18    Bind  videoRef = useRef<HTMLVideoElement | null>(null)
  19    Bind  [expanded, setExpanded] = useState(false)
  21    Do  useEffect(() => ↴, [stream, isLocalPreview])
  22      Bind  video = videoRef.current
  23      When  !video
  23        Output  return
  25      Do  video.srcObject = stream
  26      When  stream
  28        Do  video.muted = isLocalPreview
  29        Do  void video.play().catch(() => ↴)
  34      Output  () => ↴
  35        When  video.srcObject === stream
  36          Do  video.pause()
  37          Do  video.srcObject = null
  42    Do  useEffect(() => ↴, [stream])
  43      Do  setExpanded(false)
~~~~

Control events in visual order

~~~~text
69 button · onClick → {() => setExpanded((prev) => !prev)}
77 button · onClick → {onClose}
~~~~


<a id="entry-22"></a>

### studio-ui/src/components/ToastContainer.tsx


~~~~text
  18  Bind  ToastContainer: React.FC<ToastContainerProps> = React.memo(({ toasts, onDismiss }) => ↴)
  19    Bind  { dir } = useI18n()
~~~~

Control events in visual order

~~~~text
59 button · onClick → {() => onDismiss(toast.id)}
~~~~


<a id="entry-23"></a>

### studio-ui/src/components/TopBar.tsx


~~~~text
  45  Bind  TopBar: React.FC<TopBarProps> = React.memo( ({ engineOnline, tailscaleConnected, cards, activities, onNavigate, onCreateSnapshot, onToggleMic, onCycleTheme, onToggleLanguage, onLockStudio, onSearchOpened, }) => ↴ )
  59    Bind  { t } = useI18n()
  60    Bind  [expanded, setExpanded] = useState(false)
  61    Bind  [query, setQuery] = useState("")
  62    Bind  [activeIndex, setActiveIndex] = useState(0)
  64    Bind  containerRef = useRef<HTMLDivElement | null>(null)
  65    Bind  inputRef = useRef<HTMLInputElement | null>(null)
  67    Do  useEffect(() => ↴, [])
  68      Bind  onGlobalKey = (e: KeyboardEvent) => ↴
  69        When  (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k"
  70          Do  e.preventDefault()
  71          Do  setExpanded(true)
  72          Do  onSearchOpened?.()
  73          Do  window.setTimeout(() => inputRef.current?.focus(), 40)
  76      Do  window.addEventListener("keydown", onGlobalKey)
  77      Output  () => window.removeEventListener("keydown", onGlobalKey)
  80    Do  useEffect(() => ↴, [expanded])
  81      When  !expanded
  81        Output  return
  82      Bind  onPointerDown = (e: MouseEvent) => ↴
  83        When  containerRef.current && !containerRef.current.contains(e.target as Node)
  84          Do  setExpanded(false)
  85          Do  setQuery("")
  88      Do  document.addEventListener("mousedown", onPointerDown)
  89      Output  () => document.removeEventListener("mousedown", onPointerDown)
  92    Bind  allItems = useMemo<SearchResultItem[]>(() => ↴, [ activities, cards, onCreateSnapshot, onCycleTheme, onLockStudio, onNavigate, onToggleLanguage, onToggleMic, t, ])
  93      Bind  items: SearchResultItem[] = [ { id: "act-snapshot", label: t("saveSnapshot"), sublabel: t("navSync"), group: "ACTION", icon: 〈view〉, onSelect: () => ↴, }, { id: "act-mic", label: `${t("trayMuteMic")} / ${t("trayUnmuteMic")}`, sublabel: t("navComms"), group: "ACTION", icon: 〈view〉, onSelect: onToggleMic, }, { id: "act-lang", label: `${t("languageLabel")} (HE / EN)`, sublabel: t("settingsGeneral"), group: "ACTION", icon: 〈view〉, onSelect: onToggleLanguage, }, { id: "act-theme", label: t("themeLabel"), sublabel: t("settingsGeneral"), group: "ACTION", icon: 〈view〉, onSelect: onCycleTheme, }, { id: "act-lock", label: t("signOutAndLock"), sublabel: t("settingsSecurity"), group: "ACTION", icon: 〈view〉, onSelect: onLockStudio, }, { id: "set-general", label: t("settingsGeneral"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "general"), }, { id: "set-security", label: t("settingsSecurity"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "security"), }, { id: "set-network", label: t("settingsNetwork"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "network"), }, { id: "set-perf", label: t("settingsPerformance"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: 〈view〉, onSelect: () => onNavigate("settings", "performance"), }, ]
 101        Do  onCreateSnapshot()
 102        Do  onNavigate("sync")
 171      Repeat  for (const card of cards)
 172        Do  items.push({ id: `card-${card.id}`, label: card.title, sublabel: `${t("navWorkspace")} · ${card.body.slice(0, 40)}`, group: "BOARD", icon: card.kind === "code" ? ( 〈view〉 ) : ( 〈view〉 ), onSelect: () => onNavigate("workspace"), })
 187      Bind  seenPaths = new Set<string>()
 188      Repeat  for (const act of activities)
 189        When  seenPaths.has(act.relativePath)
 189          Do  continue
 190        Do  seenPaths.add(act.relativePath)
 191        Do  items.push({ id: `file-${act.id}`, label: act.relativePath, sublabel: t("navSync"), group: "FILE", icon: 〈view〉, onSelect: () => onNavigate("sync"), })
 201      Output  items
 214    Bind  filtered = useMemo(() => ↴, [allItems, query])
 215      Bind  q = query.trim().toLowerCase()
 216      When  !q
 216        Output  allItems.slice(0, 7)
 217      Output  allItems .filter( (i) => i.label.toLowerCase().includes(q) || i.sublabel.toLowerCase().includes(q) || i.group.toLowerCase().includes(q) ) .slice(0, 9)
 227    Do  useEffect(() => ↴, [query])
 228      Do  setActiveIndex(0)
 231    Bind  handleInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => ↴
 232      When  e.key === "Escape"
 233        Do  setExpanded(false)
 234        Do  setQuery("")
 235      Otherwise
 235        When  e.key === "ArrowDown"
 236          Do  e.preventDefault()
 237          Do  setActiveIndex((prev) => (filtered.length ? (prev + 1) % filtered.length : 0))
 238        Otherwise
 238          When  e.key === "ArrowUp"
 239            Do  e.preventDefault()
 240            Do  setActiveIndex((prev) => (filtered.length ? (prev - 1 + filtered.length) % filtered.length : 0))
 241          Otherwise
 241            When  e.key === "Enter" && filtered[activeIndex]
 242              Do  e.preventDefault()
 243              Do  filtered[activeIndex].onSelect()
 244              Do  setExpanded(false)
 245              Do  setQuery("")
~~~~

Control events in visual order

~~~~text
275 motion.div · onClick → {() => { if (!expanded) { setExpanded(true); onSearchOpened?.(); window.setTimeout(() => inputRef.current?.focus(), 40); } }}
295 input · onChange → {(e) => setQuery(e.target.value)}
296 input · onKeyDown → {handleInputKeyDown}
302 button · onClick → {(e) => { e.stopPropagation(); setExpanded(false); setQuery(""); }}
344 button · onMouseEnter → {() => setActiveIndex(idx)}
345 button · onClick → {() => { item.onSelect(); setExpanded(false); setQuery(""); }}
399 button · onClick → {() => window.studioBridge?.minimizeWindow()}
407 button · onClick → {() => window.studioBridge?.toggleMaximizeWindow()}
415 button · onClick → {() => window.studioBridge?.closeWindow()}
~~~~


<a id="entry-24"></a>

### studio-ui/src/components/TrayPopover.tsx


~~~~text
   9  Bind  DEFAULT_TRAY_STATE: TraySyncState = { tailscaleConnected: false, engineOnline: false, selfHost: "local-studio", displayName: "R&A User", language: "he", themeMode: "system", selfIp: "Offline", connectedPeerHost: null, connectedPeerIp: null, micMuted: false, voiceActive: false, watchedFolder: null, lastSnapshotName: null, }
  25  Bind  TrayPopover: React.FC = () => ↴
  26    Bind  [state, setState] = useState<TraySyncState>(DEFAULT_TRAY_STATE)
  27    Bind  [animKey, setAnimKey] = useState(0)
  28    Bind  [snapshotPulse, setSnapshotPulse] = useState(false)
  30    Do  useSystemTheme(state.themeMode)
  32    Do  useEffect(() => ↴, [state.language])
  33      Do  document.documentElement.lang = state.language
  34      Do  document.documentElement.dir = state.language === "he" ? "rtl" : "ltr"
  37    Do  useEffect(() => ↴, [])
  38      Bind  offState = window.studioBridge?.onTrayStateUpdate((nextState) => setState(nextState))
  39      Bind  offShown = window.studioBridge?.onTrayShown((ts) => setAnimKey(ts))
  40      Output  () => ↴
  41        Do  offState?.()
  42        Do  offShown?.()
  46    Bind  tr = TRANSLATIONS[state.language] ?? TRANSLATIONS.en
  48    Bind  handleSnapshot = () => ↴
  49      Do  setSnapshotPulse(true)
  50      Do  window.studioBridge?.requestTrayAction("create-snapshot")
  51      Do  window.setTimeout(() => setSnapshotPulse(false), 1200)
~~~~

Control events in visual order

~~~~text
115 button · onClick → {() => window.studioBridge?.requestTrayAction("toggle-mic")}
130 button · onClick → {handleSnapshot}
148 button · onClick → {() => window.studioBridge?.requestTrayAction("open-studio")}
158 button · onClick → {() => window.studioBridge?.requestTrayAction("restart")}
167 button · onClick → {() => window.studioBridge?.requestTrayAction("quit")}
~~~~


<a id="entry-25"></a>

### studio-ui/src/data/mockData.ts


~~~~text
   3  Bind  MOCK_SELF_PEER: PeerInfo = { id: "self-local", hostName: "local-workstation", dnsName: "local-workstation.tailnet.ts.net", tailscaleIp: "100.64.12.10", os: "windows", online: true, active: true, }
  13  Bind  MOCK_ONLINE_PEERS: PeerInfo[] = [ { id: "mock-peer-1", hostName: "teammate-pc", dnsName: "teammate-pc.tailnet.ts.net", tailscaleIp: "100.64.12.24", os: "windows", online: true, active: true, }, ]
~~~~


<a id="entry-26"></a>

### studio-ui/src/hooks/cameraLink.ts


~~~~text
   7  Bind  CAMERA_CONSTRAINTS: MediaStreamConstraints = { audio: false, video: { width: { ideal: 1280, max: 1280 }, height: { ideal: 720, max: 720 }, frameRate: { ideal: 24, max: 24 }, facingMode: { ideal: "user" }, }, }
  17  Bind  MAX_PENDING_CANDIDATES = 64
  18  Bind  CONNECT_TIMEOUT_MS = 15_000
  20  Service  CameraLink
  21    Bind  private readonly pc = new RTCPeerConnection({ iceServers: [] })
  22    Bind  private readonly outgoingCandidates: RTCIceCandidateInit[] = []
  23    Bind  private readonly incomingCandidates: RTCIceCandidateInit[] = []
  24    Bind  private timeout: number
  25    Bind  private announced = false
  26    Bind  private closed = false
  28    Operation  constructor( readonly id: string, private readonly send: SendCameraSignal, private readonly onStream: (stream: MediaStream) => void, private readonly onClose: (failed: boolean) => void, )
  34      Do  this.timeout = window.setTimeout(() => this.close(true, true), CONNECT_TIMEOUT_MS)
  35      Do  this.pc.onicecandidate = ({ candidate }) => ↴
  36        When  !candidate || this.closed
  36          Output  return
  37        Bind  value = candidate.toJSON()
  38        When  this.announced
  38          Do  this.emit("ice-candidate", { candidate: value })
  39        Otherwise
  39          When  this.outgoingCandidates.length < MAX_PENDING_CANDIDATES
  39            Do  this.outgoingCandidates.push(value)
  41      Do  this.pc.ontrack = ({ track, streams }) => ↴
  42        When  track.kind !== "video" || this.closed
  42          Output  return
  43        Do  track.onended = () => this.close(false)
  44        Do  this.onStream(streams[0] ?? new MediaStream([track]))
  46      Do  this.pc.onconnectionstatechange = () => ↴
  47        When  this.pc.connectionState === "connected"
  48          Do  window.clearTimeout(this.timeout)
  49        Otherwise
  49          When  this.pc.connectionState === "disconnected"
  50            Do  window.clearTimeout(this.timeout)
  51            Do  this.timeout = window.setTimeout(() => this.close(true, true), CONNECT_TIMEOUT_MS)
  52          Otherwise
  52            When  this.pc.connectionState === "failed"
  53              Do  this.close(true, true)
  58    Operation  async offer(track: MediaStreamTrack, stream: MediaStream): Promise<void>
  59      Do  this.pc.addTransceiver(track, { direction: "sendonly", streams: [stream], sendEncodings: [{ maxBitrate: 1_500_000, maxFramerate: 24 }], })
  64      Do  await this.publishDescription(await this.pc.createOffer(), "offer")
  67    Operation  async acceptOffer(sdp: RTCSessionDescriptionInit): Promise<void>
  68      Do  await this.setRemoteDescription(sdp)
  69      When  this.closed
  69        Output  return
  70      Do  await this.publishDescription(await this.pc.createAnswer(), "answer")
  73    Operation  async acceptAnswer(sdp: RTCSessionDescriptionInit): Promise<void>
  74      Do  await this.setRemoteDescription(sdp)
  77    Operation  async addCandidate(candidate: RTCIceCandidateInit): Promise<void>
  78      When  this.closed
  78        Output  return
  79      When  this.pc.remoteDescription
  80        Do  await this.pc.addIceCandidate(candidate)
  81      Otherwise
  81        When  this.incomingCandidates.length < MAX_PENDING_CANDIDATES
  82          Do  this.incomingCandidates.push(candidate)
  86    Operation  close(notifyPeer: boolean, failed = false): void
  87      When  this.closed
  87        Output  return
  88      Do  this.closed = true
  89      Do  window.clearTimeout(this.timeout)
  90      Do  this.pc.onicecandidate = null
  91      Do  this.pc.ontrack = null
  92      Do  this.pc.onconnectionstatechange = null
  93      Do  this.pc.close()
  94      When  notifyPeer && this.announced
  94        Do  this.emit("hangup")
  95      Do  this.onClose(failed)
  98    Operation  private async setRemoteDescription(description: RTCSessionDescriptionInit): Promise<void>
  99      Do  await this.pc.setRemoteDescription(description)
 100      Repeat  for (const candidate of this.incomingCandidates.splice(0))
 101        When  this.closed
 101          Do  break
 102        Do  await this.pc.addIceCandidate(candidate)
 106    Operation  private async publishDescription(sdp: RTCSessionDescriptionInit, signalType: "offer" | "answer"): Promise<void>
 107      When  this.closed
 107        Output  return
 108      Do  await this.pc.setLocalDescription(sdp)
 109      When  this.closed
 109        Output  return
 110      Do  this.emit(signalType, { sdp })
 111      Do  this.announced = true
 112      Repeat  for (const candidate of this.outgoingCandidates.splice(0))
 113        Do  this.emit("ice-candidate", { candidate })
 117    Operation  private emit(signalType: CameraSignal["signalType"], fields: Pick<CameraSignal, "sdp" | "candidate"> = {}): void
 118      Do  this.send({ type: "WEBRTC_SIGNAL", signalType, mediaKind: "voice", cameraId: this.id, timestamp: Date.now(), ...fields, })
~~~~


<a id="entry-27"></a>

### studio-ui/src/hooks/engineRecovery.ts


~~~~text
   1  Bind  RECONNECT_DELAYS = [150, 350, 750, 1500] as const
   3  Service  EngineRecovery
   4    Bind  private retries = 0
   5    Bind  private watchedFolder: string | null = null
   6    Bind  private preferredPollInterval: number | null = null
   8    Operation  nextFastRetry(): number | undefined
   9      When  this.retries >= RECONNECT_DELAYS.length
   9        Output  undefined
  10      Output  RECONNECT_DELAYS[this.retries++]
  13    Operation  setPollInterval(intervalMs: number): void
  14      Do  this.preferredPollInterval = intervalMs
  17    Operation  confirmWatch(folder: string | null): void
  18      Do  this.watchedFolder = folder
  21    Operation  onHello(activeFolder: string | null, reportedInterval?: number)
  22      Do  this.retries = 0
  23      When  activeFolder
  23        Do  this.confirmWatch(activeFolder)
  25      Output  { restoreFolder: activeFolder ? null : this.watchedFolder, pollInterval: this.preferredPollInterval ?? reportedInterval, syncPollInterval: this.preferredPollInterval !== null && this.preferredPollInterval !== reportedInterval, }
~~~~


<a id="entry-28"></a>

### studio-ui/src/hooks/useAuthVault.ts


~~~~text
   4  Bind  EMPTY_STATUS: AuthStatus = { hasVault: false, savedUsername: null, keepSignedInAvailable: false, autoUnlocked: false, identity: null, }
  12  Bind  DESKTOP_ONLY = { success: false, error: "DESKTOP_APP_REQUIRED", } as const
  17  Operation  export function useAuthVault()
  18    Bind  [loading, setLoading] = useState(true)
  19    Bind  [status, setStatus] = useState<AuthStatus>(EMPTY_STATUS)
  21    Bind  refreshStatus = useCallback(async () => ↴, [])
  22      Do  setLoading(true)
  23      Attempt
  24        When  !window.studioBridge
  27          Do  setStatus(EMPTY_STATUS)
  28          Output  return
  30        Bind  result = await window.studioBridge.authGetStatus()
  31        Do  setStatus(result)
  32      Failure
  33        Do  setStatus(EMPTY_STATUS)
  34      Always
  35        Do  setLoading(false)
  39    Do  useEffect(() => ↴, [refreshStatus])
  40      Do  void refreshStatus()
  43    Bind  register = useCallback(async (username: string, password: string, keepSignedIn: boolean) => ↴, [])
  44      When  !window.studioBridge
  44        Output  DESKTOP_ONLY
  45      Bind  result = await window.studioBridge.authRegister(username, password, keepSignedIn)
  46      When  result.success && result.identity
  47        Do  setStatus({ hasVault: true, savedUsername: result.identity.username, keepSignedInAvailable: true, autoUnlocked: true, identity: result.identity, })
  55      Output  result
  58    Bind  login = useCallback(async (password: string, keepSignedIn: boolean) => ↴, [])
  59      When  !window.studioBridge
  59        Output  DESKTOP_ONLY
  60      Bind  result = await window.studioBridge.authLogin(password, keepSignedIn)
  61      When  result.success && result.identity
  62        Do  setStatus((previous) => ({ ...previous, autoUnlocked: true, identity: result.identity ?? null, }))
  68      Output  result
  71    Bind  updateProfile = useCallback(async (updates: { username?: string; avatarDataUrl?: string | null; bannerDataUrl?: string | null; }) => ↴, [])
  76      When  !window.studioBridge
  76        Output  DESKTOP_ONLY
  77      Bind  result = await window.studioBridge.authUpdateProfile(updates)
  78      When  result.success && result.identity
  79        Do  setStatus((previous) => ({ ...previous, savedUsername: result.identity!.username, identity: result.identity!, }))
  85      Output  result
  88    Bind  changePassword = useCallback(async (currentPassword: string, newPassword: string) => ↴, [])
  89      When  !window.studioBridge
  89        Output  DESKTOP_ONLY
  90      Output  window.studioBridge.authChangePassword(currentPassword, newPassword)
  93    Bind  deleteProfile = useCallback(async (currentPassword: string) => ↴, [])
  94      When  !window.studioBridge
  94        Output  DESKTOP_ONLY
  95      Bind  result = await window.studioBridge.authDeleteProfile(currentPassword)
  96      When  result.success
  96        Do  setStatus(EMPTY_STATUS)
  97      Output  result
 100    Bind  lock = useCallback(async () => ↴, [])
 101      When  !window.studioBridge
 102        Do  setStatus((previous) => ({ ...previous, autoUnlocked: false, identity: null }))
 103        Output  return
 105      Do  await window.studioBridge.authLock()
 106      Do  setStatus((previous) => ({ ...previous, autoUnlocked: false, identity: null }))
 109    Bind  exportProfile = useCallback(async () => ↴, [])
 110      When  !window.studioBridge
 110        Output  DESKTOP_ONLY
 111      Output  window.studioBridge.authExportProfile()
 114    Bind  importProfile = useCallback(async () => ↴, [refreshStatus])
 115      When  !window.studioBridge
 115        Output  DESKTOP_ONLY
 116      Bind  password = window.prompt("Enter the password for the encrypted profile you are importing.")
 117      When  password === null
 117        Output  { success: false, canceled: true }
 118      When  !password || password.length > 1024
 118        Output  { success: false, error: "PASSWORD_REQUIRED" }
 119      Bind  result = await window.studioBridge.authImportProfile(password)
 120      When  result.success
 120        Do  await refreshStatus()
 121      Output  result
 124    Output  { loading, status, register, login, updateProfile, changePassword, deleteProfile, lock, exportProfile, importProfile, refreshStatus, }
~~~~


<a id="entry-29"></a>

### studio-ui/src/hooks/useCallCamera.ts


~~~~text
  10  Bind  CAMERA_ID = /^[a-f0-9-]{36}$/i
  12  Operation  function releaseStream(stream: MediaStream | null): void
  13    Do  stream?.getTracks().forEach((track) => ↴)
  14      Do  track.onended = null
  15      Do  track.stop()
  19  Operation  export function useCallCamera({ allowed, peerKey, sendSignal }: CameraOptions)
  20    Bind  [localStream, setLocalStream] = useState<MediaStream | null>(null)
  21    Bind  [remoteStream, setRemoteStream] = useState<MediaStream | null>(null)
  22    Bind  [starting, setStarting] = useState(false)
  23    Bind  [error, setError] = useState(false)
  24    Bind  outgoing = useRef<CameraLink | null>(null)
  25    Bind  incoming = useRef<CameraLink | null>(null)
  26    Bind  capture = useRef<MediaStream | null>(null)
  27    Bind  request = useRef<symbol | null>(null)
  28    Bind  signalRef = useRef(sendSignal)
  29    Do  signalRef.current = sendSignal
  31    Bind  stopCamera = useCallback((notifyPeer = true) => ↴, [])
  32      Do  request.current = null
  33      Do  outgoing.current?.close(notifyPeer)
  34      Do  releaseStream(capture.current)
  35      Do  capture.current = null
  36      Do  setLocalStream(null)
  37      Do  setStarting(false)
  38      Do  setError(false)
  41    Bind  resetCamera = useCallback(() => ↴, [stopCamera])
  42      Do  stopCamera(false)
  43      Do  incoming.current?.close(false)
  44      Do  setRemoteStream(null)
  47    Do  useEffect(() => ↴, [allowed, resetCamera])
  48      When  !allowed
  48        Do  resetCamera()
  51    Do  useEffect(() => resetCamera, [peerKey, resetCamera])
  53    Bind  startCamera = useCallback(async () => ↴, [allowed, stopCamera])
  54      When  !allowed || request.current || outgoing.current
  54        Output  return
  55      Bind  opening = Symbol()
  56      Do  request.current = opening
  57      Do  setStarting(true)
  58      Do  setError(false)
  60      Attempt
  61        Bind  stream = await navigator.mediaDevices.getUserMedia(CAMERA_CONSTRAINTS)
  62        When  request.current !== opening
  63          Do  releaseStream(stream)
  64          Output  return
  66        Do  capture.current = stream
  67        Bind  track = stream.getVideoTracks()[0]
  68        When  !track
  68          Reject  new Error("No camera track was returned")
  69        Do  track.contentHint = "motion"
  71        Bind  link = new CameraLink(crypto.randomUUID(), (signal) => signalRef.current(signal), () => ↴, (failed) => ↴)
  72          When  outgoing.current !== link
  72            Output  return
  73          Do  outgoing.current = null
  74          Do  request.current = null
  75          Do  releaseStream(capture.current)
  76          Do  capture.current = null
  77          Do  setLocalStream(null)
  78          Do  setStarting(false)
  79          Do  setError(failed)
  81        Do  outgoing.current = link
  82        Do  track.onended = () => link.close(true)
  83        Do  await link.offer(track, stream)
  84        When  outgoing.current === link
  84          Do  setLocalStream(stream)
  85      Failure  cause
  86        When  request.current !== opening
  86          Output  return
  87        Do  console.warn("[Camera] Unable to start video:", cause)
  88        Do  stopCamera()
  89        Do  setError(true)
  90      Always
  91        When  request.current === opening
  92          Do  request.current = null
  93          Do  setStarting(false)
  98    Bind  handleCameraSignal = useCallback(async (signal: CameraSignal): Promise<void> => ↴, [allowed])
  99      When  !allowed || signal.mediaKind !== "voice" || !CAMERA_ID.test(signal.cameraId)
  99        Output  return
 101      Bind  link = outgoing.current?.id === signal.cameraId ? outgoing.current : incoming.current?.id === signal.cameraId ? incoming.current : null
 104      Attempt
 105        When  signal.signalType === "offer" && signal.sdp?.type === "offer"
 106          When  link
 106            Output  return
 107          Do  incoming.current?.close(false)
 108          Bind  receiver: CameraLink = new CameraLink(signal.cameraId, (reply) => signalRef.current(reply), setRemoteStream, (failed) => ↴)
 109            When  incoming.current !== receiver
 109              Output  return
 110            Do  incoming.current = null
 111            Do  setRemoteStream(null)
 112            When  failed
 112              Do  setError(true)
 114          Do  incoming.current = receiver
 115          Do  link = receiver
 116          Do  await receiver.acceptOffer(signal.sdp)
 117        Otherwise
 117          When  link && signal.signalType === "answer" && signal.sdp?.type === "answer" && link === outgoing.current
 118            Do  await link.acceptAnswer(signal.sdp)
 119          Otherwise
 119            When  link && signal.signalType === "ice-candidate" && signal.candidate
 120              Do  await link.addCandidate(signal.candidate)
 121            Otherwise
 121              When  link && signal.signalType === "hangup"
 122                Do  link.close(false)
 124      Failure  cause
 125        Do  console.warn("[Camera] Signaling did not complete:", cause)
 126        When  signal.signalType !== "ice-candidate"
 126          Do  link?.close(true, true)
 130    Output  { localStream, remoteStream, starting, error, startCamera, stopCamera, resetCamera, handleCameraSignal }
~~~~


<a id="entry-30"></a>

### studio-ui/src/hooks/useStudioEngine.ts


~~~~text
  19  Bind  ENGINE_WS_URL = "ws://127.0.0.1:8765?role=ui"
  20  Bind  BOARD_STORAGE_KEY = "ra_studio_board_cards_v2"
  21  Bind  VAULT_STORAGE_KEY = "ra_studio_code_vault_v1"
  22  Bind  SNAPSHOTS_STORAGE_KEY = "ra_studio_snapshot_timeline_v1"
  24  Operation  function loadJsonArray<T>(key: string): T[]
  25    Attempt
  26      Bind  raw = localStorage.getItem(key)
  27      When  !raw
  27        Output  []
  28      Bind  parsed = JSON.parse(raw)
  29      Output  Array.isArray(parsed) ? (parsed as T[]) : []
  30    Failure
  31      Output  []
  35  Operation  function loadSavedCards(): BoardCard[]
  36    Attempt
  37      Bind  raw = localStorage.getItem(BOARD_STORAGE_KEY)
  38      When  !raw
  38        Output  []
  39      Bind  parsed = JSON.parse(raw)
  40      Output  Array.isArray(parsed) ? parsed : []
  41    Failure
  42      Output  []
  46  Operation  function sanitizeOnlinePeers(list: PeerInfo[], selfIp?: string): PeerInfo[]
  47    Bind  seenIp = new Set<string>()
  48    Bind  seenHost = new Set<string>()
  49    Bind  result: PeerInfo[] = []
  51    Repeat  for (const p of list)
  52      When  !p.online || !p.tailscaleIp
  52        Do  continue
  53      When  selfIp && p.tailscaleIp === selfIp
  53        Do  continue
  54      Bind  hostLower = (p.hostName || "").trim().toLowerCase()
  55      When  !hostLower || hostLower.startsWith("device-of-shared") || hostLower === "unknown-node"
  56        Do  continue
  58      When  seenIp.has(p.tailscaleIp) || seenHost.has(hostLower)
  58        Do  continue
  59      Do  seenIp.add(p.tailscaleIp)
  60      Do  seenHost.add(hostLower)
  61      Do  result.push(p)
  63    Output  result
  66  Operation  export function useStudioEngine( displayName: string, themeMode: ThemeMode, language: Language )
  71    Bind  [socketOnline, setEngineOnline] = useState(false)
  72    Bind  [engineReady, setEngineReady] = useState(false)
  73    Bind  engineOnline = socketOnline && engineReady
  74    Bind  [pollIntervalMs, setPollIntervalMs] = useState<number>(10000)
  75    Bind  [lowResourceMode, setLowResourceMode] = useState<boolean>(true)
  77    Bind  [selfPeer, setSelfPeer] = useState<PeerInfo | null>(null)
  78    Bind  [peers, setPeers] = useState<PeerInfo[]>([])
  79    Bind  [peerStatus, setPeerStatus] = useState<PeerConnectionStatus>("disconnected")
  80    Bind  [connectedPeer, setConnectedPeer] = useState<PeerInfo | null>(null)
  81    Bind  [popoutPeer, setPopoutPeer] = useState<PeerInfo | null>(null)
  83    Bind  [watchedFolder, setWatchedFolder] = useState<string | null>(null)
  84    Bind  [lastSnapshot, setLastSnapshot] = useState<SnapshotNotification | null>(null)
  86    Bind  [cards, setCards] = useState<BoardCard[]>(() => loadSavedCards())
  87    Bind  [activities, setActivities] = useState<FileActivityItem[]>([])
  88    Bind  [syncConflicts, setSyncConflicts] = useState<SyncConflict[]>([])
  89    Bind  [chatMessages, setChatMessages] = useState<ChatMessage[]>([])
  90    Bind  [vaultSnippets, setVaultSnippets] = useState<VaultSnippet[]>(() => loadJsonArray<VaultSnippet>(VAULT_STORAGE_KEY) )
  93    Bind  [snapshotHistory, setSnapshotHistory] = useState<SnapshotRecord[]>(() => loadJsonArray<SnapshotRecord>(SNAPSHOTS_STORAGE_KEY) )
  96    Bind  pendingSnapshotNoteRef = useRef<string>("")
  98    Bind  wsRef = useRef<WebSocket | null>(null)
  99    Bind  readyRef = useRef(false)
 100    Bind  reconnectTimerRef = useRef<number | null>(null)
 101    Bind  recoveryRef = useRef<EngineRecovery | null>(null)
 102    Bind  recovery = recoveryRef.current ?? (recoveryRef.current = new EngineRecovery())
 103    Bind  signalHandlerRef = useRef<(msg: WebRTCSignalMessage) => Promise<void>>(async () => ↴)
 105    Bind  tailscaleConnected = Boolean(selfPeer?.online && selfPeer?.tailscaleIp)
 107    Do  useEffect(() => ↴, [cards])
 108      Attempt
 109        Do  localStorage.setItem(BOARD_STORAGE_KEY, JSON.stringify(cards))
 110      Failure
 115    Do  useEffect(() => ↴, [vaultSnippets])
 116      Attempt
 117        Do  localStorage.setItem(VAULT_STORAGE_KEY, JSON.stringify(vaultSnippets))
 118      Failure
 123    Do  useEffect(() => ↴, [snapshotHistory])
 124      Attempt
 125        Do  localStorage.setItem(SNAPSHOTS_STORAGE_KEY, JSON.stringify(snapshotHistory))
 126      Failure
 131    Bind  sendRaw = useCallback((payload: Record<string, unknown>) => ↴, [])
 132      Bind  ws = wsRef.current
 133      When  readyRef.current && ws && ws.readyState === WebSocket.OPEN
 134        Do  ws.send(JSON.stringify({ ...payload, timestamp: Date.now() }))
 138    Bind  rtc = useWebRTC({ sendSignal: (signal) => sendRaw(signal as unknown as Record<string, unknown>), selfHost: displayName, peerKey: engineOnline && peerStatus === "connected" ? connectedPeer?.tailscaleIp : undefined, })
 144    Do  useEffect(() => ↴, [rtc.handleIncomingSignal])
 145      Do  signalHandlerRef.current = rtc.handleIncomingSignal
 148    Do  useEffect(() => ↴, [recovery, sendRaw])
 149      Bind  cancelled = false
 150      Bind  engineToken: string | null = null
 152      Bind  connect = async () => ↴
 153        When  cancelled
 153          Output  return
 154        When  !engineToken
 155          Attempt
 156            Do  engineToken = (await window.studioBridge?.getEngineToken()) || null
 157          Failure
 158            Do  engineToken = null
 161        When  cancelled
 161          Output  return
 162        When  !engineToken
 163          Do  setEngineOnline(false)
 164          Do  reconnectTimerRef.current = window.setTimeout(() => void connect(), 3000)
 165          Output  return
 168        Bind  ws = new WebSocket(ENGINE_WS_URL)
 169        Do  wsRef.current = ws
 171        Do  ws.onopen = () => ↴
 172          When  cancelled
 172            Output  return
 174          Do  ws.send(JSON.stringify({ type: "UI_AUTH", token: engineToken }))
 177        Do  ws.onmessage = (event) => ↴
 178          When  cancelled || wsRef.current !== ws
 178            Output  return
 179          Attempt
 180            Bind  msg = JSON.parse(event.data as string)
 181            Dispatch  msg.type
 182              For  "ENGINE_HELLO"
 183                Do  setEngineOnline(true)
 184                Do  ws.send(JSON.stringify({ type: "PEER_LIST_REQUEST", timestamp: Date.now() }))
 185                When  msg.self
 185                  Do  setSelfPeer(msg.self)
 186                When  msg.watchedFolder
 186                  Do  setWatchedFolder(msg.watchedFolder)
 187                When  typeof msg.pollIntervalMs === "number"
 187                  Do  setPollIntervalMs(msg.pollIntervalMs)
 188                When  msg.connectedPeer
 189                  Do  setConnectedPeer(msg.connectedPeer)
 190                  Do  setPeerStatus("connected")
 192                Do  break
 194              For  "PEER_LIST_RESPONSE"
 195                When  msg.self
 195                  Do  setSelfPeer(msg.self)
 196                Do  setPeers( sanitizeOnlinePeers( Array.isArray(msg.peers) ? msg.peers : [], msg.self?.tailscaleIp ) )
 202                Do  break
 204              For  "PEER_ONLINE_EVENT"
 205                When  msg.peer
 206                  Bind  valid = sanitizeOnlinePeers([msg.peer as PeerInfo], selfPeer?.tailscaleIp)
 207                  When  valid.length > 0
 207                    Do  setPopoutPeer(valid[0])
 209                Do  break
 211              For  "PEER_STATUS"
 212                Do  setPeerStatus(msg.status)
 213                Do  setConnectedPeer(msg.peer ?? null)
 214                When  msg.status === "connected"
 214                  Do  setPopoutPeer(null)
 215                Do  break
 217              For  "WATCH_STATUS"
 218                Bind  folder = msg.active && typeof msg.folderPath === "string" ? msg.folderPath : null
 219                Do  recovery.confirmWatch(folder)
 220                Do  setWatchedFolder(folder)
 221                Do  break
 224              For  "FILE_SYNC_EVENT"
 225                Do  setActivities((prev) => [ { id: `evt-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, action: msg.action, relativePath: msg.relativePath, originHost: msg.originHost || "peer", direction: msg.direction || "inbound", timestamp: msg.timestamp || Date.now(), }, ...prev.slice(0, 49), ])
 236                Do  break
 238              For  "SYNC_CONFLICT_EVENT"
 239                Do  setSyncConflicts((prev) => [{ relativePath: String(msg.relativePath || ""), localHash: String(msg.localHash || ""), remoteHash: String(msg.remoteHash || ""), originHost: String(msg.originHost || "peer"), detectedAt: Number(msg.detectedAt) || Date.now(), }, ...prev].slice(0, 50))
 246                Do  break
 248              For  "SNAPSHOT_RESULT"
 249                Bind  snapTs = msg.timestamp || Date.now()
 250                Do  setLastSnapshot({ success: Boolean(msg.success), fileName: msg.fileName, filePath: msg.filePath, sizeBytes: msg.sizeBytes, error: msg.error, timestamp: snapTs, })
 258                When  msg.success && msg.fileName
 259                  Bind  note = pendingSnapshotNoteRef.current.trim()
 260                  Do  pendingSnapshotNoteRef.current = ""
 261                  Do  setSnapshotHistory((prev) => [ { id: `snap-${snapTs}-${Math.random().toString(36).slice(2, 6)}`, fileName: msg.fileName, filePath: msg.filePath, sizeBytes: msg.sizeBytes, author: displayName, note, timestamp: snapTs, }, ...prev.slice(0, 49), ])
 274                Do  break
 277              For  "WEBRTC_SIGNAL"
 278                Do  void signalHandlerRef.current(msg as WebRTCSignalMessage)
 279                Do  break
 281              For  "BOARD_SYNC"
 282                When  msg.action === "upsert" && msg.card
 283                  Do  setCards((prev) => ↴)
 284                    Bind  exists = prev.some((c) => c.id === msg.card.id)
 285                    Output  exists ? prev.map((c) => (c.id === msg.card.id ? msg.card : c)) : [msg.card, ...prev]
 289                Otherwise
 289                  When  msg.action === "delete" && msg.cardId
 290                    Do  setCards((prev) => prev.filter((c) => c.id !== msg.cardId))
 291                  Otherwise
 291                    When  msg.action === "full-sync" && Array.isArray(msg.cards)
 292                      Do  setCards(msg.cards)
 294                Do  break
 296              For  "VAULT_SYNC"
 297                When  msg.action === "upsert" && msg.snippet
 298                  Do  setVaultSnippets((prev) => ↴)
 299                    Bind  exists = prev.some((s) => s.id === msg.snippet.id)
 300                    Output  exists ? prev.map((s) => (s.id === msg.snippet.id ? msg.snippet : s)) : [msg.snippet, ...prev]
 304                Otherwise
 304                  When  msg.action === "delete" && msg.snippetId
 305                    Do  setVaultSnippets((prev) => prev.filter((s) => s.id !== msg.snippetId))
 307                Do  break
 309              For  "CHAT_MESSAGE"
 310                Do  setChatMessages((prev) => [ ...prev.slice(-79), { id: msg.id || `msg-${Date.now()}`, sender: msg.sender || "peer", text: msg.text || "", codeSnippet: msg.codeSnippet, language: msg.language, timestamp: msg.timestamp || Date.now(), }, ])
 321                Do  break
 323            When  msg.type === "ENGINE_HELLO"
 324              Do  readyRef.current = true
 325              Do  setEngineReady(true)
 326              Bind  desired = recovery.onHello(msg.watchedFolder ?? null, msg.pollIntervalMs)
 327              When  desired.syncPollInterval && typeof desired.pollInterval === "number"
 328                Do  setPollIntervalMs(desired.pollInterval)
 329                Do  sendRaw({ type: "ENGINE_CONFIG", pollIntervalMs: desired.pollInterval })
 331              When  desired.restoreFolder
 331                Do  sendRaw({ type: "WATCH_FOLDER", folderPath: desired.restoreFolder })
 333          Failure  err
 334            Do  console.error("[RAStudio] Failed to parse engine message:", err)
 338        Do  ws.onclose = () => ↴
 339          When  cancelled || wsRef.current !== ws
 339            Output  return
 340          Do  wsRef.current = null
 341          Do  readyRef.current = false
 342          Do  setEngineReady(false)
 343          Do  setConnectedPeer(null)
 344          Do  setPeerStatus("disconnected")
 345          Do  setSelfPeer(null)
 346          Do  setPeers([])
 347          Do  setPopoutPeer(null)
 348          Do  setWatchedFolder(null)
 349          Bind  firstRetry = recovery.nextFastRetry()
 350          When  firstRetry !== undefined
 351            Do  setEngineOnline(false)
 352            Do  reconnectTimerRef.current = window.setTimeout(() => void connect(), firstRetry)
 353            Output  return
 355          Do  setEngineOnline(false)
 356          Do  reconnectTimerRef.current = window.setTimeout(() => void connect(), 3000)
 359        Do  ws.onerror = () => ws.close()
 362      Do  void connect()
 364      Output  () => ↴
 365        Do  cancelled = true
 366        Do  readyRef.current = false
 367        When  reconnectTimerRef.current
 367          Do  window.clearTimeout(reconnectTimerRef.current)
 368        Do  wsRef.current?.close()
 372    Bind  updatePollInterval = useCallback( (ms: number) => ↴, [recovery, sendRaw] )
 374      Do  recovery.setPollInterval(ms)
 375      Do  setPollIntervalMs(ms)
 376      Do  sendRaw({ type: "ENGINE_CONFIG", pollIntervalMs: ms })
 381    Bind  refreshPeers = useCallback(() => ↴, [sendRaw])
 382      Do  sendRaw({ type: "PEER_LIST_REQUEST" })
 385    Bind  connectPeer = useCallback( (peer: PeerInfo) => ↴, [displayName, sendRaw] )
 387      Do  setPopoutPeer(null)
 388      Do  setPeerStatus("connecting")
 389      Do  sendRaw({ type: "CONNECT_PEER", peerIp: peer.tailscaleIp, peerHostName: peer.displayName || peer.hostName, localDisplayName: displayName, })
 399    Bind  disconnectPeer = useCallback(() => ↴, [sendRaw])
 400      Do  sendRaw({ type: "DISCONNECT_PEER" })
 403    Bind  selectWatchedFolder = useCallback(async () => ↴, [sendRaw])
 404      Bind  chosen = await window.studioBridge?.selectFolder()
 405      When  chosen
 406        Do  sendRaw({ type: "WATCH_FOLDER", folderPath: chosen })
 410    Bind  createSnapshot = useCallback( (note?: string) => ↴, [sendRaw] )
 412      Do  pendingSnapshotNoteRef.current = note || ""
 413      Do  sendRaw({ type: "SNAPSHOT_CREATE" })
 418    Bind  upsertVaultSnippet = useCallback( (snippet: VaultSnippet) => ↴, [displayName, sendRaw] )
 420      Do  setVaultSnippets((prev) => ↴)
 421        Bind  exists = prev.some((s) => s.id === snippet.id)
 422        Output  exists ? prev.map((s) => (s.id === snippet.id ? snippet : s)) : [snippet, ...prev]
 424      Do  sendRaw({ type: "VAULT_SYNC", action: "upsert", snippet, senderHost: displayName })
 429    Bind  deleteVaultSnippet = useCallback( (snippetId: string) => ↴, [displayName, sendRaw] )
 431      Do  setVaultSnippets((prev) => prev.filter((s) => s.id !== snippetId))
 432      Do  sendRaw({ type: "VAULT_SYNC", action: "delete", snippetId, senderHost: displayName })
 437    Bind  updateSnapshotNote = useCallback((snapshotId: string, note: string) => ↴, [])
 438      Do  setSnapshotHistory((prev) => prev.map((item) => (item.id === snapshotId ? { ...item, note } : item)) )
 443    Bind  upsertCard = useCallback( (card: BoardCard) => ↴, [displayName, sendRaw] )
 445      Do  setCards((prev) => ↴)
 446        Bind  exists = prev.some((c) => c.id === card.id)
 447        Output  exists ? prev.map((c) => (c.id === card.id ? card : c)) : [card, ...prev]
 449      Do  sendRaw({ type: "BOARD_SYNC", action: "upsert", card, senderHost: displayName })
 454    Bind  moveCard = useCallback( (cardId: string, targetColumn: BoardColumnId) => ↴, [displayName, sendRaw] )
 456      Do  setCards((prev) => ↴)
 457        Bind  found = prev.find((c) => c.id === cardId)
 458        When  !found || found.column === targetColumn
 458          Output  prev
 459        Bind  updated: BoardCard = { ...found, column: targetColumn, updatedAt: Date.now() }
 460        Do  sendRaw({ type: "BOARD_SYNC", action: "upsert", card: updated, senderHost: displayName })
 461        Output  prev.map((c) => (c.id === cardId ? updated : c))
 467    Bind  deleteCard = useCallback( (cardId: string) => ↴, [displayName, sendRaw] )
 469      Do  setCards((prev) => prev.filter((c) => c.id !== cardId))
 470      Do  sendRaw({ type: "BOARD_SYNC", action: "delete", cardId, senderHost: displayName })
 475    Bind  sendChatMessage = useCallback( (text: string, codeSnippet?: string, languageTag?: string) => ↴, [displayName, sendRaw] )
 477      Bind  msg: ChatMessage = { id: `msg-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, sender: displayName, text, codeSnippet: codeSnippet?.trim() ? codeSnippet : undefined, language: languageTag || "ts", timestamp: Date.now(), }
 485      Do  setChatMessages((prev) => [...prev.slice(-79), msg])
 486      Do  sendRaw({ type: "CHAT_MESSAGE", ...msg })
 491    Do  useEffect(() => ↴, [ tailscaleConnected, engineOnline, selfPeer, displayName, language, themeMode, connectedPeer, rtc.micMuted, rtc.voiceActive, watchedFolder, lastSnapshot, ])
 492      Do  window.studioBridge?.syncTrayState({ tailscaleConnected, engineOnline, selfHost: selfPeer?.hostName || "local-studio", displayName, language, themeMode, selfIp: selfPeer?.tailscaleIp || "Offline", connectedPeerHost: connectedPeer?.displayName || connectedPeer?.hostName || null, connectedPeerIp: connectedPeer?.tailscaleIp || null, micMuted: rtc.micMuted, voiceActive: rtc.voiceActive, watchedFolder, lastSnapshotName: lastSnapshot?.fileName || null, })
 521    Do  useEffect(() => ↴, [createSnapshot, rtc])
 522      Bind  unsubscribe = window.studioBridge?.onTrayAction((action) => ↴)
 523        When  action === "toggle-mic"
 523          Do  rtc.toggleMicMute()
 524        Otherwise
 524          When  action === "create-snapshot"
 524            Do  createSnapshot()
 526      Output  () => unsubscribe?.()
 529    Output  { engineOnline, tailscaleConnected, pollIntervalMs, updatePollInterval, lowResourceMode, setLowResourceMode, selfPeer, peers, peerStatus, connectedPeer, popoutPeer, dismissPopout: () => setPopoutPeer(null), watchedFolder, lastSnapshot, cards, activities, syncConflicts, chatMessages, vaultSnippets, snapshotHistory, refreshPeers, connectPeer, disconnectPeer, selectWatchedFolder, createSnapshot, upsertCard, moveCard, deleteCard, sendChatMessage, upsertVaultSnippet, deleteVaultSnippet, updateSnapshotNote, rtc, }
~~~~


<a id="entry-31"></a>

### studio-ui/src/hooks/useSystemTheme.ts


~~~~text
   6  Bind  STORAGE_KEY = "ra_studio_theme_mode_v3"
   8  Operation  function isValidTheme(val: string | null): val is ThemeMode
   9    Output  val === "dark" || val === "system" || val === "light"
  12  Operation  export function useSystemTheme(overrideMode?: ThemeMode)
  13    Bind  [themeMode, setThemeMode] = useState<ThemeMode>(() => ↴)
  14      When  overrideMode
  14        Output  overrideMode
  15      Bind  saved = localStorage.getItem(STORAGE_KEY)
  16      Output  isValidTheme(saved) ? saved : "dark"
  19    Bind  activeMode = overrideMode ?? themeMode
  21    Do  useEffect(() => ↴, [activeMode, overrideMode, themeMode])
  22      When  !overrideMode
  23        Do  localStorage.setItem(STORAGE_KEY, themeMode)
  26      Bind  media = window.matchMedia("(prefers-color-scheme: dark)")
  28      Bind  apply = () => ↴
  29        Bind  useDark = activeMode === "dark" || (activeMode === "system" && media.matches)
  30        Do  document.documentElement.classList.toggle("dark", useDark)
  31        Do  document.documentElement.classList.remove("ra-special")
  34      Do  apply()
  35      Do  media.addEventListener("change", apply)
  36      Output  () => media.removeEventListener("change", apply)
  39    Bind  cycleTheme = () => ↴
  40      Do  setThemeMode((prev) => (prev === "dark" ? "light" : prev === "light" ? "system" : "dark"))
  43    Output  { themeMode: activeMode, setThemeMode, cycleTheme }
~~~~


<a id="entry-32"></a>

### studio-ui/src/hooks/useWebRTC.ts


~~~~text
  22  Bind  RTC_CONFIG: RTCConfiguration = { iceServers: [], }
  26  Operation  export function useWebRTC({ sendSignal, selfHost, peerKey }: UseWebRTCOptions)
  27    Bind  [voiceActive, setVoiceActive] = useState(false)
  28    Bind  [callStartedAt, setCallStartedAt] = useState<number | null>(null)
  29    Bind  [micMuted, setMicMuted] = useState(false)
  30    Bind  [deafened, setDeafened] = useState(false)
  31    Bind  [localSpeaking, setLocalSpeaking] = useState(false)
  32    Bind  [isSharingScreen, setIsSharingScreen] = useState(false)
  33    Bind  [remoteScreenStream, setRemoteScreenStream] = useState<MediaStream | null>(null)
  34    Bind  [localScreenPreview, setLocalScreenPreview] = useState<MediaStream | null>(null)
  35    Bind  [cameraPeer, setCameraPeer] = useState<string | null>(null)
  36    Bind  [remoteVoice, setRemoteVoice] = useState(false)
  37    Bind  cameraAvailable = Boolean(peerKey && cameraPeer === peerKey && (voiceActive || remoteVoice))
  38    Bind  camera = useCallCamera({ allowed: cameraAvailable, peerKey, sendSignal: (signal) => sendSignal({ ...signal, senderHost: selfHost }), })
  43    Bind  { handleCameraSignal, resetCamera } = camera
  45    Do  useEffect(() => ↴, [peerKey])
  46      Do  setCameraPeer(null)
  47      Do  setRemoteVoice(false)
  50    Bind  pcRef = useRef<RTCPeerConnection | null>(null)
  51    Bind  lastPeer = useRef(peerKey)
  52    Bind  callGeneration = useRef(0)
  53    Bind  localAudioStreamRef = useRef<MediaStream | null>(null)
  54    Bind  localScreenStreamRef = useRef<MediaStream | null>(null)
  55    Bind  remoteAudioElRef = useRef<HTMLAudioElement | null>(null)
  56    Bind  vadCtxRef = useRef<AudioContext | null>(null)
  57    Bind  vadTimerRef = useRef<number | null>(null)
  58    Bind  deafenedRef = useRef(false)
  59    Bind  micMutedBeforeDeafenRef = useRef(false)
  61    Bind  stopSpeakingMonitor = useCallback(() => ↴, [])
  62      When  vadTimerRef.current !== null
  63        Do  window.clearInterval(vadTimerRef.current)
  64        Do  vadTimerRef.current = null
  66      When  vadCtxRef.current
  67        Do  void vadCtxRef.current.close().catch(() => ↴)
  68        Do  vadCtxRef.current = null
  70      Do  setLocalSpeaking(false)
  73    Bind  startSpeakingMonitor = useCallback( (stream: MediaStream) => ↴, [stopSpeakingMonitor] )
  75      Do  stopSpeakingMonitor()
  76      Attempt
  77        Bind  AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext
  80        Bind  ctx = new AudioCtx()
  81        Bind  source = ctx.createMediaStreamSource(stream)
  82        Bind  analyser = ctx.createAnalyser()
  83        Do  analyser.fftSize = 256
  84        Do  source.connect(analyser)
  85        Do  vadCtxRef.current = ctx
  87        Bind  buffer = new Uint8Array(analyser.frequencyBinCount)
  88        Do  vadTimerRef.current = window.setInterval(() => ↴, 150)
  89          Bind  track = stream.getAudioTracks()[0]
  90          When  !track || !track.enabled || track.readyState !== "live"
  91            Do  setLocalSpeaking(false)
  92            Output  return
  94          Do  analyser.getByteFrequencyData(buffer)
  95          Bind  sum = 0
  96          Repeat  for (let i = 0; i < buffer.length; i++)
  96            Do  sum += buffer[i]
  97          Bind  avg = sum / buffer.length
  98          Do  setLocalSpeaking(avg > 14)
 100      Failure
 101        Do  setLocalSpeaking(false)
 107    Bind  applyMicTrackState = useCallback((muted: boolean) => ↴, [])
 108      When  localAudioStreamRef.current
 109        Do  localAudioStreamRef.current.getAudioTracks().forEach((track) => ↴)
 110          Do  track.enabled = !muted
 113      When  muted
 113        Do  setLocalSpeaking(false)
 116    Bind  applyRemoteAudioMuted = useCallback((muted: boolean) => ↴, [])
 117      When  remoteAudioElRef.current
 118        Do  remoteAudioElRef.current.muted = muted
 122    Bind  cleanupPeerConnectionIfIdle = useCallback(() => ↴, [])
 123      Bind  hasAudio = Boolean(localAudioStreamRef.current)
 124      Bind  hasScreen = Boolean(localScreenStreamRef.current)
 125      When  !hasAudio && !hasScreen && pcRef.current
 126        Do  pcRef.current.ontrack = null
 127        Do  pcRef.current.onicecandidate = null
 128        Do  pcRef.current.onconnectionstatechange = null
 129        Do  pcRef.current.close()
 130        Do  pcRef.current = null
 134    Bind  ensurePeerConnection = useCallback( (mediaKind: "voice" | "screen") => ↴, [sendSignal, selfHost] )
 136      When  pcRef.current && pcRef.current.signalingState !== "closed"
 137        Output  pcRef.current
 140      Bind  pc = new RTCPeerConnection(RTC_CONFIG)
 142      Do  pc.onicecandidate = (event) => ↴
 143        When  event.candidate
 144          Do  sendSignal({ type: "WEBRTC_SIGNAL", signalType: "ice-candidate", mediaKind, candidate: event.candidate.toJSON(), senderHost: selfHost, timestamp: Date.now(), })
 155      Do  pc.ontrack = (event) => ↴
 156        Bind  [stream] = event.streams
 157        When  !stream
 157          Output  return
 159        When  event.track.kind === "video"
 160          Do  setRemoteScreenStream(stream)
 161          Do  event.track.onended = () => setRemoteScreenStream(null)
 162        Otherwise
 162          When  event.track.kind === "audio"
 163            When  !remoteAudioElRef.current
 164              Bind  audio = document.createElement("audio")
 165              Do  audio.autoplay = true
 166              Do  remoteAudioElRef.current = audio
 168            Do  remoteAudioElRef.current.srcObject = stream
 169            Do  remoteAudioElRef.current.muted = deafenedRef.current
 173      Do  pc.onconnectionstatechange = () => ↴
 174        When  pc.connectionState === "failed" || pc.connectionState === "closed"
 175          Do  setRemoteScreenStream(null)
 176          Do  setCameraPeer(null)
 177          Do  setRemoteVoice(false)
 181      Do  pcRef.current = pc
 182      Output  pc
 187    Bind  stopVoice = useCallback(() => ↴, [cleanupPeerConnectionIfIdle, resetCamera, sendSignal, selfHost, stopSpeakingMonitor])
 188      Do  resetCamera()
 189      Do  setCameraPeer(null)
 190      Do  setRemoteVoice(false)
 191      Do  stopSpeakingMonitor()
 192      Do  localAudioStreamRef.current?.getTracks().forEach((track) => track.stop())
 193      Do  localAudioStreamRef.current = null
 194      Do  setVoiceActive(false)
 195      Do  setCallStartedAt(null)
 196      Do  setMicMuted(false)
 197      Do  setDeafened(false)
 198      Do  deafenedRef.current = false
 200      When  remoteAudioElRef.current
 201        Do  remoteAudioElRef.current.srcObject = null
 204      Do  sendSignal({ type: "WEBRTC_SIGNAL", signalType: "hangup", mediaKind: "voice", senderHost: selfHost, timestamp: Date.now(), })
 212      Do  cleanupPeerConnectionIfIdle()
 215    Bind  startVoice = useCallback(async () => ↴, [ensurePeerConnection, sendSignal, selfHost, startSpeakingMonitor])
 216      Bind  generation = callGeneration.current
 217      Attempt
 218        Bind  stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true, }, video: false, })
 227        When  generation !== callGeneration.current
 228          Do  stream.getTracks().forEach((track) => track.stop())
 229          Output  return
 231        Do  localAudioStreamRef.current = stream
 232        Bind  pc = ensurePeerConnection("voice")
 233        Do  stream.getTracks().forEach((track) => ↴)
 234          Do  track.enabled = !deafenedRef.current
 235          Do  pc.addTrack(track, stream)
 238        Bind  offer = await pc.createOffer()
 239        Do  await pc.setLocalDescription(offer)
 241        Do  sendSignal({ type: "WEBRTC_SIGNAL", signalType: "offer", mediaKind: "voice", cameraSupported: true, sdp: offer, senderHost: selfHost, timestamp: Date.now(), })
 251        Do  setVoiceActive(true)
 252        Do  setCallStartedAt(Date.now())
 253        Do  setMicMuted(deafenedRef.current)
 254        Do  startSpeakingMonitor(stream)
 255      Failure  err
 256        Do  console.error("[WebRTC] Failed to start voice capture:", err)
 260    Bind  toggleMicMute = useCallback(() => ↴, [applyMicTrackState, applyRemoteAudioMuted])
 261      Do  setMicMuted((prev) => ↴)
 262        Bind  nextMuted = !prev
 263        When  !nextMuted && deafenedRef.current
 264          Do  deafenedRef.current = false
 265          Do  setDeafened(false)
 266          Do  applyRemoteAudioMuted(false)
 268        Do  applyMicTrackState(nextMuted)
 269        Output  nextMuted
 273    Bind  toggleDeafen = useCallback(() => ↴, [applyMicTrackState, applyRemoteAudioMuted])
 274      Do  setDeafened((prev) => ↴)
 275        Bind  nextDeafened = !prev
 276        Do  deafenedRef.current = nextDeafened
 277        Do  applyRemoteAudioMuted(nextDeafened)
 279        When  nextDeafened
 280          Do  setMicMuted((currMuted) => ↴)
 281            Do  micMutedBeforeDeafenRef.current = currMuted
 282            Do  applyMicTrackState(true)
 283            Output  true
 285        Otherwise
 286          Bind  restoreMuted = micMutedBeforeDeafenRef.current
 287          Do  setMicMuted(restoreMuted)
 288          Do  applyMicTrackState(restoreMuted)
 290        Output  nextDeafened
 294    Bind  stopScreenShare = useCallback(() => ↴, [cleanupPeerConnectionIfIdle, sendSignal, selfHost])
 295      Do  localScreenStreamRef.current?.getTracks().forEach((track) => ↴)
 296        Do  track.onended = null
 297        Do  track.stop()
 299      Do  localScreenStreamRef.current = null
 300      Do  setLocalScreenPreview(null)
 301      Do  setIsSharingScreen(false)
 303      Do  sendSignal({ type: "WEBRTC_SIGNAL", signalType: "hangup", mediaKind: "screen", senderHost: selfHost, timestamp: Date.now(), })
 311      Do  cleanupPeerConnectionIfIdle()
 314    Bind  startScreenShare = useCallback( async (selectedSourceId?: string) => ↴, [ensurePeerConnection, sendSignal, selfHost, stopScreenShare] )
 316      Bind  generation = callGeneration.current
 317      Attempt
 318        When  localScreenStreamRef.current
 319          Do  localScreenStreamRef.current.getTracks().forEach((t) => t.stop())
 320          Do  localScreenStreamRef.current = null
 323        Bind  stream: MediaStream
 325        When  selectedSourceId && window.studioBridge
 326          Do  stream = await navigator.mediaDevices.getUserMedia({ audio: false, video: { mandatory: { chromeMediaSource: "desktop", chromeMediaSourceId: selectedSourceId, maxFrameRate: 30, maxWidth: 1920, maxHeight: 1080, }, } as unknown as MediaTrackConstraints, })
 338        Otherwise
 338          When  navigator.mediaDevices.getDisplayMedia
 339            Do  stream = await navigator.mediaDevices.getDisplayMedia({ video: { frameRate: { ideal: 30, max: 30 } }, audio: false, })
 343          Otherwise
 344            Reject  new Error("Screen capture API not supported in this environment.")
 347        When  generation !== callGeneration.current
 348          Do  stream.getTracks().forEach((track) => track.stop())
 349          Output  return
 351        Bind  videoTrack = stream.getVideoTracks()[0]
 352        When  !videoTrack
 352          Reject  new Error("No video track captured.")
 354        Do  localScreenStreamRef.current = stream
 355        Do  setLocalScreenPreview(stream)
 356        Do  setIsSharingScreen(true)
 358        Do  videoTrack.onended = () => stopScreenShare()
 360        Bind  pc = ensurePeerConnection("screen")
 361        Bind  existingVideoSender = pc.getSenders().find((s) => s.track?.kind === "video")
 362        When  existingVideoSender
 363          Do  await existingVideoSender.replaceTrack(videoTrack)
 364        Otherwise
 365          Do  pc.addTrack(videoTrack, stream)
 368        Bind  offer = await pc.createOffer()
 369        Do  await pc.setLocalDescription(offer)
 371        Do  sendSignal({ type: "WEBRTC_SIGNAL", signalType: "offer", mediaKind: "screen", sdp: offer, senderHost: selfHost, timestamp: Date.now(), })
 379      Failure  err
 380        Do  console.error("[WebRTC] Failed to share screen:", err)
 386    Bind  handleIncomingSignal = useCallback( async (msg: WebRTCSignalMessage) => ↴, [ensurePeerConnection, handleCameraSignal, peerKey, resetCamera, sendSignal, selfHost] )
 388      When  msg.cameraId !== undefined
 389        When  typeof msg.cameraId === "string"
 389          Do  await handleCameraSignal({ ...msg, cameraId: msg.cameraId })
 390        Output  return
 392      When  msg.signalType === "hangup"
 393        When  msg.mediaKind === "screen"
 394          Do  setRemoteScreenStream(null)
 395        Otherwise
 395          When  msg.mediaKind === "voice"
 396            Do  resetCamera()
 397            Do  setCameraPeer(null)
 398            Do  setRemoteVoice(false)
 399            When  remoteAudioElRef.current
 399              Do  remoteAudioElRef.current.srcObject = null
 401        Output  return
 404      Bind  pc = ensurePeerConnection(msg.mediaKind)
 406      Attempt
 407        When  msg.signalType === "offer" && msg.sdp
 408          Do  await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp))
 409          When  msg.mediaKind === "voice"
 410            Do  setRemoteVoice(true)
 411            Do  setCameraPeer(msg.cameraSupported === true ? peerKey ?? null : null)
 413          Bind  answer = await pc.createAnswer()
 414          Do  await pc.setLocalDescription(answer)
 415          Do  sendSignal({ type: "WEBRTC_SIGNAL", signalType: "answer", mediaKind: msg.mediaKind, cameraSupported: msg.mediaKind === "voice" ? true : undefined, sdp: answer, senderHost: selfHost, timestamp: Date.now(), })
 424        Otherwise
 424          When  msg.signalType === "answer" && msg.sdp
 425            Do  await pc.setRemoteDescription(new RTCSessionDescription(msg.sdp))
 426            When  msg.mediaKind === "voice"
 426              Do  setCameraPeer(msg.cameraSupported === true ? peerKey ?? null : null)
 427          Otherwise
 427            When  msg.signalType === "ice-candidate" && msg.candidate
 428              Do  await pc.addIceCandidate(new RTCIceCandidate(msg.candidate))
 430      Failure  err
 431        Do  console.error("[WebRTC] Signal processing error:", err)
 437    Bind  clearCall = useCallback(() => ↴, [resetCamera, stopSpeakingMonitor])
 438      Do  callGeneration.current++
 439      Do  stopSpeakingMonitor()
 440      Do  resetCamera()
 441      Do  localAudioStreamRef.current?.getTracks().forEach((track) => track.stop())
 442      Do  localAudioStreamRef.current = null
 443      Do  localScreenStreamRef.current?.getTracks().forEach((track) => ↴)
 444        Do  track.onended = null
 445        Do  track.stop()
 447      Do  localScreenStreamRef.current = null
 448      When  remoteAudioElRef.current
 449        Do  remoteAudioElRef.current.srcObject = null
 450        Do  remoteAudioElRef.current = null
 452      When  pcRef.current
 453        Do  pcRef.current.ontrack = null
 454        Do  pcRef.current.onicecandidate = null
 455        Do  pcRef.current.onconnectionstatechange = null
 456        Do  pcRef.current.close()
 457        Do  pcRef.current = null
 459      Do  deafenedRef.current = false
 460      Do  micMutedBeforeDeafenRef.current = false
 461      Do  setVoiceActive(false)
 462      Do  setCallStartedAt(null)
 463      Do  setMicMuted(false)
 464      Do  setDeafened(false)
 465      Do  setIsSharingScreen(false)
 466      Do  setLocalScreenPreview(null)
 467      Do  setRemoteScreenStream(null)
 470    Do  useEffect(() => ↴, [clearCall, peerKey])
 471      When  lastPeer.current && lastPeer.current !== peerKey
 471        Do  clearCall()
 472      Do  lastPeer.current = peerKey
 475    Do  useEffect(() => clearCall, [clearCall])
 477    Output  { voiceActive, callStartedAt, micMuted, deafened, localSpeaking, isSharingScreen, remoteScreenStream, localScreenPreview, camera, cameraAvailable, startVoice, stopVoice, toggleMicMute, toggleDeafen, startScreenShare, stopScreenShare, handleIncomingSignal, }
~~~~


<a id="entry-33"></a>

### studio-ui/src/i18n/useI18n.tsx


~~~~text
   4  Bind  LANG_STORAGE_KEY = "ra_studio_language"
  13  Bind  I18nContext = createContext<I18nContextValue | null>(null)
  15  Bind  I18nProvider: React.FC<{ initialLanguage?: Language; children: React.ReactNode }> = ({ initialLanguage, children, }) => ↴
  19    Bind  [language, setLanguageState] = useState<Language>(() => ↴)
  20      When  initialLanguage
  20        Output  initialLanguage
  21      Bind  saved = localStorage.getItem(LANG_STORAGE_KEY)
  22      Output  saved === "en" || saved === "he" ? saved : "he"
  25    Bind  activeLang = initialLanguage ?? language
  26    Bind  dir: "rtl" | "ltr" = activeLang === "he" ? "rtl" : "ltr"
  28    Do  useEffect(() => ↴, [activeLang, dir, initialLanguage, language])
  29      When  !initialLanguage
  30        Do  localStorage.setItem(LANG_STORAGE_KEY, language)
  32      Do  document.documentElement.lang = activeLang
  33      Do  document.documentElement.dir = dir
  36    Bind  setLanguage = useCallback((lang: Language) => ↴, [])
  37      Do  setLanguageState(lang)
  40    Bind  t = useCallback( (key: TranslationKey): string => ↴, [activeLang] )
  42      Output  TRANSLATIONS[activeLang][key] ?? TRANSLATIONS.en[key]
  47    Bind  value = useMemo( () => ({ language: activeLang, dir, setLanguage, t }), [activeLang, dir, setLanguage, t] )
  55  Operation  export function useI18n(): I18nContextValue
  56    Bind  ctx = useContext(I18nContext)
  57    When  !ctx
  57      Reject  new Error("useI18n must be used inside I18nProvider")
  58    Output  ctx
~~~~


<a id="entry-34"></a>

### studio-ui/src/types/studio.ts


~~~~text
   4  Bind  STUDIO_NAME = "R&A Studio"
   5  Bind  STUDIO_VERSION = "1.0.0-alpha.3"
~~~~


<a id="entry-35"></a>

### studio-ui/src/utils/sound.ts


~~~~text
   3  Bind  sharedAudioCtx: AudioContext | null = null
   5  Operation  function getAudioContext(): AudioContext | null
   6    Attempt
   7      When  !sharedAudioCtx
   8        Bind  AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext
  11        Do  sharedAudioCtx = new AudioCtx()
  13      When  sharedAudioCtx.state === "suspended"
  14        Do  void sharedAudioCtx.resume()
  16      Output  sharedAudioCtx
  17    Failure
  18      Output  null
  22  Operation  export function playNotificationPreset(preset: NotificationSoundPreset = "cyber-chime"): void
  23    When  preset === "mute"
  23      Output  return
  24    Bind  ctx = getAudioContext()
  25    When  !ctx
  25      Output  return
  27    Bind  now = ctx.currentTime
  29    When  preset === "tactile-pulse"
  30      Bind  notes = [ { freq: 440, delay: 0, dur: 0.08, type: "triangle" as OscillatorType, peak: 0.06 }, { freq: 660, delay: 0.055, dur: 0.12, type: "sine" as OscillatorType, peak: 0.05 }, ]
  34      Do  notes.forEach((n) => ↴)
  35        Bind  osc = ctx.createOscillator()
  36        Bind  gain = ctx.createGain()
  37        Do  osc.type = n.type
  38        Do  osc.frequency.setValueAtTime(n.freq, now + n.delay)
  39        Do  gain.gain.setValueAtTime(0.0001, now + n.delay)
  40        Do  gain.gain.exponentialRampToValueAtTime(n.peak, now + n.delay + 0.01)
  41        Do  gain.gain.exponentialRampToValueAtTime(0.0001, now + n.delay + n.dur)
  42        Do  osc.connect(gain)
  43        Do  gain.connect(ctx.destination)
  44        Do  osc.start(now + n.delay)
  45        Do  osc.stop(now + n.delay + n.dur + 0.02)
  47      Output  return
  50    When  preset === "minimal-soft"
  51      Bind  osc = ctx.createOscillator()
  52      Bind  gain = ctx.createGain()
  53      Do  osc.type = "sine"
  54      Do  osc.frequency.setValueAtTime(523.25, now)
  55      Do  osc.frequency.exponentialRampToValueAtTime(587.33, now + 0.18)
  56      Do  gain.gain.setValueAtTime(0.0001, now)
  57      Do  gain.gain.exponentialRampToValueAtTime(0.038, now + 0.03)
  58      Do  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.28)
  59      Do  osc.connect(gain)
  60      Do  gain.connect(ctx.destination)
  61      Do  osc.start(now)
  62      Do  osc.stop(now + 0.3)
  63      Output  return
  67    Bind  freqs = [587.33, 880.0, 1174.66]
  68    Do  freqs.forEach((freq, idx) => ↴)
  69      Bind  start = now + idx * 0.06
  70      Bind  osc = ctx.createOscillator()
  71      Bind  gain = ctx.createGain()
  72      Do  osc.type = "sine"
  73      Do  osc.frequency.setValueAtTime(freq, start)
  74      Do  gain.gain.setValueAtTime(0.0001, start)
  75      Do  gain.gain.exponentialRampToValueAtTime(0.042 / (idx * 0.35 + 1), start + 0.014)
  76      Do  gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.24)
  77      Do  osc.connect(gain)
  78      Do  gain.connect(ctx.destination)
  79      Do  osc.start(start)
  80      Do  osc.stop(start + 0.26)
  84  Operation  export function playStudioChime(variant: "info" | "success" | "error" = "info"): void
  85    When  variant === "success"
  86      Do  playNotificationPreset("cyber-chime")
  87    Otherwise
  87      When  variant === "error"
  88        Do  playNotificationPreset("tactile-pulse")
  89      Otherwise
  90        Do  playNotificationPreset("minimal-soft")
~~~~


<a id="entry-36"></a>

### studio-ui/src/components/views/CodeVaultView.tsx


~~~~text
  13  Bind  LANGUAGES = ["ts", "js", "bash", "powershell", "json", "sql", "css", "python"]
  15  Bind  CodeVaultView: React.FC<CodeVaultViewProps> = React.memo( ({ snippets, username, onUpsertSnippet, onDeleteSnippet }) => ↴ )
  17    Bind  { t } = useI18n()
  18    Bind  [search, setSearch] = useState("")
  19    Bind  [filterKind, setFilterKind] = useState<"all" | "code" | "command" | "template">("all")
  20    Bind  [composerOpen, setComposerOpen] = useState(false)
  22    Bind  [title, setTitle] = useState("")
  23    Bind  [kind, setKind] = useState<"code" | "command" | "template">("command")
  24    Bind  [language, setLanguage] = useState("powershell")
  25    Bind  [content, setContent] = useState("")
  26    Bind  [copiedId, setCopiedId] = useState<string | null>(null)
  28    Bind  filtered = useMemo(() => ↴, [filterKind, search, snippets])
  29      Bind  q = search.trim().toLowerCase()
  30      Output  snippets.filter((item) => ↴)
  31        When  filterKind !== "all" && item.kind !== filterKind
  31          Output  false
  32        When  !q
  32          Output  true
  33        Output  ( item.title.toLowerCase().includes(q) || item.content.toLowerCase().includes(q) || item.language.toLowerCase().includes(q) )
  41    Bind  handleCreate = (e: React.FormEvent) => ↴
  42      Do  e.preventDefault()
  43      When  !title.trim() || !content.trim()
  43        Output  return
  44      Do  onUpsertSnippet({ id: `vault-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, title: title.trim(), kind, language, content: content.trim(), author: username, updatedAt: Date.now(), })
  53      Do  setTitle("")
  54      Do  setContent("")
  55      Do  setComposerOpen(false)
  58    Bind  handleCopy = async (item: VaultSnippet) => ↴
  59      Do  await navigator.clipboard.writeText(item.content)
  60      Do  setCopiedId(item.id)
  61      Do  window.setTimeout(() => setCopiedId((curr) => (curr === item.id ? null : curr)), 1500)
~~~~

Control events in visual order

~~~~text
74 button · onClick → {() => setComposerOpen((prev) => !prev)}
95 form · onSubmit → {handleCreate}
100 input · onChange → {(e) => setTitle(e.target.value)}
107 select · onChange → {(e) => setKind(e.target.value as "code" | "command" | "template")}
116 select · onChange → {(e) => setLanguage(e.target.value)}
132 textarea · onChange → {(e) => setContent(e.target.value)}
140 button · onClick → {() => setComposerOpen(false)}
162 button · onClick → {() => setFilterKind(k)}
185 input · onChange → {(e) => setSearch(e.target.value)}
229 button · onClick → {() => void handleCopy(item)}
246 button · onClick → {() => onDeleteSnippet(item.id)}
~~~~


<a id="entry-37"></a>

### studio-ui/src/components/views/DevUtilitiesView.tsx


~~~~text
   7  Operation  function generateSecureString(length: number, mode: "password" | "hex"): string
   8    Bind  bytes = new Uint8Array(length)
   9    Do  window.crypto.getRandomValues(bytes)
  11    When  mode === "hex"
  12      Output  Array.from(bytes) .map((b) => b.toString(16).padStart(2, "0")) .join("") .slice(0, length)
  18    Bind  charset = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_"
  19    Output  Array.from(bytes) .map((b) => charset[b % charset.length]) .join("")
  24  Bind  DevUtilitiesView: React.FC = React.memo(() => ↴)
  25    Bind  { language, t } = useI18n()
  26    Bind  [tab, setTab] = useState<ToolTab>("json")
  27    Bind  [copiedKey, setCopiedKey] = useState<string | null>(null)
  30    Bind  [jsonInput, setJsonInput] = useState("")
  31    Bind  [jsonError, setJsonError] = useState<string | null>(null)
  34    Bind  [secretLength, setSecretLength] = useState(24)
  35    Bind  [secretMode, setSecretMode] = useState<"password" | "hex">("password")
  36    Bind  [generatedSecret, setGeneratedSecret] = useState(() => generateSecureString(24, "password"))
  39    Bind  [b64Plain, setB64Plain] = useState("")
  40    Bind  [b64Encoded, setB64Encoded] = useState("")
  41    Bind  [b64Error, setB64Error] = useState<string | null>(null)
  42    Bind  [unixInput, setUnixInput] = useState(() => String(Math.floor(Date.now() / 1000)))
  44    Bind  copyText = async (key: string, value: string) => ↴
  45      When  !value
  45        Output  return
  46      Do  await navigator.clipboard.writeText(value)
  47      Do  setCopiedKey(key)
  48      Do  window.setTimeout(() => setCopiedKey((curr) => (curr === key ? null : curr)), 1400)
  51    Bind  handleFormatJson = (minify: boolean) => ↴
  52      Attempt
  53        Bind  parsed = JSON.parse(jsonInput)
  54        Do  setJsonInput(minify ? JSON.stringify(parsed) : JSON.stringify(parsed, null, 2))
  55        Do  setJsonError(null)
  56      Failure  err
  57        Do  setJsonError(err instanceof Error ? err.message : t("devJsonInvalid"))
  61    Bind  handleEncodeBase64 = () => ↴
  62      Attempt
  63        Bind  bytes = new TextEncoder().encode(b64Plain)
  64        Bind  binary = ""
  65        Do  bytes.forEach((b) => (binary += String.fromCharCode(b)))
  66        Do  setB64Encoded(btoa(binary))
  67        Do  setB64Error(null)
  68      Failure
  69        Do  setB64Error(t("devBase64Error"))
  73    Bind  handleDecodeBase64 = () => ↴
  74      Attempt
  75        Bind  binary = atob(b64Encoded.trim())
  76        Bind  bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0))
  77        Do  setB64Plain(new TextDecoder().decode(bytes))
  78        Do  setB64Error(null)
  79      Failure
  80        Do  setB64Error(t("devBase64Error"))
  84    Bind  parsedDate = useMemo(() => ↴, [language, unixInput])
  85      Bind  num = Number(unixInput.trim())
  86      When  !Number.isFinite(num) || unixInput.trim() === ""
  86        Output  null
  87      Bind  ms = Math.abs(num) < 1e12 ? num * 1000 : num
  88      Bind  d = new Date(ms)
  89      When  Number.isNaN(d.getTime())
  89        Output  null
  90      Output  { local: d.toLocaleString(language === "he" ? "he-IL" : "en-US"), iso: d.toISOString(), }
~~~~

Control events in visual order

~~~~text
115 button · onClick → {() => setTab(item.id)}
135 button · onClick → {() => handleFormatJson(false)}
142 button · onClick → {() => handleFormatJson(true)}
150 button · onClick → {() => void copyText("json", jsonInput)}
162 textarea · onChange → {(e) => { setJsonInput(e.target.value); setJsonError(null); }}
184 button · onClick → {() => { setSecretMode("password"); setGeneratedSecret(generateSecureString(secretLength, "password")); }}
198 button · onClick → {() => { setSecretMode("hex"); setGeneratedSecret(generateSecureString(secretLength, "hex")); }}
222 input · onChange → {(e) => { const len = Number(e.target.value); setSecretLength(len); setGeneratedSecret(generateSecureString(len, secretMode)); }}
238 button · onClick → {() => setGeneratedSecret(generateSecureString(secretLength, secretMode))}
245 button · onClick → {() => void copyText("secret", generatedSecret)}
264 textarea · onChange → {(e) => setB64Plain(e.target.value)}
271 button · onClick → {handleEncodeBase64}
278 button · onClick → {handleDecodeBase64}
288 textarea · onChange → {(e) => setB64Encoded(e.target.value)}
300 button · onClick → {() => setUnixInput(String(Math.floor(Date.now() / 1000)))}
310 input · onChange → {(e) => setUnixInput(e.target.value)}
~~~~


<a id="entry-38"></a>

### studio-ui/src/components/views/DiagnosticsView.tsx


~~~~text
  41  Bind  DiagnosticsView: React.FC<DiagnosticsViewProps> = React.memo( ({ active, engineOnline, tailscaleConnected, voiceActive, selfIp, watchedFolder, logs, onClearLogs, onCacheCleared, }) => ↴ )
  53    Bind  { t } = useI18n()
  54    Bind  [goHealth, setGoHealth] = useState<GoCoreHealth | null>(null)
  55    Bind  [checking, setChecking] = useState(false)
  56    Bind  [cacheMsg, setCacheMsg] = useState<string | null>(null)
  58    Bind  healthRequest = useRef<AbortController | null>(null)
  59    Bind  fetchGoHealth = useCallback(async () => ↴, [active])
  60      When  !active || document.hidden || healthRequest.current
  60        Output  return
  61      Bind  controller = new AbortController()
  62      Do  healthRequest.current = controller
  63      Do  setChecking(true)
  64      Bind  timer = window.setTimeout(() => controller.abort(), 1400)
  65      Attempt
  66        Bind  res = await fetch("http://127.0.0.1:8766/health", { signal: controller.signal })
  67        Bind  health = res.ok ? (await res.json()) as GoCoreHealth : null
  68        When  healthRequest.current === controller
  68          Do  setGoHealth(health)
  69      Failure
  70        When  healthRequest.current === controller
  70          Do  setGoHealth(null)
  71      Always
  72        Do  window.clearTimeout(timer)
  73        When  healthRequest.current === controller
  74          Do  healthRequest.current = null
  75          Do  setChecking(false)
  80    Do  useEffect(() => ↴, [active, fetchGoHealth])
  81      When  !active
  81        Output  return
  82      Bind  stopRequest = () => ↴
  83        Do  healthRequest.current?.abort()
  84        Do  healthRequest.current = null
  85        Do  setChecking(false)
  87      Bind  refreshWhenVisible = () => ↴
  88        When  document.hidden
  88          Do  stopRequest()
  89        Otherwise
  89          Do  void fetchGoHealth()
  91      Do  refreshWhenVisible()
  92      Bind  interval = window.setInterval(refreshWhenVisible, 6000)
  93      Do  document.addEventListener("visibilitychange", refreshWhenVisible)
  94      Output  () => ↴
  95        Do  window.clearInterval(interval)
  96        Do  document.removeEventListener("visibilitychange", refreshWhenVisible)
  97        Do  stopRequest()
 101    Bind  handleClearCache = async () => ↴
 102      Attempt
 103        Do  await window.studioBridge?.clearAppCache()
 104      Failure
 107      Do  onCacheCleared()
 108      Do  setCacheMsg(t("diagCacheCleared"))
 109      Do  window.setTimeout(() => setCacheMsg(null), 3200)
 112    Bind  levelColor = (level: DiagnosticLogEntry["level"]) => ↴
 113      When  level === "success"
 113        Output  "text-studio-emerald"
 114      When  level === "warn"
 114        Output  "text-studio-amber"
 115      When  level === "error"
 115        Output  "text-studio-crimson"
 116      Output  "text-studio-accent"
~~~~

Control events in visual order

~~~~text
130 button · onClick → {() => void fetchGoHealth()}
140 button · onClick → {() => void handleClearCache()}
267 button · onClick → {onClearLogs}
~~~~


<a id="entry-39"></a>

### studio-ui/src/components/views/LiveSyncView.tsx


~~~~text
  14  Bind  LiveSyncView: React.FC<LiveSyncViewProps> = React.memo( ({ watchedFolder, lastSnapshot, activities, onSelectFolder, onCreateSnapshot }) => ↴ )
  16    Bind  { t } = useI18n()
~~~~

Control events in visual order

~~~~text
55 button · onClick → {onSelectFolder}
64 button · onClick → {onCreateSnapshot}
~~~~


<a id="entry-40"></a>

### studio-ui/src/components/views/SettingsView.tsx


~~~~text
  75  Bind  FlagIL: React.FC = () => ( 〈view〉 )
  85  Bind  FlagUS: React.FC = () => ( 〈view〉 )
  97  Bind  LANGUAGE_OPTIONS: Array<{ value: Language; label: string; flag: React.ReactNode }> = [ { value: "he", label: "עברית (Hebrew)", flag: 〈view〉 }, { value: "en", label: "English", flag: 〈view〉 }, ]
 102  Bind  ACCENT_OPTIONS: Array<{ id: NotificationAccent; hex: string; labelKey: "accentCyan" | "accentElectric" | "accentEmerald" | "accentAmber" }> = [ { id: "cyan", hex: "#38BDF8", labelKey: "accentCyan" }, { id: "electric", hex: "#3B82F6", labelKey: "accentElectric" }, { id: "emerald", hex: "#10B981", labelKey: "accentEmerald" }, { id: "amber", hex: "#F59E0B", labelKey: "accentAmber" }, ]
 109  Bind  SettingsView: React.FC<SettingsViewProps> = React.memo( ({ activeTab, onSelectTab, themeMode, onSetThemeMode, notifSettings, onUpdateNotifSettings, onSendTestNotification, identity, onUpdateProfile, onChangePassword, onDeleteProfile, selfIp, tailscaleConnected, pollIntervalMs, onChangePollInterval, lowResourceMode, onToggleLowResource, onExportProfile, onImportProfile, onLockAndSignOut, showFloatingCallBar, onToggleFloatingCallBar, onReplayOnboarding, }) => ↴ )
 135    Bind  { language, setLanguage, t } = useI18n()
 138    Bind  [langMenuOpen, setLangMenuOpen] = useState(false)
 139    Bind  [menuPos, setMenuPos] = useState({ top: 0, left: 0, width: 280 })
 140    Bind  triggerRef = useRef<HTMLButtonElement | null>(null)
 141    Bind  portalMenuRef = useRef<HTMLDivElement | null>(null)
 144    Bind  [editName, setEditName] = useState(identity.username)
 145    Bind  [profileFeedback, setProfileFeedback] = useState<{ ok: boolean; text: string } | null>(null)
 146    Bind  [currentPw, setCurrentPw] = useState("")
 147    Bind  [newPw, setNewPw] = useState("")
 148    Bind  [confirmPw, setConfirmPw] = useState("")
 149    Bind  [pwFeedback, setPwFeedback] = useState<{ ok: boolean; text: string } | null>(null)
 150    Bind  [deletePw, setDeletePw] = useState("")
 151    Bind  [deleteError, setDeleteError] = useState<string | null>(null)
 153    Do  useEffect(() => ↴, [identity.username])
 154      Do  setEditName(identity.username)
 157    Bind  openLangMenu = () => ↴
 158      When  triggerRef.current
 159        Bind  r = triggerRef.current.getBoundingClientRect()
 160        Do  setMenuPos({ top: r.bottom + 8, left: r.left, width: r.width })
 162      Do  setLangMenuOpen((prev) => !prev)
 165    Do  useEffect(() => ↴, [langMenuOpen])
 166      When  !langMenuOpen
 166        Output  return
 167      Bind  onDown = (e: MouseEvent) => ↴
 168        Bind  target = e.target as Node
 169        When  triggerRef.current && !triggerRef.current.contains(target) && portalMenuRef.current && !portalMenuRef.current.contains(target)
 175          Do  setLangMenuOpen(false)
 178      Bind  onResize = () => setLangMenuOpen(false)
 179      Do  document.addEventListener("mousedown", onDown)
 180      Do  window.addEventListener("resize", onResize)
 181      Output  () => ↴
 182        Do  document.removeEventListener("mousedown", onDown)
 183        Do  window.removeEventListener("resize", onResize)
 187    Bind  tabs: Array<{ id: SettingsCategory; label: string; icon: React.ReactNode }> = [ { id: "general", label: t("settingsGeneral"), icon: 〈view〉 }, { id: "notifications", label: t("settingsNotifications"), icon: 〈view〉 }, { id: "security", label: t("settingsSecurity"), icon: 〈view〉 }, { id: "network", label: t("settingsNetwork"), icon: 〈view〉 }, { id: "performance", label: t("settingsPerformance"), icon: 〈view〉 }, { id: "about", label: t("settingsAbout"), icon: 〈view〉 }, ]
 196    Bind  selectedLang = LANGUAGE_OPTIONS.find((o) => o.value === language) ?? LANGUAGE_OPTIONS[0]
 198    Bind  pickLocalImage = async (field: "avatarDataUrl" | "bannerDataUrl") => ↴
 199      Do  setProfileFeedback(null)
 200      When  window.studioBridge
 201        Bind  res = await window.studioBridge.selectImage()
 202        When  res.canceled
 202          Output  return
 203        When  res.error === "IMAGE_TOO_LARGE"
 204          Do  setProfileFeedback({ ok: false, text: t("imageTooLarge") })
 205          Output  return
 207        When  res.dataUrl
 208          Bind  upd = await onUpdateProfile({ [field]: res.dataUrl })
 209          Do  setProfileFeedback({ ok: upd.success, text: upd.success ? t("profileUpdated") : upd.error || "Error", })
 214        Output  return
 218      Bind  input = document.createElement("input")
 219      Do  input.type = "file"
 220      Do  input.accept = "image/png,image/jpeg,image/webp"
 221      Do  input.onchange = () => ↴
 222        Bind  file = input.files?.[0]
 223        When  !file
 223          Output  return
 224        When  file.size > 2.5 * 1024 * 1024
 225          Do  setProfileFeedback({ ok: false, text: t("imageTooLarge") })
 226          Output  return
 228        Bind  reader = new FileReader()
 229        Do  reader.onload = async () => ↴
 230          Bind  upd = await onUpdateProfile({ [field]: String(reader.result) })
 231          Do  setProfileFeedback({ ok: upd.success, text: upd.success ? t("profileUpdated") : upd.error || "Error", })
 236        Do  reader.readAsDataURL(file)
 238      Do  input.click()
 241    Bind  handleSaveUsername = async (e: React.FormEvent) => ↴
 242      Do  e.preventDefault()
 243      Do  setProfileFeedback(null)
 244      When  editName.trim().length < 2
 245        Do  setProfileFeedback({ ok: false, text: t("usernameTooShort") })
 246        Output  return
 248      Bind  res = await onUpdateProfile({ username: editName.trim() })
 249      Do  setProfileFeedback({ ok: res.success, text: res.success ? t("profileUpdated") : t("usernameTooShort"), })
 255    Bind  handleChangePassword = async (e: React.FormEvent) => ↴
 256      Do  e.preventDefault()
 257      Do  setPwFeedback(null)
 258      When  newPw.length < 12
 259        Do  setPwFeedback({ ok: false, text: t("passwordTooShort") })
 260        Output  return
 262      When  newPw !== confirmPw
 263        Do  setPwFeedback({ ok: false, text: t("passwordMismatch") })
 264        Output  return
 266      Bind  res = await onChangePassword(currentPw, newPw)
 267      When  res.success
 268        Do  setCurrentPw("")
 269        Do  setNewPw("")
 270        Do  setConfirmPw("")
 271        Do  setPwFeedback({ ok: true, text: t("passwordChanged") })
 272      Otherwise
 273        Do  setPwFeedback({ ok: false, text: res.error === "INVALID_PASSWORD" ? t("invalidPassword") : res.error || "Error", })
 280    Bind  handleDeleteProfile = async (e: React.FormEvent) => ↴
 281      Do  e.preventDefault()
 282      Do  setDeleteError(null)
 283      When  !deletePw
 284        Do  setDeleteError(t("invalidPassword"))
 285        Output  return
 287      Bind  res = await onDeleteProfile(deletePw)
 288      When  !res.success
 289        Do  setDeleteError(res.error === "INVALID_PASSWORD" ? t("invalidPassword") : res.error || "Error")
 293    Bind  handleExport = async () => ↴
 294      Bind  res = await onExportProfile()
 295      When  res.canceled
 295        Output  return
 296      Do  setProfileFeedback({ ok: res.success, text: res.success ? t("exportSuccess") : res.error || "Error", })
 302    Bind  handleImport = async () => ↴
 303      Bind  res = await onImportProfile()
 304      When  res.canceled
 304        Output  return
 305      Do  setProfileFeedback({ ok: res.success, text: res.success ? t("importSuccess") : t("importFailed"), })
 311    Bind  soundPresets: Array<{ id: NotificationSoundPreset; label: string; muted?: boolean; }> = [ { id: "tactile-pulse", label: t("soundTactilePulse") }, { id: "cyber-chime", label: t("soundCyberChime") }, { id: "minimal-soft", label: t("soundMinimalSoft") }, { id: "mute", label: t("soundMute"), muted: true }, ]
 322    Bind  positionOptions: Array<{ id: NotificationPosition; label: string; dotClass: string }> = [ { id: "top-left", label: t("posTopLeft"), dotClass: "top-2 left-2" }, { id: "top-right", label: t("posTopRight"), dotClass: "top-2 right-2" }, { id: "bottom-left", label: t("posBottomLeft"), dotClass: "bottom-2 left-2" }, { id: "bottom-right", label: t("posBottomRight"), dotClass: "bottom-2 right-2" }, ]
~~~~

Control events in visual order

~~~~text
343 button · onClick → {() => onSelectTab(tab.id)}
384 button · onClick → {openLangMenu}
422 button · onClick → {() => { setLanguage(opt.value); setLangMenuOpen(false); }}
457 button · onClick → {() => onSetThemeMode(mode)}
488 button · onClick → {onToggleFloatingCallBar}
508 button · onClick → {onReplayOnboarding}
537 button · onClick → {() => onUpdateNotifSettings({ position: pos.id })}
571 div · onClick → {() => onUpdateNotifSettings({ soundPreset: preset.id })}
590 button · onClick → {(e) => { e.stopPropagation(); playNotificationPreset(preset.id); }}
622 button · onClick → {() => onUpdateNotifSettings({ accentColor: opt.id })}
642 button · onClick → {onSendTestNotification}
669 button · onClick → {() => void pickLocalImage("bannerDataUrl")}
678 button · onClick → {() => void onUpdateProfile({ bannerDataUrl: null })}
719 button · onClick → {() => void pickLocalImage("avatarDataUrl")}
728 button · onClick → {() => void onUpdateProfile({ avatarDataUrl: null })}
738 form · onSubmit → {handleSaveUsername}
742 input · onChange → {(e) => setEditName(e.target.value)}
769 form · onSubmit → {handleChangePassword}
784 input · onChange → {(e) => setCurrentPw(e.target.value)}
791 input · onChange → {(e) => setNewPw(e.target.value)}
798 input · onChange → {(e) => setConfirmPw(e.target.value)}
831 button · onClick → {() => void handleExport()}
839 button · onClick → {() => void handleImport()}
849 button · onClick → {onLockAndSignOut}
859 form · onSubmit → {handleDeleteProfile}
872 input · onChange → {(e) => setDeletePw(e.target.value)}
941 button · onClick → {() => onChangePollInterval(ms)}
963 button · onClick → {onToggleLowResource}
~~~~


<a id="entry-41"></a>

### studio-ui/src/components/views/SnapshotsTimelineView.tsx


~~~~text
  13  Operation  function formatBytes(bytes?: number): string
  14    When  !bytes || bytes <= 0
  14      Output  "—"
  15    When  bytes < 1024
  15      Output  `${bytes} B`
  16    When  bytes < 1024 * 1024
  16      Output  `${(bytes / 1024).toFixed(1)} KB`
  17    Output  `${(bytes / (1024 * 1024)).toFixed(2)} MB`
  20  Bind  SnapshotsTimelineView: React.FC<SnapshotsTimelineViewProps> = React.memo( ({ watchedFolder, snapshots, onCreateSnapshot, onUpdateNote }) => ↴ )
  22    Bind  { language, t } = useI18n()
  23    Bind  [newNote, setNewNote] = useState("")
  24    Bind  [search, setSearch] = useState("")
  25    Bind  query = search.trim().toLocaleLowerCase(language)
  26    Bind  visibleSnapshots = query ? snapshots.filter(({ fileName, note, author }) => [fileName, note, author].some((value) => value?.toLocaleLowerCase(language).includes(query)) ) : snapshots
  32    Bind  handleCreate = (e: React.FormEvent) => ↴
  33      Do  e.preventDefault()
  34      Do  onCreateSnapshot(newNote.trim())
  35      Do  setNewNote("")
  38    Bind  openInExplorer = (filePath?: string) => ↴
  39      When  filePath && window.studioBridge
  40        Do  void window.studioBridge.showItemInFolder(filePath)
~~~~

Control events in visual order

~~~~text
52 form · onSubmit → {handleCreate}
56 input · onChange → {(e) => setNewNote(e.target.value)}
76 input · onChange → {(e) => setSearch(e.target.value)}
136 input · onChange → {(e) => onUpdateNote(snap.id, e.target.value)}
146 button · onClick → {() => openInExplorer(snap.filePath)}
~~~~


<a id="entry-42"></a>

### studio-ui/src/components/views/VoiceScreenView.tsx


~~~~text
  54  Operation  function formatCallTime(startedAt: number | null, now: number): string
  55    When  !startedAt
  55      Output  "00:00"
  56    Bind  sec = Math.max(0, Math.floor((now - startedAt) / 1000))
  57    Output  `${String(Math.floor(sec / 60)).padStart(2, "0")}:${String(sec % 60).padStart(2, "0")}`
  60  Bind  VoiceScreenView: React.FC<VoiceScreenViewProps> = React.memo( ({ active, camera, cameraAvailable, username, avatarDataUrl, tailscaleConnected, onOpenNetworkSettings, peers, connectedPeer, peerStatus, voiceActive, callStartedAt, localSpeaking, micMuted, deafened, isSharingScreen, activeScreenStream, isLocalScreenPreview, onRefreshPeers, onConnectPeer, onDisconnectPeer, onStartVoice, onStopVoice, onToggleMic, onToggleDeafen, onStartScreenShare, onStopScreenShare, }) => ↴ )
  90    Bind  { language, t } = useI18n()
  91    Bind  video = cameraLabels[language]
  92    Bind  cameraButtonLabel = camera.starting ? video.busy : camera.localStream ? video.stop : video.start
  93    Bind  [pickerOpen, setPickerOpen] = useState(false)
  94    Bind  [loadingSources, setLoadingSources] = useState(false)
  95    Bind  [screenSources, setScreenSources] = useState<ScreenSourceItem[]>([])
  96    Bind  [now, setNow] = useState(Date.now())
  98    Do  useEffect(() => ↴, [callStartedAt, voiceActive])
  99      When  !voiceActive || !callStartedAt
  99        Output  return
 100      Do  setNow(Date.now())
 101      Bind  timer = window.setInterval(() => setNow(Date.now()), 1000)
 102      Output  () => window.clearInterval(timer)
 105    Bind  handleScreenShareClick = async () => ↴
 106      When  !voiceActive
 106        Output  return
 107      When  isSharingScreen
 108        Do  onStopScreenShare()
 109        Output  return
 112      When  window.studioBridge
 113        Do  setPickerOpen(true)
 114        Do  setLoadingSources(true)
 115        Attempt
 116          Bind  sources = await window.studioBridge.getScreenSources()
 117          Do  setScreenSources(sources)
 118        Always
 119          Do  setLoadingSources(false)
 121      Otherwise
 122        Do  onStartScreenShare()
 126    Bind  peerDisplayName = connectedPeer?.displayName || connectedPeer?.hostName || ""
~~~~

Control events in visual order

~~~~text
134 ScreenShareStage · onClose → {onStopScreenShare}
158 button · onClick → {onStartVoice}
187 button · onClick → {onRefreshPeers}
195 button · onClick → {onOpenNetworkSettings}
336 button · onClick → {onRefreshPeers}
382 button · onClick → {onDisconnectPeer}
391 button · onClick → {() => onConnectPeer(peer)}
410 button · onClick → {onToggleMic}
426 button · onClick → {onToggleDeafen}
447 button · onClick → {() => void handleScreenShareClick()}
470 button · onClick → {() => camera.localStream ? camera.stopCamera() : void camera.startCamera()}
488 button · onClick → {voiceActive ? onStopVoice : onStartVoice}
516 ScreenPickerModal · onSelect → {(sourceId) => { setPickerOpen(false); onStartScreenShare(sourceId); }}
520 ScreenPickerModal · onClose → {() => setPickerOpen(false)}
~~~~


<a id="entry-43"></a>

### studio-ui/src/components/views/WorkspaceView.tsx


~~~~text
  29  Bind  WorkspaceView: React.FC<WorkspaceViewProps> = React.memo( ({ cards, messages, username, onUpsertCard, onMoveCard, onDeleteCard, onSendMessage }) => ↴ )
  31    Bind  { t } = useI18n()
  32    Bind  [composerOpen, setComposerOpen] = useState(false)
  33    Bind  [chatOpen, setChatOpen] = useState(false)
  34    Bind  [kind, setKind] = useState<"note" | "code">("note")
  35    Bind  [column, setColumn] = useState<BoardColumnId>("todo")
  36    Bind  [title, setTitle] = useState("")
  37    Bind  [body, setBody] = useState("")
  38    Bind  [dragOverCol, setDragOverCol] = useState<BoardColumnId | null>(null)
  39    Bind  [copiedId, setCopiedId] = useState<string | null>(null)
  40    Bind  [chatText, setChatText] = useState("")
  41    Bind  [editingCardId, setEditingCardId] = useState<string | null>(null)
  42    Bind  chatFeedRef = useRef<HTMLDivElement | null>(null)
  44    Do  useLayoutEffect(() => ↴, [chatOpen, messages])
  45      Bind  feed = chatFeedRef.current
  46      When  !chatOpen || !feed
  46        Output  return
  49      Bind  frame = window.requestAnimationFrame(() => ↴)
  50        Do  feed.scrollTo({ top: feed.scrollHeight, behavior: "smooth" })
  52      Output  () => window.cancelAnimationFrame(frame)
  55    Bind  columns: Array<{ id: BoardColumnId; label: string; dot: string }> = [ { id: "todo", label: t("colTodo"), dot: "bg-studio-muted" }, { id: "in_progress", label: t("colInProgress"), dot: "bg-studio-accent" }, { id: "done", label: t("colDone"), dot: "bg-studio-emerald" }, ]
  61    Bind  handleCreate = (e: React.FormEvent) => ↴
  62      Do  e.preventDefault()
  63      When  !title.trim()
  63        Output  return
  64      Do  onUpsertCard({ id: editingCardId || `card-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, column, kind, title: title.trim(), body: body.trim(), language: kind === "code" ? "ts" : undefined, author: username, updatedAt: Date.now(), })
  74      Do  setTitle("")
  75      Do  setBody("")
  76      Do  setEditingCardId(null)
  77      Do  setComposerOpen(false)
  80    Bind  handleEdit = (card: BoardCard) => ↴
  81      Do  setEditingCardId(card.id)
  82      Do  setKind(card.kind)
  83      Do  setColumn(card.column)
  84      Do  setTitle(card.title)
  85      Do  setBody(card.body)
  86      Do  setComposerOpen(true)
  89    Bind  handleCopy = async (card: BoardCard) => ↴
  90      Attempt
  91        Do  await navigator.clipboard.writeText(card.body)
  92        Do  setCopiedId(card.id)
  93        Do  window.setTimeout(() => setCopiedId(null), 1500)
  94      Failure
~~~~

Control events in visual order

~~~~text
114 button · onClick → {() => setChatOpen((prev) => !prev)}
127 button · onClick → {() => { setEditingCardId(null); setTitle(""); setBody(""); setComposerOpen((prev) => !prev); }}
149 motion.form · onSubmit → {handleCreate}
155 button · onClick → {() => setKind("note")}
167 button · onClick → {() => setKind("code")}
179 select · onChange → {(e) => setColumn(e.target.value as BoardColumnId)}
193 input · onChange → {(e) => setTitle(e.target.value)}
201 textarea · onChange → {(e) => setBody(e.target.value)}
210 button · onClick → {() => setComposerOpen(false)}
238 button · onClick → {() => setComposerOpen(true)}
252 div · onDragOver → {(e) => { e.preventDefault(); setDragOverCol(col.id); }}
256 div · onDragLeave → {() => setDragOverCol(null)}
257 div · onDrop → {(e) => { e.preventDefault(); setDragOverCol(null); const id = e.dataTransfer.getData("text/plain"); if (id) onMoveCard(id, col.id); }}
289 div · onDragStart → {(e) => e.dataTransfer.setData("text/plain", card.id)}
304 button · onClick → {() => void handleCopy(card)}
316 button · onClick → {() => handleEdit(card)}
324 button · onClick → {() => onDeleteCard(card.id)}
391 form · onSubmit → {(e) => { e.preventDefault(); if (!chatText.trim()) return; onSendMessage(chatText.trim()); setChatText(""); }}
403 input · onChange → {(e) => setChatText(e.target.value)}
~~~~


<a id="entry-44"></a>

### installer/electron/main.ts


~~~~text
  12  Bind  DEV_SERVER_URL = app.isPackaged ? undefined : process.env.VITE_DEV_SERVER_URL
  13  Bind  DIST_DIR = path.resolve(__dirname, "..", "dist")
  14  Bind  PRELOAD_PATH = path.resolve(__dirname, "preload.js")
  16  Bind  INSTALLER_PAGE = path.join(DIST_DIR, "index.html")
  17  Bind  installerWindow: BrowserWindow | null = null
  18  Bind  installInProgress = false
  19  Bind  installedExecutable: string | null = null
  21  Operation  function isInstallerUrl(value: string): boolean
  22    Attempt
  23      Bind  url = new URL(value)
  24      Output  DEV_SERVER_URL ? url.origin === new URL(DEV_SERVER_URL).origin : url.href === pathToFileURL(INSTALLER_PAGE).href
  27    Failure
  28      Output  false
  32  Operation  function isInstallerSender(event: IpcMainEvent | IpcMainInvokeEvent): boolean
  33    Bind  frame = event.senderFrame
  34    Output  !!installerWindow && !installerWindow.isDestroyed() && !!frame && event.sender === installerWindow.webContents && frame === event.sender.mainFrame && isInstallerUrl(frame.url)
  39  Operation  function isInstallOptions(value: unknown): value is InstallOptions
  40    When  !value || typeof value !== "object"
  40      Output  false
  41    Bind  options = value as Partial<InstallOptions>
  42    When  typeof options.targetDir !== "string" || !path.isAbsolute(options.targetDir)
  42      Output  false
  43    Bind  target = path.resolve(options.targetDir)
  44    Output  target !== path.parse(target).root && typeof options.createDesktopShortcut === "boolean" && typeof options.launchOnStartup === "boolean"
  48  Operation  function createInstallerWindow(): void
  49    Do  installerWindow = new BrowserWindow({ width: 760, height: 480, resizable: false, maximizable: false, fullscreenable: false, frame: false, transparent: true, backgroundColor: "#00000000", center: true, title: "TailStudio 1.0.0-alpha.3 — Installer", webPreferences: { preload: PRELOAD_PATH, contextIsolation: true, nodeIntegration: false, }, })
  67    Do  installerWindow.on("close", (event) => ↴)
  68      When  installInProgress
  68        Do  event.preventDefault()
  70    Do  installerWindow.webContents.setWindowOpenHandler(() => ({ action: "deny" }))
  71    Do  installerWindow.webContents.on("will-navigate", (event, url) => ↴)
  72      When  !isInstallerUrl(url)
  72        Do  event.preventDefault()
  74    Do  installerWindow.webContents.on("will-redirect", (event, url) => ↴)
  75      When  !isInstallerUrl(url)
  75        Do  event.preventDefault()
  78    When  DEV_SERVER_URL
  79      Do  void installerWindow.loadURL(DEV_SERVER_URL)
  80    Otherwise
  81      Do  void installerWindow.loadFile(INSTALLER_PAGE)
  85  Operation  function registerIpc(): void
  86    Do  ipcMain.handle("installer:default-dir", () => getDefaultInstallDir())
  88    Do  ipcMain.handle("installer:browse-dir", async (_event, currentPath: string) => ↴)
  89      Bind  result = await dialog.showOpenDialog({ title: "Select TailStudio Installation Directory", defaultPath: currentPath || getDefaultInstallDir(), properties: ["openDirectory", "createDirectory"], })
  94      When  result.canceled || result.filePaths.length === 0
  94        Output  null
  95      Output  result.filePaths[0]
  98    Do  ipcMain.handle("installer:check-tailscale", async () => ↴)
  99      Output  checkTailscaleStatus()
 102    Do  ipcMain.on("installer:open-tailscale-url", () => ↴)
 103      Do  void shell.openExternal("https://tailscale.com/download/windows")
 106    Do  ipcMain.handle("installer:start", async (event, options: unknown) => ↴)
 107      When  !isInstallerSender(event)
 107        Reject  new Error("Untrusted installer window.")
 108      When  !isInstallOptions(options)
 109        Output  { success: false, targetDir: "", error: "Choose a valid installation folder." }
 111      When  installInProgress
 112        Output  { success: false, targetDir: options.targetDir, error: "Installation is already running." }
 114      Do  installInProgress = true
 115      Do  installedExecutable = null
 116      Attempt
 117        Bind  result = await runWindowsInstallation(options, (progress) => ↴)
 118          When  !event.sender.isDestroyed()
 118            Do  event.sender.send("installer:progress", progress)
 120        When  result.success
 120          Do  installedExecutable = result.executablePath ?? null
 121        Output  result
 122      Always
 123        Do  installInProgress = false
 127    Do  ipcMain.handle("installer:launch-and-quit", async (event) => ↴)
 128      When  !isInstallerSender(event) || !installedExecutable || installInProgress
 128        Output  false
 129      When  !(await launchInstalledStudio(installedExecutable))
 129        Output  false
 130      Do  app.quit()
 131      Output  true
 134    Do  ipcMain.on("installer:minimize", () => installerWindow?.minimize())
 135    Do  ipcMain.on("installer:close", () => app.quit())
 138  Do  app.whenReady().then(() => ↴)
 139    Do  registerIpc()
 140    Do  createInstallerWindow()
 143  Do  app.on("window-all-closed", () => ↴)
 144    Do  app.quit()
~~~~


<a id="entry-45"></a>

### installer/electron/preload.ts


~~~~text
   3  Bind  installerBridge = { getDefaultDir: (): Promise<string> => ipcRenderer.invoke("installer:default-dir"), browseDirectory: (currentPath: string): Promise<string | null> => ipcRenderer.invoke("installer:browse-dir", currentPath), checkTailscale: () => ipcRenderer.invoke("installer:check-tailscale"), openTailscaleDownload: (): void => ipcRenderer.send("installer:open-tailscale-url"), startInstall: (options: { targetDir: string; createDesktopShortcut: boolean; launchOnStartup: boolean; }) => ipcRenderer.invoke("installer:start", options), launchStudioAndQuit: (): Promise<boolean> => ipcRenderer.invoke("installer:launch-and-quit"), minimizeWindow: (): void => ipcRenderer.send("installer:minimize"), closeWindow: (): void => ipcRenderer.send("installer:close"), onProgress: ( callback: (evt: { percent: number; stage: string; logLine: string }) => void ): (() => void) => ↴, }
  20    Bind  listener = ( _event: Electron.IpcRendererEvent, payload: { percent: number; stage: string; logLine: string } ) => callback(payload)
  24    Do  ipcRenderer.on("installer:progress", listener)
  25    Output  () => ipcRenderer.removeListener("installer:progress", listener)
  29  Do  contextBridge.exposeInMainWorld("installerBridge", installerBridge)
~~~~


<a id="entry-46"></a>

### installer/electron/tailscaleCheck.ts


~~~~text
   5  Bind  execFileAsync = promisify(execFile)
  16  Operation  function findTailscaleBinary(): string | null
  17    Bind  candidates = [ "C:\\Program Files\\Tailscale\\tailscale.exe", "C:\\Program Files (x86)\\Tailscale\\tailscale.exe", ]
  21    Repeat  for (const p of candidates)
  22      When  fs.existsSync(p)
  22        Output  p
  24    Output  null
  27  Operation  export async function checkTailscaleStatus(): Promise<TailscalePreflightResult>
  28    Bind  detectedPath = findTailscaleBinary()
  29    Bind  binary = detectedPath || "tailscale"
  31    Attempt
  32      Bind  { stdout: verOut } = await execFileAsync(binary, ["version"], { timeout: 4000, windowsHide: true })
  33      Bind  version = verOut.split(/\r?\n/)[0]?.trim() || "installed"
  35      Attempt
  36        Bind  { stdout: statusOut } = await execFileAsync(binary, ["status", "--json"], { timeout: 5000, windowsHide: true, maxBuffer: 2 * 1024 * 1024, })
  41        Bind  parsed = JSON.parse(statusOut)
  42        Bind  backendState = String(parsed.BackendState || "")
  43        Bind  running = backendState === "Running"
  44        Bind  ips: string[] = parsed.Self?.TailscaleIPs || []
  45        Bind  ipv4 = ips.find((ip) => /^(\d{1,3}\.){3}\d{1,3}$/.test(ip))
  46        Bind  hostName = parsed.Self?.HostName || undefined
  48        Output  { installed: true, running, version, tailscaleIp: ipv4, hostName, detail: running ? `Connected to Tailnet (${ipv4 || "active"})` : `Installed (${version}), daemon state: ${backendState || "Stopped"}`, }
  58      Failure
  59        Output  { installed: true, running: false, version, detail: `Tailscale ${version} detected, but service is not signed in or running.`, }
  66    Failure
  67      Output  { installed: Boolean(detectedPath), running: false, detail: "Tailscale was not found on this machine. Install Tailscale for P2P mesh sync.", }
~~~~


<a id="entry-47"></a>

### installer/electron/windowsInstaller.ts


~~~~text
  10  Bind  execFileAsync = promisify(execFile)
  31  Bind  APP_DISPLAY_NAME = "R&A Studio 1.0.0-alpha.3"
  32  Bind  APP_VERSION = "1.0.0-alpha.3"
  33  Bind  PUBLISHER = "RA-Studio"
  34  Bind  UNINSTALL_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio"
  35  Bind  RUN_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"
  36  Bind  RUN_REG_VALUE = "TailStudio"
  37  Bind  UNINSTALL_SCRIPT = "uninstall-ra-studio.ps1"
  38  Bind  UNINSTALL_LAUNCHER = "uninstall-ra-studio.cmd"
  40  Operation  export function getDefaultInstallDir(): string
  41    Bind  localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local")
  42    Output  path.join(localAppData, "RA-Studio")
  45  Operation  function resolvePayloadZipPath(): string
  46    When  app.isPackaged
  47      Output  path.join(process.resourcesPath, "payload.zip")
  49    Output  path.resolve(__dirname, "..", "resources", "payload.zip")
  52  Operation  function escapePsString(val: string): string
  53    Output  val.replace(/'/g, "''")
  56  Operation  async function runPowerShell(script: string): Promise<void>
  57    When  process.platform !== "win32"
  58      Output  return
  60    Do  await execFileAsync( "powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script], { timeout: 15000, windowsHide: true } )
  67  Operation  async function createWindowsShortcut( shortcutPath: string, targetExePath: string, workingDir: string, description: string ): Promise<void>
  73    Bind  ps = ` $ws = New-Object -ComObject WScript.Shell; $sc = $ws.CreateShortcut('${escapePsString(shortcutPath)}'); $sc.TargetPath = '${escapePsString(targetExePath)}'; $sc.WorkingDirectory = '${escapePsString(workingDir)}'; $sc.IconLocation = '${escapePsString(targetExePath)},0'; $sc.Description = '${escapePsString(description)}'; $sc.Save(); `.trim()
  82    Do  await runPowerShell(ps)
  85  Operation  async function writeUninstallerScript( targetDir: string, files: string[], shortcuts: string[] ): Promise<string>
  90    Bind  uninstallerPath = path.join(targetDir, UNINSTALL_LAUNCHER)
  91    Bind  scriptPath = path.join(targetDir, UNINSTALL_SCRIPT)
  92    Bind  quote = (value: string) => `\x27${escapePsString(value)}\x27`
  93    Bind  script = ` $ErrorActionPreference = "Stop" $root = $PSScriptRoot $directories = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase) function Assert-RegularPath([string]$item) { while ($true) { $entry = Get-Item -LiteralPath $item -Force -ErrorAction SilentlyContinue if ($entry -and ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Cannot uninstall through a redirected path: $item" } if ($item -eq $root) { break } $item = [IO.Path]::GetDirectoryName($item) } } try { $files = @(${files.map(quote).join(", ")}) Assert-RegularPath $root foreach ($relativePath in $files) { $file = Join-Path $root $relativePath Assert-RegularPath $file $entry = Get-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue if ($entry -and -not $entry.PSIsContainer) { Remove-Item -LiteralPath $file -Force } $parent = [IO.Path]::GetDirectoryName($file) while ($parent -ne $root) { [void]$directories.Add($parent) $parent = [IO.Path]::GetDirectoryName($parent) } } foreach ($directory in ($directories | Sort-Object Length -Descending)) { if ([IO.Directory]::Exists($directory)) { try { [IO.Directory]::Delete($directory, $false) } catch [IO.IOException] { } } } foreach ($shortcut in @(${shortcuts.map(quote).join(", ")})) { if (Test-Path -LiteralPath $shortcut -PathType Leaf) { Remove-Item -LiteralPath $shortcut -Force } } Remove-ItemProperty -LiteralPath ${quote(RUN_REG_KEY)} -Name ${quote(RUN_REG_VALUE)} -ErrorAction SilentlyContinue Remove-Item -LiteralPath ${quote(UNINSTALL_REG_KEY)} -Force -ErrorAction SilentlyContinue Remove-Item -LiteralPath $PSCommandPath -Force } catch { Write-Error "Uninstall incomplete. Close R&A Studio and try again. $($_.Exception.Message)" -ErrorAction Continue exit 1 } `
 143    Bind  launcher = `@echo off powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0${UNINSTALL_SCRIPT}" if errorlevel 1 ( pause exit /b 1 ) del /f /q "%~f0" `
 151    Do  await fsp.writeFile(scriptPath, `\uFEFF${script}`, "utf-8")
 152    Do  await fsp.writeFile(uninstallerPath, launcher, "utf-8")
 153    Output  uninstallerPath
 156  Operation  async function registerUninstallEntry( targetDir: string, exePath: string, uninstallerPath: string, estimatedSizeKb: number ): Promise<void>
 162    Bind  ps = ` New-Item -Path '${UNINSTALL_REG_KEY}' -Force | Out-Null; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'DisplayName' -Value '${escapePsString(APP_DISPLAY_NAME)}'; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'DisplayVersion' -Value '${APP_VERSION}'; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'Publisher' -Value '${PUBLISHER}'; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'InstallLocation' -Value '${escapePsString(targetDir)}'; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'DisplayIcon' -Value '${escapePsString(exePath)},0'; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'UninstallString' -Value '"${escapePsString(uninstallerPath)}"'; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'EstimatedSize' -Type DWord -Value ${Math.max(1024, Math.round(estimatedSizeKb))}; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'NoModify' -Type DWord -Value 1; Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'NoRepair' -Type DWord -Value 1; `.trim()
 174    Do  await runPowerShell(ps)
 177  Operation  async function configureStartupEntry(exePath: string, enabled: boolean): Promise<void>
 178    Bind  executable = escapePsString(exePath)
 179    Bind  command = `"${executable}"`
 180    Bind  ps = enabled ? ` New-Item -Path '${RUN_REG_KEY}' -Force | Out-Null Set-ItemProperty -LiteralPath '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}' -Value '${command}' ` : ` $current = Get-ItemPropertyValue -LiteralPath '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}' -ErrorAction SilentlyContinue if ($current -eq '${command}' -or $current -eq '${executable}') { Remove-ItemProperty -LiteralPath '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}' } `
 189    Do  await runPowerShell(ps.trim())
 192  Operation  export async function runWindowsInstallation( options: InstallOptions, emit: (evt: InstallProgressEvent) => void ): Promise<InstallResult>
 196    Bind  targetDir = path.resolve(options.targetDir)
 197    Bind  payloadPath = resolvePayloadZipPath()
 199    Attempt
 200      Do  emit({ percent: 4, stage: "Preparing destination", logLine: `[INIT] Target directory: ${targetDir}`, })
 206      Do  await fsp.mkdir(targetDir, { recursive: true })
 208      When  !fs.existsSync(payloadPath)
 209        Reject  new Error( `Payload archive missing at ${payloadPath}. Run "npm run build:release" to bundle payload.zip.` )
 214      Do  emit({ percent: 10, stage: "Reading payload archive", logLine: `[ARCHIVE] Loading ${path.basename(payloadPath)}...`, })
 220      Bind  zip = new AdmZip(payloadPath)
 221      Bind  entries = zip.getEntries()
 222      When  !entries.some((entry) => !entry.isDirectory && entry.entryName === "RA-Studio.exe")
 223        Reject  new Error("The installation archive is missing RA-Studio.exe.")
 225      Bind  installedFiles: string[] = []
 226      Bind  totalEntries = Math.max(1, entries.length)
 227      Bind  totalBytes = 0
 229      Repeat  for (let i = 0; i < entries.length; i++)
 230        Bind  entry = entries[i]
 231        Bind  normalized = entry.entryName.replace(/^[/\\]+/, "")
 232        Bind  outPath = path.resolve(targetDir, normalized)
 235        When  outPath !== targetDir && !outPath.startsWith(`${targetDir}${path.sep}`)
 236          Reject  new Error(`Blocked unsafe archive entry: ${entry.entryName}`)
 239        When  entry.isDirectory
 240          Do  await fsp.mkdir(outPath, { recursive: true })
 241        Otherwise
 242          Do  await fsp.mkdir(path.dirname(outPath), { recursive: true })
 243          Bind  data = entry.getData()
 244          Do  totalBytes += data.length
 245          Do  await fsp.writeFile(outPath, data)
 246          Do  installedFiles.push(path.relative(targetDir, outPath))
 250        When  i % 6 === 0 || i === entries.length - 1
 251          Bind  pct = Math.round(12 + ((i + 1) / totalEntries) * 66)
 252          Do  emit({ percent: pct, stage: "Extracting Studio & Engine", logLine: `[EXTRACT] ${normalized}`, })
 260      Bind  exePath = path.join(targetDir, "RA-Studio.exe")
 261      Bind  appData = process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming")
 262      Bind  startMenuDir = path.join(appData, "Microsoft", "Windows", "Start Menu", "Programs", "RA-Studio")
 263      Bind  startMenuShortcut = path.join(startMenuDir, "R&A Studio.lnk")
 264      Bind  desktopShortcut = path.join(os.homedir(), "Desktop", "R&A Studio.lnk")
 267      Do  emit({ percent: 82, stage: "Creating Start Menu entry", logLine: `[SHORTCUT] Creating Start Menu link -> ${startMenuShortcut}`, })
 272      Do  await fsp.mkdir(startMenuDir, { recursive: true })
 273      Do  await createWindowsShortcut(startMenuShortcut, exePath, targetDir, APP_DISPLAY_NAME)
 276      When  options.createDesktopShortcut
 277        Do  emit({ percent: 87, stage: "Creating Desktop shortcut", logLine: `[SHORTCUT] Creating Desktop link -> ${desktopShortcut}`, })
 282        Do  await createWindowsShortcut(desktopShortcut, exePath, targetDir, APP_DISPLAY_NAME)
 285      Do  emit({ percent: 91, stage: "Configuring Windows Startup", logLine: options.launchOnStartup ? "[REGISTRY] Enabling Studio at Windows startup" : "[REGISTRY] Disabling Studio at Windows startup for this installation", })
 292      Do  await configureStartupEntry(exePath, options.launchOnStartup)
 295      Do  emit({ percent: 95, stage: "Registering Windows Apps entry", logLine: `[REGISTRY] Registering ${APP_DISPLAY_NAME} in Windows Uninstall keys`, })
 300      Bind  shortcuts = options.createDesktopShortcut ? [startMenuShortcut, desktopShortcut] : [startMenuShortcut]
 301      Bind  uninstallerPath = await writeUninstallerScript(targetDir, installedFiles, shortcuts)
 302      Do  await registerUninstallEntry(targetDir, exePath, uninstallerPath, totalBytes / 1024)
 304      Do  emit({ percent: 100, stage: "Installation complete", logLine: `[DONE] R&A Studio 1.0.0-alpha.3 installed cleanly (${(totalBytes / (1024 * 1024)).toFixed(1)} MB).`, })
 310      Output  { success: true, executablePath: exePath, targetDir, }
 315    Failure  err
 316      Bind  message = err instanceof Error ? err.message : "Unknown installation error"
 317      Do  emit({ percent: 100, stage: "Installation failed", logLine: `[ERROR] ${message}`, })
 322      Output  { success: false, targetDir, error: message, }
 330  Operation  export function launchInstalledStudio(executablePath: string): Promise<boolean>
 331    When  !fs.existsSync(executablePath)
 331      Output  Promise.resolve(false)
 332    Output  new Promise((resolve) => ↴)
 333      Bind  child = spawn(executablePath, [], { cwd: path.dirname(executablePath), detached: true, stdio: "ignore", })
 338      Do  child.once("error", () => resolve(false))
 339      Do  child.once("spawn", () => ↴)
 340        Do  child.unref()
 341        Do  resolve(true)
~~~~


<a id="entry-48"></a>

### installer/src/main.tsx


~~~~text
   6  Do  ReactDOM.createRoot(document.getElementById("root")!).render( 〈view〉 )
~~~~


<a id="entry-49"></a>

### installer/src/components/InstallerApp.tsx


~~~~text
  13  Bind  STEPS: WizardStep[] = ["welcome", "options", "installing", "complete"]
  15  Bind  InstallerApp: React.FC = () => ↴
  16    Do  useSystemTheme()
  17    Bind  [step, setStep] = useState<WizardStep>("welcome")
  18    Bind  [tailscale, setTailscale] = useState<TailscalePreflightResult | null>(null)
  19    Bind  [checkingTs, setCheckingTs] = useState(true)
  21    Bind  [targetDir, setTargetDir] = useState("C:\\Users\\User\\AppData\\Local\\RA-Studio")
  22    Bind  [createDesktopShortcut, setCreateDesktopShortcut] = useState(true)
  23    Bind  [launchOnStartup, setLaunchOnStartup] = useState(true)
  25    Bind  [percent, setPercent] = useState(0)
  26    Bind  [stage, setStage] = useState("Preparing installation...")
  27    Bind  [logs, setLogs] = useState<string[]>([])
  28    Bind  [installResult, setInstallResult] = useState<InstallResult | null>(null)
  30    Bind  runTailscaleCheck = useCallback(async () => ↴, [])
  31      Do  setCheckingTs(true)
  32      Attempt
  33        Bind  res = await window.installerBridge?.checkTailscale()
  34        When  res
  34          Do  setTailscale(res)
  35      Always
  36        Do  setCheckingTs(false)
  40    Do  useEffect(() => ↴, [runTailscaleCheck])
  41      Do  void runTailscaleCheck()
  42      Do  void window.installerBridge?.getDefaultDir().then((dir) => ↴)
  43        When  dir
  43          Do  setTargetDir(dir)
  47    Do  useEffect(() => ↴, [])
  48      Bind  off = window.installerBridge?.onProgress((evt) => ↴)
  49        Do  setPercent(evt.percent)
  50        Do  setStage(evt.stage)
  51        Do  setLogs((prev) => [...prev.slice(-100), evt.logLine])
  53      Output  () => off?.()
  56    Bind  handleBrowse = async () => ↴
  57      Bind  picked = await window.installerBridge?.browseDirectory(targetDir)
  58      When  picked
  58        Do  setTargetDir(picked)
  61    Bind  handleStartInstall = async () => ↴
  62      Do  setStep("installing")
  63      Do  setPercent(0)
  64      Do  setLogs([])
  65      Do  setStage("Installing R&A Software Studio...")
  67      Attempt
  68        Bind  result = await window.installerBridge?.startInstall({ targetDir, createDesktopShortcut, launchOnStartup })
  69        When  !result
  69          Reject  new Error("Installer connection is unavailable.")
  70        Do  setInstallResult(result)
  71      Failure  error
  72        Do  setInstallResult({ success: false, targetDir, error: error instanceof Error ? error.message : "Installation failed." })
  74      Do  setStep("complete")
  77    Bind  currentIdx = STEPS.indexOf(step)
~~~~

Control events in visual order

~~~~text
125 button · onClick → {() => window.installerBridge?.minimizeWindow()}
134 button · onClick → {() => window.installerBridge?.closeWindow()}
151 StepWelcome · onRecheck → {() => void runTailscaleCheck()}
152 StepWelcome · onDownloadTailscale → {() => window.installerBridge?.openTailscaleDownload()}
153 StepWelcome · onNext → {() => setStep("options")}
163 StepOptions · onChangeTargetDir → {setTargetDir}
164 StepOptions · onBrowseDir → {() => void handleBrowse()}
165 StepOptions · onToggleDesktop → {() => setCreateDesktopShortcut((prev) => !prev)}
166 StepOptions · onToggleStartup → {() => setLaunchOnStartup((prev) => !prev)}
167 StepOptions · onBack → {() => setStep("welcome")}
168 StepOptions · onStartInstall → {() => void handleStartInstall()}
180 StepComplete · onLaunch → {async () => (await window.installerBridge?.launchStudioAndQuit()) ?? false}
181 StepComplete · onClose → {() => window.installerBridge?.closeWindow()}
~~~~


<a id="entry-50"></a>

### installer/src/components/StepComplete.tsx


~~~~text
  12  Bind  StepComplete: React.FC<StepCompleteProps> = ({ result, onLaunch, onClose }) => ↴
  13    Bind  [launching, setLaunching] = useState(false)
  14    Bind  [launchFailed, setLaunchFailed] = useState(false)
  16    Bind  handleLaunch = async () => ↴
  17      Do  setLaunching(true)
  18      Do  setLaunchFailed(false)
  19      Attempt
  20        When  !(await onLaunch())
  20          Do  setLaunchFailed(true)
  21      Failure
  22        Do  setLaunchFailed(true)
  23      Always
  24        Do  setLaunching(false)
~~~~

Control events in visual order

~~~~text
79 button · onClick → {onClose}
93 motion.button · onClick → {() => void handleLaunch()}
~~~~


<a id="entry-51"></a>

### installer/src/components/StepInstalling.tsx


~~~~text
  12  Bind  StepInstalling: React.FC<StepInstallingProps> = ({ percent, stage, logs }) => ↴
  13    Bind  [showDetails, setShowDetails] = useState(false)
~~~~

Control events in visual order

~~~~text
58 button · onClick → {() => setShowDetails((prev) => !prev)}
~~~~


<a id="entry-52"></a>

### installer/src/components/StepOptions.tsx


~~~~text
  17  Bind  StepOptions: React.FC<StepOptionsProps> = ({ targetDir, createDesktopShortcut, launchOnStartup, onChangeTargetDir, onBrowseDir, onToggleDesktop, onToggleStartup, onBack, onStartInstall, }) => ↴
~~~~

Control events in visual order

~~~~text
50 input · onChange → {(e) => onChangeTargetDir(e.target.value)}
55 button · onClick → {onBrowseDir}
68 motion.button · onClick → {onToggleDesktop}
93 motion.button · onClick → {onToggleStartup}
120 button · onClick → {onBack}
132 motion.button · onClick → {onStartInstall}
~~~~


<a id="entry-53"></a>

### installer/src/components/StepWelcome.tsx


~~~~text
  15  Bind  StepWelcome: React.FC<StepWelcomeProps> = ({ tailscale, checking, onRecheck, onDownloadTailscale, onNext, }) => ↴
  22    Bind  isHealthy = Boolean(tailscale?.installed && tailscale?.running)
~~~~

Control events in visual order

~~~~text
90 button · onClick → {onDownloadTailscale}
99 button · onClick → {onRecheck}
116 motion.button · onClick → {onNext}
~~~~


<a id="entry-54"></a>

### installer/src/hooks/useSystemTheme.ts


~~~~text
   3  Operation  export function useSystemTheme()
   4    Do  useEffect(() => ↴, [])
   5      Bind  media = window.matchMedia("(prefers-color-scheme: dark)")
   6      Bind  apply = () => ↴
   7        Do  document.documentElement.classList.toggle("dark", media.matches)
   9      Do  apply()
  10      Do  media.addEventListener("change", apply)
  11      Output  () => media.removeEventListener("change", apply)
~~~~


<a id="entry-55"></a>

### engine/src/index.ts


~~~~text
   8  Operation  async function bootstrap(): Promise<void>
   9    Bind  port = Number(process.env.ENGINE_PORT || DEFAULT_ENGINE_PORT)
  10    Bind  discovery = new TailscaleDiscovery()
  11    Bind  syncEngine = new SyncEngine()
  12    Bind  snapshotService = new SnapshotService()
  13    Bind  hub = new WsHub(discovery, syncEngine, snapshotService, port)
  15    Do  logger.info("Bootstrap", `Starting Tailscale Studio Engine (${ENGINE_VERSION}) on port ${port}...`)
  17    Do  await hub.start()
  18    Do  process.stdout.write("RA_STUDIO_ENGINE_READY\n")
  20    Bind  shuttingDown = false
  21    Bind  shutdown = async (signal: string): Promise<void> => ↴
  22      When  shuttingDown
  22        Output  return
  23      Do  shuttingDown = true
  24      Do  logger.info("Bootstrap", `Received ${signal}. Shutting down engine cleanly...`)
  25      Do  await syncEngine.stopWatching()
  26      Do  await hub.stop()
  27      Do  process.exit(0)
  30    Do  process.on("SIGINT", () => void shutdown("SIGINT"))
  31    Do  process.on("SIGTERM", () => void shutdown("SIGTERM"))
  34  Do  bootstrap().catch((err) => ↴)
  35    Do  logger.error("Bootstrap", "Fatal engine startup error", err)
  36    Do  process.exit(1)
~~~~


<a id="entry-56"></a>

### engine/src/services/snapshotService.ts


~~~~text
   9  Bind  SNAPSHOT_DIR_NAME = ".studio-snapshots"
  11  Bind  IGNORED_DIRECTORY_NAMES = new Set([ ".git", "node_modules", "dist", ".next", SNAPSHOT_DIR_NAME, ])
  19  Bind  SNAPSHOT_IGNORES = [ ...Array.from(IGNORED_DIRECTORY_NAMES, (directory) => `**/${directory}/**`), "**/.git", // Git worktrees use a file rather than a directory. "**/.DS_Store", "**/Thumbs.db", ]
  34  Operation  function buildTimestamp(): string
  35    Bind  now = new Date()
  36    Bind  pad = (n: number) => String(n).padStart(2, "0")
  37    Output  ( `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-` + `${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}` )
  43  Service  SnapshotService
  44    Operation  public async createSnapshot(sourceFolder: string): Promise<SnapshotOutput>
  45      Attempt
  46        Bind  stat = await fsp.stat(sourceFolder)
  47        When  !stat.isDirectory()
  48          Output  { success: false, error: "Selected path is not a directory." }
  51        Bind  snapshotsDir = path.join(sourceFolder, SNAPSHOT_DIR_NAME)
  52        Do  await fsp.mkdir(snapshotsDir, { recursive: true })
  54        Bind  folderSlug = path .basename(sourceFolder) .replace(/[^a-zA-Z0-9_-]/g, "_") .slice(0, 32)
  58        Bind  fileName = `${folderSlug || "repo"}-snapshot-${buildTimestamp()}-${randomUUID()}.zip`
  59        Bind  filePath = path.join(snapshotsDir, fileName)
  61        Bind  stagingDir = await fsp.mkdtemp(path.join(snapshotsDir, ".pending-"))
  62        Bind  stagingPath = path.join(stagingDir, fileName)
  63        Bind  sizeBytes: number
  64        Attempt
  65          Bind  archive = archiver("zip", { zlib: { level: 6 } })
  66          Bind  output = fs.createWriteStream(stagingPath, { flags: "wx" })
  67          Bind  writing = pipeline(archive, output)
  68          Attempt
  69            Do  archive.on("warning", (error) => archive.destroy(error))
  70            Do  archive.glob("**/*", { cwd: sourceFolder, dot: true, nocase: process.platform === "win32", ignore: SNAPSHOT_IGNORES, })
  76            Do  await Promise.all([writing, archive.finalize()])
  77          Failure  error
  78            Do  archive.destroy()
  79            Do  output.destroy()
  80            Do  await writing.catch(() => undefined)
  81            Reject  error
  83          Do  await fsp.rename(stagingPath, filePath)
  84          Do  sizeBytes = archive.pointer()
  85        Always
  86          Do  await fsp.rm(stagingDir, { recursive: true, force: true }).catch((error: unknown) => ↴)
  87            Do  logger.warn("SnapshotService", "Could not clean up snapshot staging directory", error)
  91        Do  logger.info("SnapshotService", `Created snapshot ${fileName} (${sizeBytes} bytes)`)
  93        Output  { success: true, fileName, filePath, sizeBytes, }
  99      Failure  err
 100        Bind  error = err instanceof Error ? err.message : "Failed to create snapshot"
 101        Do  logger.error("SnapshotService", error)
 102        Output  { success: false, error }
~~~~


<a id="entry-57"></a>

### engine/src/services/syncEngine.ts


~~~~text
  12  Bind  SUPPRESSION_TTL_MS = 2500
  13  Bind  MAX_SYNC_FILE_BYTES = 15 * 1024 * 1024
  15  Operation  function toPosixRelative(rootDir: string, absolutePath: string): string
  16    Output  path.relative(rootDir, absolutePath).split(path.sep).join("/")
  19  Operation  function isIgnoredPath(filePath: string): boolean
  20    Bind  segments = filePath.split(/[\\/]/)
  21    Output  segments.some( (seg) => seg === ".git" || seg === "node_modules" || seg === "dist" || seg === ".next" || seg === SNAPSHOT_DIR_NAME || seg === ".DS_Store" || seg === "Thumbs.db" )
  33  Service  SyncEngine
  34    Bind  private watcher: FSWatcher | null = null
  35    Bind  private watchedFolder: string | null = null
  36    Bind  private hostName: string = os.hostname()
  37    Bind  private watchGeneration = 0
  40    Bind  private readonly knownFileHashes = new Map<string, string>()
  41    Bind  private readonly syncedFileHashes = new Map<string, string>()
  42    Bind  private readonly suppressedPaths = new Map<string, number>()
  43    Bind  private readonly pathQueues = new Map<string, Promise<void>>()
  45    Operation  private async withPathLocks<T>(keys: string[], operation: () => Promise<T>): Promise<T>
  46      Bind  acquire = async (index: number): Promise<T> => ↴
  47        When  index >= keys.length
  47          Output  operation()
  48        Bind  key = keys[index]
  49        Bind  previous = this.pathQueues.get(key) ?? Promise.resolve()
  50        Bind  release!: () => void
  51        Bind  current = new Promise<void>((resolve) => ↴)
  51          Do  release = resolve
  52        Do  this.pathQueues.set(key, current)
  53        Do  await previous.catch(() => undefined)
  54        Attempt
  55          Output  await acquire(index + 1)
  56        Always
  57          Do  release()
  58          When  this.pathQueues.get(key) === current
  58            Do  this.pathQueues.delete(key)
  61      Output  acquire(0)
  64    Operation  private pathLockKeys(relativePath: string): string[]
  65      Bind  segments = relativePath.split(String.fromCharCode(92)).join("/").split("/")
  66      Output  segments.map((_segment, index) => segments.slice(0, index + 1).join("/"))
  69    Operation  public setHostName(name: string): void
  70      When  name.trim()
  71        Do  this.hostName = name.trim()
  75    Operation  public getWatchedFolder(): string | null
  76      Output  this.watchedFolder
  79    Operation  public acknowledgeLocalChange(payload: FileSyncPayload): void
  80      When  !this.watchedFolder
  80        Output  return
  81      When  payload.hash && this.knownFileHashes.get(payload.relativePath) === payload.hash
  82        Do  this.syncedFileHashes.set(payload.relativePath, payload.hash)
  83      Otherwise
  83        When  payload.action === "unlink" && !this.knownFileHashes.has(payload.relativePath)
  84          Do  this.syncedFileHashes.delete(payload.relativePath)
  88    Operation  public async startWatching(folderPath: string): Promise<void>
  89      Bind  resolved = path.resolve(folderPath)
  90      Bind  stats = await fsp.stat(resolved)
  91      When  !stats.isDirectory()
  92        Reject  new Error(`Target path is not a directory: ${resolved}`)
  95      Do  await this.stopWatching()
  97      Do  this.watchedFolder = resolved
  98      Do  this.knownFileHashes.clear()
  99      Do  this.suppressedPaths.clear()
 101      Do  this.watcher = chokidar.watch(resolved, { ignored: isIgnoredPath, persistent: true, ignoreInitial: true, followSymlinks: false, awaitWriteFinish: { stabilityThreshold: 160, pollInterval: 50, }, })
 112      Do  this.watcher .on("add", (filePath) => void this.handleLocalEvent("add", filePath)) .on("change", (filePath) => void this.handleLocalEvent("change", filePath)) .on("unlink", (filePath) => void this.handleLocalEvent("unlink", filePath)) .on("addDir", (dirPath) => void this.handleLocalEvent("addDir", dirPath)) .on("unlinkDir", (dirPath) => void this.handleLocalEvent("unlinkDir", dirPath)) .on("error", (err) => ↴)
 119        Do  logger.error("SyncEngine", "Watcher error", err)
 122      Do  logger.info("SyncEngine", `Watching repository folder: ${resolved}`)
 125    Operation  public async stopWatching(): Promise<void>
 126      Do  this.watchGeneration += 1
 127      When  this.watcher
 128        Do  await this.watcher.close()
 129        Do  this.watcher = null
 130        Do  logger.info("SyncEngine", `Stopped watching: ${this.watchedFolder}`)
 132      Do  this.watchedFolder = null
 133      Do  this.knownFileHashes.clear()
 134      Do  this.syncedFileHashes.clear()
 135      Do  this.suppressedPaths.clear()
 138    Operation  private markSuppressed(relativePath: string): void
 139      Do  this.suppressedPaths.set(relativePath, Date.now() + SUPPRESSION_TTL_MS)
 142    Operation  private isSuppressed(relativePath: string): boolean
 143      Bind  expiry = this.suppressedPaths.get(relativePath)
 144      When  !expiry
 144        Output  false
 145      When  Date.now() > expiry
 146        Do  this.suppressedPaths.delete(relativePath)
 147        Output  false
 149      Output  true
 152    Operation  private async resolveSafeTarget(relativePath: string): Promise<string | null>
 153      When  !this.watchedFolder || typeof relativePath !== "string" || relativePath.length > 1024
 154        Output  null
 159      When  relativePath.includes("\0") || path.isAbsolute(relativePath) || /^[a-zA-Z]:/.test(relativePath) || relativePath.startsWith("\\\\") || relativePath.startsWith("//")
 166        Do  logger.warn("SyncEngine", `Blocked absolute or malformed remote path: ${relativePath}`)
 167        Output  null
 170      Bind  segments = relativePath.replace(/\\/g, "/").split("/")
 171      When  segments.length === 0 || segments.some((part) => !part || part === "." || part === "..")
 172        Do  logger.warn("SyncEngine", `Blocked traversal path: ${relativePath}`)
 173        Output  null
 176      Attempt
 177        Bind  root = await fsp.realpath(this.watchedFolder)
 178        Bind  cursor = root
 179        Repeat  for (const segment of segments)
 180          Do  cursor = path.join(cursor, segment)
 181          Attempt
 182            Bind  stat = await fsp.lstat(cursor)
 183            When  stat.isSymbolicLink()
 184              Do  logger.warn("SyncEngine", `Blocked symlink target: ${relativePath}`)
 185              Output  null
 187          Failure  err
 188            When  (err as NodeJS.ErrnoException).code !== "ENOENT"
 188              Reject  err
 192        Bind  resolvedTarget = path.resolve(root, ...segments)
 193        Bind  rootWithSep = root.endsWith(path.sep) ? root : `${root}${path.sep}`
 194        When  !resolvedTarget.startsWith(rootWithSep)
 195          Do  logger.warn("SyncEngine", `Blocked unsafe path traversal attempt: ${relativePath}`)
 196          Output  null
 198        Output  resolvedTarget
 199      Failure  err
 200        Do  logger.warn("SyncEngine", "Unable to resolve watched root safely", err)
 201        Output  null
 205    Operation  private async handleLocalEvent(action: FileSyncAction, absolutePath: string): Promise<void>
 206      When  !this.watchedFolder
 206        Output  return
 207      Bind  relativePath = toPosixRelative(this.watchedFolder, absolutePath)
 208      When  !relativePath || relativePath.startsWith("..")
 208        Output  return
 209      Output  this.withPathLocks(this.pathLockKeys(relativePath), () => this.handleLocalEventLocked(action, absolutePath))
 212    Operation  private async handleLocalEventLocked(action: FileSyncAction, absolutePath: string): Promise<void>
 213      When  !this.watchedFolder
 213        Output  return
 215      Bind  relativePath = toPosixRelative(this.watchedFolder, absolutePath)
 216      When  !relativePath || relativePath.startsWith("..") || isIgnoredPath(relativePath)
 217        Output  return
 221      When  this.isSuppressed(relativePath)
 222        Do  logger.debug("SyncEngine", `Suppressed echo event (${action}) for ${relativePath}`)
 223        Output  return
 226      When  action === "add" || action === "change"
 227        Attempt
 228          Bind  stat = await fsp.lstat(absolutePath)
 229          When  stat.isSymbolicLink() || !stat.isFile()
 230            Do  logger.warn("SyncEngine", `Skipped symbolic link or non-regular file: ${relativePath}`)
 231            Output  return
 233          When  stat.size > MAX_SYNC_FILE_BYTES
 234            Do  logger.warn( "SyncEngine", `Skipped oversized file (${stat.size} bytes): ${relativePath}` )
 238            Output  return
 241          Bind  buffer = await fsp.readFile(absolutePath)
 242          Bind  nextHash = hashBuffer(buffer)
 243          Bind  prevHash = this.knownFileHashes.get(relativePath)
 246          When  prevHash === nextHash
 247            Do  logger.debug("SyncEngine", `Identical hash skipped for ${relativePath}`)
 248            Output  return
 251          Do  this.knownFileHashes.set(relativePath, nextHash)
 253          Bind  payload: FileSyncPayload = { action, relativePath, contentBase64: buffer.toString("base64"), hash: nextHash, originHost: this.hostName, direction: "outbound", timestamp: Date.now(), }
 263          Do  this.emit("localChange", payload)
 264        Failure  err
 265          Do  logger.warn("SyncEngine", `Failed reading local file ${relativePath}`, err)
 267        Output  return
 270      When  action === "unlink"
 271        Do  this.knownFileHashes.delete(relativePath)
 274      Bind  payload: FileSyncPayload = { action, relativePath, originHost: this.hostName, direction: "outbound", timestamp: Date.now(), }
 281      Do  this.emit("localChange", payload)
 284    Operation  public async applyRemoteChange(payload: FileSyncPayload): Promise<boolean>
 285      When  !payload || typeof payload.relativePath !== "string"
 285        Output  false
 286      Bind  generation = this.watchGeneration
 287      Output  this.withPathLocks(this.pathLockKeys(payload.relativePath), () => ↴)
 288        When  generation !== this.watchGeneration
 288          Output  Promise.resolve(false)
 289        Output  this.applyRemoteChangeLocked(payload, generation)
 293    Operation  private async applyRemoteChangeLocked(payload: FileSyncPayload, generation: number): Promise<boolean>
 294      When  !payload || typeof payload !== "object" || typeof payload.relativePath !== "string" || !["add", "change", "unlink", "addDir", "unlinkDir"].includes(payload.action)
 300        Do  logger.warn("SyncEngine", "Rejected malformed remote file event.")
 301        Output  false
 304      When  !this.watchedFolder
 305        Do  logger.warn("SyncEngine", "Received remote file event but no folder is currently watched.")
 306        Output  false
 309      When  isIgnoredPath(payload.relativePath)
 310        Output  false
 313      Bind  targetPath = await this.resolveSafeTarget(payload.relativePath)
 314      When  generation !== this.watchGeneration || !targetPath
 315        Output  false
 318      Attempt
 319        When  payload.action === "add" || payload.action === "change"
 320          When  typeof payload.contentBase64 !== "string" || payload.contentBase64.length > 20 * 1024 * 1024
 321            Do  logger.warn("SyncEngine", "Rejected missing or oversized remote file payload.")
 322            Output  false
 324          When  !/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(payload.contentBase64)
 325            Do  logger.warn("SyncEngine", `Rejected malformed base64 payload: ${payload.relativePath}`)
 326            Output  false
 328          Bind  buffer = Buffer.from(payload.contentBase64, "base64")
 329          When  buffer.length > MAX_SYNC_FILE_BYTES || buffer.toString("base64") !== payload.contentBase64
 330            Do  logger.warn("SyncEngine", `Rejected invalid or oversized decoded file: ${payload.relativePath}`)
 331            Output  false
 333          Bind  actualHash = hashBuffer(buffer)
 334          When  typeof payload.hash !== "string" || !/^[a-f0-9]{64}$/i.test(payload.hash) || payload.hash.toLowerCase() !== actualHash
 335            Do  logger.warn("SyncEngine", `Rejected file with invalid content hash: ${payload.relativePath}`)
 336            Output  false
 338          Bind  incomingHash = actualHash
 340          Bind  stat = await fsp.lstat(targetPath).catch((error: NodeJS.ErrnoException) => ↴)
 341            When  error.code === "ENOENT"
 341              Output  null
 342            Reject  error
 344          When  stat && (!stat.isFile() || stat.size > MAX_SYNC_FILE_BYTES)
 344            Output  false
 345          Bind  currentHash = stat ? await hashFile(targetPath) : null
 346          When  generation !== this.watchGeneration
 346            Output  false
 347          Bind  sharedHash = this.syncedFileHashes.get(payload.relativePath) ?? null
 349          When  currentHash === incomingHash
 350            Do  this.syncedFileHashes.set(payload.relativePath, incomingHash)
 351            Do  this.knownFileHashes.set(payload.relativePath, incomingHash)
 352            Output  true
 356          When  currentHash !== sharedHash
 357            Do  this.emit("syncConflict", { relativePath: payload.relativePath, localHash: currentHash ?? "", remoteHash: incomingHash, originHost: payload.originHost, detectedAt: Date.now(), })
 364            Do  logger.warn("SyncEngine", `Conflict detected; preserved local file: ${payload.relativePath}`)
 365            Output  false
 368          Do  this.markSuppressed(payload.relativePath)
 370          Do  await fsp.mkdir(path.dirname(targetPath), { recursive: true })
 371          When  generation !== this.watchGeneration
 371            Output  false
 372          Bind  safeTargetAfterCreate = await this.resolveSafeTarget(payload.relativePath)
 373          When  generation !== this.watchGeneration || !safeTargetAfterCreate || safeTargetAfterCreate !== targetPath
 373            Output  false
 374          Bind  parentRealPath = await fsp.realpath(path.dirname(targetPath))
 375          Bind  rootRealPath = await fsp.realpath(this.watchedFolder)
 376          Bind  rootPrefix = rootRealPath.endsWith(path.sep) ? rootRealPath : `${rootRealPath}${path.sep}`
 377          When  parentRealPath !== rootRealPath && !parentRealPath.startsWith(rootPrefix)
 377            Output  false
 378          Bind  tempPath = `${targetPath}.${process.pid}.${crypto.randomBytes(8).toString("hex")}.tmp`
 379          Attempt
 380            Do  await fsp.writeFile(tempPath, buffer, { flag: "wx", mode: 0o600 })
 381            Bind  finalCheck = await this.resolveSafeTarget(payload.relativePath)
 382            When  generation !== this.watchGeneration || !finalCheck || finalCheck !== targetPath
 382              Output  false
 383            Do  await fsp.rename(tempPath, targetPath)
 384          Always
 385            Do  await fsp.rm(tempPath, { force: true }).catch(() => undefined)
 387          Do  this.knownFileHashes.set(payload.relativePath, incomingHash)
 388          Do  this.syncedFileHashes.set(payload.relativePath, incomingHash)
 389          Do  logger.info("SyncEngine", `Applied remote ${payload.action}: ${payload.relativePath}`)
 390          Output  true
 393        When  payload.action === "unlink"
 394          Do  this.knownFileHashes.delete(payload.relativePath)
 395          Do  this.syncedFileHashes.delete(payload.relativePath)
 396          Do  this.markSuppressed(payload.relativePath)
 397          When  generation !== this.watchGeneration
 397            Output  false
 398          Do  await fsp.rm(targetPath, { force: true })
 399          Do  logger.info("SyncEngine", `Applied remote unlink: ${payload.relativePath}`)
 400          Output  true
 403        When  payload.action === "addDir"
 404          Do  this.markSuppressed(payload.relativePath)
 405          When  generation !== this.watchGeneration
 405            Output  false
 406          Do  await fsp.mkdir(targetPath, { recursive: true })
 407          Output  true
 410        When  payload.action === "unlinkDir"
 411          Do  this.markSuppressed(payload.relativePath)
 412          When  generation !== this.watchGeneration
 412            Output  false
 413          Do  await fsp.rm(targetPath, { recursive: true, force: true })
 414          Output  true
 417        Output  false
 418      Failure  err
 419        Do  logger.error("SyncEngine", `Failed applying remote ${payload.action} on ${payload.relativePath}`, err)
 420        Output  false
~~~~


<a id="entry-58"></a>

### engine/src/services/tailscaleDiscovery.ts


~~~~text
   9  Bind  execFileAsync = promisify(execFile)
  34  Bind  IPV4_REGEX = /^(\d{1,3}\.){3}\d{1,3}$/
  35  Bind  MIN_POLL_MS = 5000
  36  Bind  MAX_POLL_MS = 60000
  38  Bind  IGNORED_STUB_HOSTNAMES = new Set([ "device-of-shared-to-user", "unknown-node", "localhost", "", ])
  45  Operation  function resolveTailscaleBinary(): string
  46    When  process.env.TAILSCALE_BIN
  46      Output  process.env.TAILSCALE_BIN
  48    Bind  platform = os.platform()
  49    Bind  candidates: string[] = []
  51    When  platform === "win32"
  52      Do  candidates.push( "C:\\Program Files\\Tailscale\\tailscale.exe", "C:\\Program Files (x86)\\Tailscale\\tailscale.exe" )
  56    Otherwise
  56      When  platform === "darwin"
  57        Do  candidates.push( "/Applications/Tailscale.app/Contents/MacOS/Tailscale", "/usr/local/bin/tailscale", "/opt/homebrew/bin/tailscale" )
  62      Otherwise
  63        Do  candidates.push("/usr/bin/tailscale", "/usr/local/bin/tailscale")
  66    Repeat  for (const candidate of candidates)
  67      When  fs.existsSync(candidate)
  67        Output  candidate
  70    Output  "tailscale"
  73  Operation  function extractIPv4(ips?: string[]): string
  74    When  !Array.isArray(ips) || ips.length === 0
  74      Output  ""
  75    Output  ips.find((ip) => IPV4_REGEX.test(ip)) ?? ""
  78  Operation  function mapRawNode(key: string, raw: TailscaleNodeRaw): PeerInfo
  79    Bind  cleanDns = (raw.DNSName ?? "").replace(/\.$/, "")
  80    Bind  hostName = (raw.HostName || cleanDns.split(".")[0] || "").trim()
  81    Output  { id: raw.ID ?? key, hostName, dnsName: cleanDns, tailscaleIp: extractIPv4(raw.TailscaleIPs), os: (raw.OS ?? "").trim() || "unknown", online: Boolean(raw.Online), active: Boolean(raw.Active), lastSeen: raw.LastSeen, }
  93  Operation  function isRealPeer(peer: PeerInfo, selfIp?: string): boolean
  94    When  !peer.tailscaleIp
  94      Output  false
  95    When  selfIp && peer.tailscaleIp === selfIp
  95      Output  false
  96    Bind  normalizedHost = peer.hostName.toLowerCase()
  97    When  IGNORED_STUB_HOSTNAMES.has(normalizedHost)
  97      Output  false
  98    When  normalizedHost.startsWith("device-of-shared")
  98      Output  false
  99    Output  true
 102  Operation  function deduplicatePeers(rawPeers: PeerInfo[]): PeerInfo[]
 103    Bind  byIp = new Map<string, PeerInfo>()
 104    Bind  byHost = new Map<string, PeerInfo>()
 106    Repeat  for (const peer of rawPeers)
 107      Bind  ipKey = peer.tailscaleIp
 108      Bind  hostKey = peer.hostName.toLowerCase()
 110      Bind  existingByIp = byIp.get(ipKey)
 111      When  existingByIp
 112        When  !existingByIp.online && peer.online
 113          Do  byIp.set(ipKey, peer)
 114          Do  byHost.set(hostKey, peer)
 116        Do  continue
 119      Bind  existingByHost = byHost.get(hostKey)
 120      When  existingByHost
 121        When  !existingByHost.online && peer.online
 122          Do  byIp.delete(existingByHost.tailscaleIp)
 123          Do  byIp.set(ipKey, peer)
 124          Do  byHost.set(hostKey, peer)
 126        Do  continue
 129      Do  byIp.set(ipKey, peer)
 130      Do  byHost.set(hostKey, peer)
 133    Output  Array.from(byIp.values()).sort((a, b) => a.hostName.localeCompare(b.hostName))
 136  Service  TailscaleDiscovery
 137    Bind  private readonly binaryPath: string
 138    Bind  private cachedSelf: PeerInfo | null = null
 139    Bind  private cachedPeers: PeerInfo[] = []
 140    Bind  private previousOnlineMap = new Map<string, boolean>()
 141    Bind  private hasBaseline = false
 143    Bind  private pollTimer: NodeJS.Timeout | null = null
 144    Bind  private pollIntervalMs = 10000
 145    Bind  private inFlight: Promise<DiscoveryResult> | null = null
 147    Operation  constructor()
 148      Do  super()
 149      Do  this.binaryPath = resolveTailscaleBinary()
 152    Operation  public getSelf(): PeerInfo | null
 153      Output  this.cachedSelf
 156    Operation  public getCachedPeers(): PeerInfo[]
 157      Output  this.cachedPeers
 160    Operation  public getPollIntervalMs(): number
 161      Output  this.pollIntervalMs
 164    Operation  public startBackgroundMonitoring(intervalMs = 10000): void
 165      Do  this.setPollInterval(intervalMs)
 168    Operation  public setPollInterval(intervalMs: number): void
 169      Bind  clamped = Math.max(MIN_POLL_MS, Math.min(MAX_POLL_MS, Math.round(intervalMs)))
 170      Do  this.pollIntervalMs = clamped
 171      Do  this.stopBackgroundMonitoring()
 173      Do  this.pollTimer = setInterval(() => ↴, this.pollIntervalMs)
 174        Do  void this.discover()
 176      Do  this.pollTimer.unref?.()
 178      Do  logger.info("TailscaleDiscovery", `Background peer monitor active (every ${this.pollIntervalMs}ms)`)
 181    Operation  public stopBackgroundMonitoring(): void
 182      When  this.pollTimer
 183        Do  clearInterval(this.pollTimer)
 184        Do  this.pollTimer = null
 188    Operation  public discover(): Promise<DiscoveryResult>
 189      Do  this.inFlight ??= this.scan().finally(() => ↴)
 189        Do  this.inFlight = null
 190      Output  this.inFlight
 193    Operation  private async scan(): Promise<DiscoveryResult>
 195      Attempt
 196        Bind  { stdout } = await execFileAsync(this.binaryPath, ["status", "--json"], { timeout: 5500, windowsHide: true, maxBuffer: 4 * 1024 * 1024, })
 202        Bind  parsed = JSON.parse(stdout) as TailscaleStatusJson
 203        Bind  self = parsed.Self ? mapRawNode("self", parsed.Self) : null
 205        Bind  peerEntries = parsed.Peer ? Object.entries(parsed.Peer) : []
 206        Bind  realPeers = peerEntries .map(([key, raw]) => mapRawNode(key, raw)) .filter((peer) => isRealPeer(peer, self?.tailscaleIp))
 211        Bind  onlinePeers = deduplicatePeers(realPeers.filter((peer) => peer.online))
 213        Repeat  for (const peer of onlinePeers)
 214          Bind  wasOnline = this.previousOnlineMap.get(peer.tailscaleIp) ?? false
 215          When  !wasOnline && this.hasBaseline
 216            Do  logger.info("TailscaleDiscovery", `Peer came online: ${peer.hostName} (${peer.tailscaleIp})`)
 217            Do  this.emit("peerOnline", peer)
 221        Do  this.previousOnlineMap.clear()
 222        Repeat  for (const peer of onlinePeers)
 223          Do  this.previousOnlineMap.set(peer.tailscaleIp, true)
 226        Do  this.hasBaseline = true
 227        Do  this.cachedSelf = self
 228        Do  this.cachedPeers = onlinePeers
 230        Do  this.emit("peersUpdated", { self, peers: onlinePeers })
 231        Output  { self, peers: onlinePeers }
 232      Failure  err
 233        Bind  errorMessage = err instanceof Error ? err.message : "Failed to execute tailscale status --json"
 235        Do  logger.debug("TailscaleDiscovery", `Discovery failed: ${errorMessage}`)
 236        Output  { self: this.cachedSelf, peers: this.cachedPeers, error: errorMessage, }
~~~~


<a id="entry-59"></a>

### engine/src/services/wsHub.ts


~~~~text
  28  Service  WsHub
  29    Bind  private readonly port: number
  30    Bind  private readonly localUiToken: string
  31    Bind  private readonly discovery: TailscaleDiscovery
  32    Bind  private readonly syncEngine: SyncEngine
  33    Bind  private readonly snapshotService: SnapshotService
  35    Bind  private httpServer: http.Server | null = null
  36    Bind  private wss: WebSocketServer | null = null
  38    Bind  private readonly uiClients = new Set<WebSocket>()
  39    Bind  private readonly messageWindows = new WeakMap<WebSocket, { startedAt: number; count: number }>()
  40    Bind  private peerSocket: WebSocket | null = null
  41    Bind  private connectedPeer: PeerInfo | null = null
  42    Bind  private readonly outboxPath = path.join(os.homedir(), ".ra-studio-sync-outbox-v2.json")
  43    Bind  private readonly pendingFileEvents = new Map<string, ScopedFileEvent>()
  44    Bind  private readonly lastPeerByWorkspace = new Map<string, string>()
  45    Bind  private outboxLoad: Promise<void> | null = null
  46    Bind  private outboxWriteQueue: Promise<void> = Promise.resolve()
  48    Operation  constructor( discovery: TailscaleDiscovery, syncEngine: SyncEngine, snapshotService: SnapshotService, port = DEFAULT_ENGINE_PORT )
  54      Do  this.discovery = discovery
  55      Do  this.syncEngine = syncEngine
  56      Do  this.snapshotService = snapshotService
  57      Do  this.port = port
  58      Do  this.localUiToken = process.env.ENGINE_LOCAL_TOKEN ?? ""
  59      Do  this.outboxLoad = this.loadOutbox()
  60      Do  this.syncEngine.on("syncConflict", (conflict: { relativePath: string; localHash: string; remoteHash: string; originHost: string; detectedAt: number }) => ↴)
  61        Bind  event: EngineMessage = { type: "SYNC_CONFLICT_EVENT", ...conflict, timestamp: Date.now() }
  62        Do  this.broadcastToUi(event)
  63        Do  this.sendToPeer(event)
  66      Do  this.syncEngine.on("localChange", (payload: FileSyncPayload) => ↴)
  67        Do  this.handleLocalFileChange(payload)
  70      Do  this.discovery.on("peerOnline", (peer: PeerInfo) => ↴)
  71        When  this.connectedPeer?.tailscaleIp === peer.tailscaleIp
  71          Output  return
  72        Do  this.broadcastToUi({ type: "PEER_ONLINE_EVENT", peer, timestamp: Date.now(), })
  79      Do  this.discovery.on("peersUpdated", (result: { self: PeerInfo | null; peers: PeerInfo[] }) => ↴)
  80        When  result.self?.hostName
  80          Do  this.syncEngine.setHostName(result.self.hostName)
  81        When  this.uiClients.size === 0
  81          Output  return
  82        Do  this.broadcastToUi({ type: "PEER_LIST_RESPONSE", self: result.self, peers: result.peers, timestamp: Date.now(), })
  91    Operation  public getBoundPort(): number
  92      Bind  address = this.httpServer?.address()
  93      Output  address && typeof address === "object" ? address.port : this.port
  96    Operation  public async start(): Promise<void>
  97      Bind  discoveryStartedAt = performance.now()
  98      Bind  initialDiscovery = this.discovery.discover().then((result) => ↴)
  99        Bind  duration = Math.round(performance.now() - discoveryStartedAt)
 100        Do  logger.info("WsHub", `Initial Tailscale check finished in ${duration} ms (${result.peers.length} online peers)`)
 102      Do  this.discovery.startBackgroundMonitoring()
 104      Do  this.httpServer = http.createServer((req, res) => ↴)
 105        Bind  remoteIp = this.normalizeIp(req.socket.remoteAddress ?? "")
 106        When  !this.isLoopbackAddress(remoteIp)
 107          Do  res.writeHead(404)
 108          Do  res.end()
 109          Output  return
 111        Do  res.writeHead(200, { "Content-Type": "application/json", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff", })
 116        Do  res.end( JSON.stringify({ service: "ra-studio-engine", version: ENGINE_VERSION, port: this.port, status: "ok", }) )
 126      Do  this.wss = new WebSocketServer({ server: this.httpServer, maxPayload: 21 * 1024 * 1024, perMessageDeflate: false, })
 132      Do  this.wss.on("connection", (socket, request) => ↴)
 133        Bind  parameters = new URLSearchParams((request.url ?? "").split("?", 2)[1])
 134        When  parameters.get("role") !== "peer"
 135          Do  this.handleIncomingConnection(socket, request)
 136          Output  return
 140        Do  socket.pause()
 141        Bind  onError = (error: Error) => logger.debug("WsHub", "Peer disconnected before discovery completed", error)
 142        Do  socket.on("error", onError)
 143        Do  void initialDiscovery.then(() => ↴)
 144          Do  socket.off("error", onError)
 145          When  socket.readyState !== WebSocket.OPEN
 145            Output  return
 146          Do  this.handleIncomingConnection(socket, request)
 147          Do  socket.resume()
 151      Do  await new Promise<void>((resolve, reject) => ↴)
 152        Do  this.httpServer?.once("error", reject)
 153        Do  this.httpServer?.listen(this.port, "0.0.0.0", () => ↴)
 154          Do  logger.info("WsHub", `WebSocket hub listening on ws://0.0.0.0:${this.port}`)
 155          Do  resolve()
 160    Operation  public async stop(): Promise<void>
 161      Do  this.discovery.stopBackgroundMonitoring()
 162      Do  this.disconnectPeer("Engine shutting down")
 164      Repeat  for (const client of this.uiClients)
 165        Do  client.close(1001, "Engine shutting down")
 167      Do  this.uiClients.clear()
 169      Bind  wss = this.wss
 170      When  wss
 171        Bind  forceClose = setTimeout(() => ↴, 750)
 172          Repeat  for (const client of wss.clients)
 172            Do  client.terminate()
 174        Attempt
 175          Do  await new Promise<void>((resolve) => wss.close(() => resolve()))
 176        Always
 177          Do  clearTimeout(forceClose)
 181      Do  await new Promise<void>((resolve) => ↴)
 182        When  !this.httpServer
 182          Output  resolve()
 183        Do  this.httpServer.close(() => resolve())
 186      Do  logger.info("WsHub", "WebSocket hub stopped cleanly.")
 189    Operation  private normalizeIp(value: string): string
 190      Output  value.replace(/^::ffff:/, "").replace(/^\[|\]$/g, "").trim()
 193    Operation  private isLoopbackAddress(value: string): boolean
 194      Bind  ip = this.normalizeIp(value)
 195      Output  ip === "127.0.0.1" || ip === "::1"
 198    Operation  private isValidLocalUiToken(candidate: string | null): boolean
 199      When  !this.localUiToken || !candidate
 199        Output  false
 200      Bind  expected = Buffer.from(this.localUiToken, "utf8")
 201      Bind  supplied = Buffer.from(candidate, "utf8")
 202      Output  expected.length === supplied.length && crypto.timingSafeEqual(expected, supplied)
 205    Operation  private isKnownTailnetPeer(value: string): PeerInfo | undefined
 206      Bind  ip = this.normalizeIp(value)
 207      Output  this.discovery.getCachedPeers().find( (peer) => peer.online && peer.tailscaleIp === ip )
 212    Operation  private rejectSocket(socket: WebSocket, reason: string): void
 213      Do  logger.warn("WsHub", `Rejected WebSocket connection: ${reason}`)
 214      Do  socket.close(1008, "Connection not authorized")
 217    Operation  private handleIncomingConnection(socket: WebSocket, request: http.IncomingMessage): void
 218      Bind  parsedUrl = new URL(request.url ?? "/", `http://localhost:${this.port}`)
 219      Bind  role = parsedUrl.searchParams.get("role")
 220      Bind  remoteIp = this.normalizeIp(request.socket.remoteAddress ?? "")
 222      When  role === "peer"
 223        Bind  knownPeer = this.isKnownTailnetPeer(remoteIp)
 224        Bind  claimedIp = this.normalizeIp(parsedUrl.searchParams.get("ip") ?? "")
 225        When  !knownPeer || (claimedIp && claimedIp !== remoteIp)
 226          Do  this.rejectSocket(socket, `peer source is not an online Tailscale node (${remoteIp})`)
 227          Output  return
 230        Bind  remoteHost = knownPeer.hostName || "remote-peer"
 231        Bind  remoteDisplayName = parsedUrl.searchParams.get("displayName") || remoteHost
 232        Do  logger.info("WsHub", `Accepted Tailscale peer connection from ${remoteHost} (${remoteIp})`)
 233        Do  this.attachPeerSocket(socket, { ...knownPeer, displayName: remoteDisplayName, online: true, active: true, })
 239        Output  return
 243      When  role !== "ui" || !this.isLoopbackAddress(remoteIp)
 247        Do  this.rejectSocket(socket, `non-local or invalid UI connection from ${remoteIp}`)
 248        Output  return
 253      Bind  authTimeout = setTimeout(() => ↴, 5000)
 254        Do  this.rejectSocket(socket, "UI authentication timed out")
 256      Do  socket.once("message", (raw) => ↴)
 257        Do  clearTimeout(authTimeout)
 258        Bind  auth: { type?: unknown; token?: unknown }
 259        Attempt
 260          Do  auth = JSON.parse(raw.toString()) as { type?: unknown; token?: unknown }
 261        Failure
 262          Do  this.rejectSocket(socket, "malformed UI authentication frame")
 263          Output  return
 265        When  auth.type !== "UI_AUTH" || typeof auth.token !== "string" || !this.isValidLocalUiToken(auth.token)
 270          Do  this.rejectSocket(socket, "invalid UI authentication")
 271          Output  return
 274        Do  this.attachAuthenticatedUiClient(socket)
 278    Operation  private attachAuthenticatedUiClient(socket: WebSocket): void
 279      Do  this.uiClients.add(socket)
 280      Do  logger.info("WsHub", `Local UI connected (active UI clients: ${this.uiClients.size})`)
 282      Do  this.sendJson(socket, { type: "ENGINE_HELLO", version: ENGINE_VERSION, port: this.port, self: this.discovery.getSelf(), watchedFolder: this.syncEngine.getWatchedFolder(), connectedPeer: this.connectedPeer, pollIntervalMs: this.discovery.getPollIntervalMs(), timestamp: Date.now(), })
 293      Do  socket.on("message", (raw) => ↴)
 294        Do  void this.handleUiMessage(socket, raw.toString())
 297      Do  socket.on("close", () => ↴)
 298        Do  this.uiClients.delete(socket)
 299        Do  logger.info("WsHub", `Local UI disconnected (active UI clients: ${this.uiClients.size})`)
 302      Do  socket.on("error", (err) => ↴)
 303        Do  logger.warn("WsHub", "UI socket error", err.message)
 307    Operation  private isAllowedMessage(socket: WebSocket, value: unknown): value is EngineMessage
 308      Bind  now = Date.now()
 309      Bind  windowState = this.messageWindows.get(socket)
 310      When  !windowState || now - windowState.startedAt >= 1000
 311        Do  this.messageWindows.set(socket, { startedAt: now, count: 1 })
 312      Otherwise
 313        Do  windowState.count += 1
 314        When  windowState.count > 120
 315          Do  logger.warn("WsHub", "WebSocket message rate limit exceeded.")
 316          Do  socket.close(1008, "Message rate limit exceeded")
 317          Output  false
 321      When  !value || typeof value !== "object" || Array.isArray(value)
 321        Output  false
 322      Bind  msg = value as Record<string, unknown>
 323      When  typeof msg.type !== "string" || typeof msg.timestamp !== "number" || !Number.isFinite(msg.timestamp)
 323        Output  false
 324      Bind  bounded = (field: unknown, max: number) => typeof field === "string" && field.length <= max
 325      Dispatch  msg.type
 326        For  "SYNC_ACK"
 327          Output  bounded(msg.syncId, 128)
 328        For  "SYNC_READY"
 329          Output  true
 330        For  "SYNC_CONFLICT_EVENT"
 331          Output  bounded(msg.relativePath, 4096) && bounded(msg.localHash, 64) && bounded(msg.remoteHash, 64) && bounded(msg.originHost, 255) && typeof msg.detectedAt === "number"
 332        For  "PING"
 333        For  "PONG"
 334        For  "PEER_LIST_REQUEST"
 335        For  "DISCONNECT_PEER"
 336        For  "UNWATCH_FOLDER"
 337        For  "SNAPSHOT_CREATE"
 338          Output  true
 339        For  "ENGINE_CONFIG"
 340          Output  msg.pollIntervalMs === undefined || (typeof msg.pollIntervalMs === "number" && Number.isFinite(msg.pollIntervalMs) && msg.pollIntervalMs >= 5000 && msg.pollIntervalMs <= 60000)
 341        For  "CONNECT_PEER"
 342          Output  bounded(msg.peerIp, 64) && (msg.peerHostName === undefined || bounded(msg.peerHostName, 255)) && (msg.localDisplayName === undefined || bounded(msg.localDisplayName, 80))
 343        For  "WATCH_FOLDER"
 344          Bind  folderPath = msg.folderPath
 345          Output  typeof folderPath === "string" && folderPath.length > 0 && folderPath.length <= 4096
 347        For  "FILE_SYNC_EVENT"
 348          Output  ["add", "change", "unlink", "addDir", "unlinkDir"].includes(String(msg.action)) && bounded(msg.relativePath, 4096) && bounded(msg.originHost, 255) && (msg.contentBase64 === undefined || bounded(msg.contentBase64, 20 * 1024 * 1024)) && (msg.hash === undefined || /^[a-f0-9]{64}$/i.test(String(msg.hash)))
 352        For  "VAULT_SYNC"
 353          Output  ["upsert", "delete"].includes(String(msg.action)) && (msg.senderHost === undefined || bounded(msg.senderHost, 255)) && (msg.snippetId === undefined || bounded(msg.snippetId, 128)) && (msg.snippet === undefined || (typeof msg.snippet === "object" && msg.snippet !== null && bounded((msg.snippet as Record<string, unknown>).id, 128) && JSON.stringify(msg.snippet).length <= 100000))
 357        For  "CHAT_MESSAGE"
 358          Output  bounded(msg.id, 128) && bounded(msg.sender, 80) && bounded(msg.text, 10000) && (msg.codeSnippet === undefined || bounded(msg.codeSnippet, 20000)) && (msg.language === undefined || bounded(msg.language, 64))
 361        For  "WEBRTC_SIGNAL"
 362          Output  ["offer", "answer", "ice-candidate", "hangup"].includes(String(msg.signalType)) && ["voice", "screen"].includes(String(msg.mediaKind)) && (msg.cameraSupported === undefined || (msg.mediaKind === "voice" && typeof msg.cameraSupported === "boolean")) && (msg.cameraId === undefined || (msg.mediaKind === "voice" && typeof msg.cameraId === "string" && /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i.test(msg.cameraId))) && (msg.senderHost === undefined || bounded(msg.senderHost, 255)) && (msg.sdp === undefined || (typeof msg.sdp === "object" && JSON.stringify(msg.sdp).length <= 100000)) && (msg.candidate === undefined || (typeof msg.candidate === "object" && JSON.stringify(msg.candidate).length <= 10000))
 370        For  "BOARD_SYNC"
 371          Output  ["upsert", "delete", "full-sync"].includes(String(msg.action)) && (msg.senderHost === undefined || bounded(msg.senderHost, 255)) && (msg.cardId === undefined || bounded(msg.cardId, 128)) && (msg.card === undefined || (typeof msg.card === "object" && JSON.stringify(msg.card).length <= 50000)) && (msg.cards === undefined || (Array.isArray(msg.cards) && msg.cards.length <= 200 && JSON.stringify(msg.cards).length <= 2_000_000))
 376        For  default
 377          Output  false
 381    Operation  private async handleUiMessage(sender: WebSocket, rawText: string): Promise<void>
 382      Bind  msg: EngineMessage
 383      Attempt
 384        Do  msg = JSON.parse(rawText) as EngineMessage
 385      Failure
 386        Do  this.sendJson(sender, { type: "ENGINE_ERROR", message: "Malformed JSON payload received from UI.", timestamp: Date.now(), })
 391        Output  return
 394      When  !this.isAllowedMessage(sender, msg)
 395        Do  this.sendJson(sender, { type: "ENGINE_ERROR", message: "Invalid or rate-limited message.", timestamp: Date.now() })
 396        Output  return
 399      Dispatch  msg.type
 400        For  "ENGINE_CONFIG"
 401          When  typeof msg.pollIntervalMs === "number"
 402            Do  this.discovery.setPollInterval(msg.pollIntervalMs)
 404          Do  break
 407        For  "PING"
 408          Do  this.sendJson(sender, { type: "PONG", timestamp: Date.now() })
 409          Do  break
 412        For  "PEER_LIST_REQUEST"
 413          Bind  result = await this.discovery.discover()
 414          When  result.self?.hostName
 415            Do  this.syncEngine.setHostName(result.self.hostName)
 417          Do  this.broadcastToUi({ type: "PEER_LIST_RESPONSE", self: result.self, peers: result.peers, error: result.error, timestamp: Date.now(), })
 424          Do  break
 427        For  "CONNECT_PEER"
 428          Do  this.connectToPeer(msg.peerIp, msg.peerHostName, msg.localDisplayName)
 429          Do  break
 432        For  "DISCONNECT_PEER"
 433          Do  this.disconnectPeer("Disconnected by user")
 434          Do  break
 437        For  "WATCH_FOLDER"
 438          Attempt
 439            Do  await this.outboxLoad
 440            Do  await this.syncEngine.startWatching(msg.folderPath)
 441            Do  this.resumeWorkspaceOutbox()
 442            Do  this.broadcastToUi({ type: "WATCH_STATUS", active: true, folderPath: this.syncEngine.getWatchedFolder(), timestamp: Date.now(), })
 448          Failure  err
 449            Do  this.broadcastToUi({ type: "WATCH_STATUS", active: false, folderPath: null, error: err instanceof Error ? err.message : "Failed to watch folder", timestamp: Date.now(), })
 457          Do  break
 460        For  "UNWATCH_FOLDER"
 461          Do  await this.syncEngine.stopWatching()
 462          Do  this.broadcastToUi({ type: "WATCH_STATUS", active: false, folderPath: null, timestamp: Date.now(), })
 468          Do  break
 471        For  "SNAPSHOT_CREATE"
 472          Bind  folder = this.syncEngine.getWatchedFolder()
 473          When  !folder
 474            Do  this.broadcastToUi({ type: "SNAPSHOT_RESULT", success: false, error: "No repository folder is currently selected for sync.", timestamp: Date.now(), })
 480            Output  return
 482          Bind  output = await this.snapshotService.createSnapshot(folder)
 483          Do  this.broadcastToUi({ type: "SNAPSHOT_RESULT", ...output, timestamp: Date.now(), })
 488          Do  break
 491        For  "WEBRTC_SIGNAL"
 492        For  "BOARD_SYNC"
 493        For  "VAULT_SYNC"
 494        For  "CHAT_MESSAGE"
 496          Do  this.sendToPeer(msg)
 498          Do  this.broadcastToUi(msg, sender)
 499          Do  break
 502        For  default
 503          Do  logger.debug("WsHub", `Unhandled UI message type: ${msg.type}`)
 507    Operation  private connectToPeer(peerIp: string, peerHostName?: string, localDisplayName?: string): void
 508      Bind  cleanIp = this.normalizeIp(peerIp)
 509      When  !cleanIp || !this.isKnownTailnetPeer(cleanIp)
 510        Do  this.broadcastToUi({ type: "PEER_STATUS", status: "error", peer: null, reason: "The selected device is not an online member of this Tailscale network.", timestamp: Date.now(), })
 517        Output  return
 520      Do  this.disconnectPeer("Switching peer connection")
 522      Bind  self = this.discovery.getSelf()
 523      Bind  selfHost = encodeURIComponent(self?.hostName || os.hostname())
 524      Bind  selfIp = encodeURIComponent(self?.tailscaleIp || "")
 525      Bind  encodedName = encodeURIComponent(localDisplayName || self?.hostName || os.hostname())
 526      Bind  targetUrl = `ws://${cleanIp}:${this.port}?role=peer&host=${selfHost}&displayName=${encodedName}&ip=${selfIp}`
 528      Bind  knownPeer = this.discovery.getCachedPeers().find((p) => p.tailscaleIp === cleanIp)
 529      Bind  peerInfo: PeerInfo = knownPeer ?? { id: `peer-${cleanIp}`, hostName: peerHostName || cleanIp, dnsName: peerHostName || cleanIp, tailscaleIp: cleanIp, os: "unknown", online: true, active: true, }
 539      Do  this.broadcastToUi({ type: "PEER_STATUS", status: "connecting", peer: peerInfo, timestamp: Date.now(), })
 546      Do  logger.info("WsHub", `Connecting outbound P2P socket to ${targetUrl}`)
 547      Bind  outboundSocket = new WebSocket(targetUrl, { handshakeTimeout: 6000 })
 549      Do  outboundSocket.on("open", () => ↴)
 550        Do  logger.info("WsHub", `Outbound P2P connection established with ${peerInfo.hostName} (${cleanIp})`)
 551        Do  this.attachPeerSocket(outboundSocket, peerInfo)
 554      Do  outboundSocket.on("error", (err) => ↴)
 555        Do  logger.warn("WsHub", `Outbound P2P error (${cleanIp}): ${err.message}`)
 556        When  this.peerSocket === outboundSocket || !this.peerSocket
 557          Do  this.connectedPeer = null
 558          Do  this.peerSocket = null
 559          Do  this.broadcastToUi({ type: "PEER_STATUS", status: "error", peer: null, reason: err.message, timestamp: Date.now(), })
 570    Operation  private attachPeerSocket(socket: WebSocket, peer: PeerInfo): void
 571      When  this.peerSocket && this.peerSocket !== socket
 572        Do  this.peerSocket.removeAllListeners("message")
 573        Do  this.peerSocket.close(1000, "Replaced by newer peer session")
 576      Do  this.peerSocket = socket
 577      Do  this.connectedPeer = peer
 579      Do  this.broadcastToUi({ type: "PEER_STATUS", status: "connected", peer, timestamp: Date.now(), })
 586      Do  this.resumeWorkspaceOutbox()
 588      Do  socket.on("message", (raw) => ↴)
 589        Do  void this.handlePeerMessage(raw.toString(), socket)
 592      Do  socket.on("close", (_code, reasonBuf) => ↴)
 593        Bind  reason = reasonBuf.toString() || "Peer closed connection"
 594        When  this.peerSocket === socket
 595          Do  this.peerSocket = null
 596          Do  this.connectedPeer = null
 597          Do  logger.info("WsHub", `Peer disconnected (${peer.hostName}): ${reason}`)
 598          Do  this.broadcastToUi({ type: "PEER_STATUS", status: "disconnected", peer: null, reason, timestamp: Date.now(), })
 608      Do  socket.on("error", (err) => ↴)
 609        Do  logger.warn("WsHub", `Peer socket error (${peer.hostName}): ${err.message}`)
 613    Operation  private disconnectPeer(reason: string): void
 614      When  this.peerSocket
 615        Bind  sock = this.peerSocket
 616        Do  this.peerSocket = null
 617        Do  this.connectedPeer = null
 618        Do  sock.removeAllListeners("message")
 619        When  sock.readyState === WebSocket.OPEN || sock.readyState === WebSocket.CONNECTING
 620          Do  sock.close(1000, reason)
 622        Do  this.broadcastToUi({ type: "PEER_STATUS", status: "disconnected", peer: null, reason, timestamp: Date.now(), })
 632    Operation  private async handlePeerMessage(rawText: string, sender: WebSocket): Promise<void>
 633      Bind  msg: EngineMessage
 634      Attempt
 635        Do  msg = JSON.parse(rawText) as EngineMessage
 636      Failure
 637        Do  logger.warn("WsHub", "Dropped malformed JSON frame from remote peer.")
 638        Output  return
 641      When  !this.isAllowedMessage(sender, msg)
 642        Do  logger.warn("WsHub", "Dropped invalid or rate-limited message from remote peer.")
 643        Output  return
 646      When  msg.type === "SYNC_READY"
 647        Do  await this.replayOutbox(sender)
 648        Output  return
 651      When  msg.type === "SYNC_ACK"
 652        Bind  pending = this.pendingFileEvents.get(msg.syncId)
 653        When  !pending || !this.matchesActiveWorkspace(pending, sender)
 653          Output  return
 654        Do  this.syncEngine.acknowledgeLocalChange(pending.message)
 655        Do  this.pendingFileEvents.delete(msg.syncId)
 656        Do  await this.persistOutbox()
 657        Output  return
 660      When  msg.type === "FILE_SYNC_EVENT"
 661        Bind  applied = await this.syncEngine.applyRemoteChange(msg)
 662        When  applied && msg.syncId
 662          Do  this.sendJson(sender, { type: "SYNC_ACK", syncId: msg.syncId, timestamp: Date.now() })
 663        When  applied
 664          Do  this.broadcastToUi({ ...msg, direction: "inbound", })
 669        Output  return
 672      When  msg.type === "WEBRTC_SIGNAL" || msg.type === "BOARD_SYNC" || msg.type === "VAULT_SYNC" || msg.type === "CHAT_MESSAGE" || msg.type === "SYNC_CONFLICT_EVENT"
 679        Do  this.broadcastToUi(msg)
 680        Output  return
 683      When  msg.type === "PING"
 684        Do  this.sendToPeer({ type: "PONG", timestamp: Date.now() })
 688    Operation  private handleLocalFileChange(payload: FileSyncPayload): void
 689      Bind  message: FileSyncMessage = { type: "FILE_SYNC_EVENT", ...payload, syncId: crypto.randomUUID(), direction: "outbound", }
 696      Bind  workspace = this.syncEngine.getWatchedFolder()
 697      Bind  peerId = workspace ? this.lastPeerByWorkspace.get(workspace) : undefined
 698      When  workspace && peerId && message.syncId
 699        Bind  entry = { workspace, peerId, message }
 700        Do  this.pendingFileEvents.set(message.syncId, entry)
 701        Do  void this.persistOutbox().then(() => ↴)
 702          Bind  socket = this.peerSocket
 703          When  socket && this.matchesActiveWorkspace(entry, socket)
 703            Do  this.sendJson(socket, message)
 707      Do  this.broadcastToUi({ ...message, contentBase64: undefined, })
 713    Operation  private async loadOutbox(): Promise<void>
 714      Attempt
 715        Bind  raw = await fsp.readFile(this.outboxPath, "utf-8")
 716        Bind  parsed: unknown = JSON.parse(raw)
 717        When  !parsed || typeof parsed !== "object"
 717          Output  return
 718        Bind  state = parsed as { workspaces?: unknown; events?: unknown }
 719        When  Array.isArray(state.workspaces)
 720          Repeat  for (const binding of state.workspaces)
 721            When  !Array.isArray(binding)
 721              Do  continue
 722            Bind  [workspace, peerId] = binding
 723            When  typeof workspace === "string" && path.isAbsolute(workspace) && typeof peerId === "string" && peerId && !this.lastPeerByWorkspace.has(workspace)
 724              Do  this.lastPeerByWorkspace.set(workspace, peerId)
 727        When  !Array.isArray(state.events)
 727          Output  return
 728        Repeat  for (const item of state.events)
 729          When  !item || typeof item !== "object"
 729            Do  continue
 730          Bind  entry = item as Partial<ScopedFileEvent>
 731          When  typeof entry.workspace !== "string" || !path.isAbsolute(entry.workspace) || typeof entry.peerId !== "string" || !entry.peerId || entry.message?.type !== "FILE_SYNC_EVENT" || typeof entry.message.syncId !== "string"
 733            Do  continue
 734          Bind  { workspace, peerId, message } = entry as ScopedFileEvent
 735          Do  this.pendingFileEvents.set(entry.message.syncId, { workspace, peerId, message })
 737      Failure  error
 738        When  (error as NodeJS.ErrnoException).code !== "ENOENT"
 738          Do  logger.warn("WsHub", "Could not load sync outbox", error)
 742    Operation  private async persistOutbox(): Promise<void>
 743      Do  await this.outboxLoad
 744      Do  this.outboxWriteQueue = this.outboxWriteQueue.then(async () => ↴)
 745        Bind  temp = this.outboxPath + "." + crypto.randomBytes(6).toString("hex") + ".tmp"
 746        Attempt
 747          Do  await fsp.mkdir(path.dirname(this.outboxPath), { recursive: true })
 748          Bind  data = { workspaces: [...this.lastPeerByWorkspace], events: [...this.pendingFileEvents.values()] }
 749          Do  await fsp.writeFile(temp, JSON.stringify(data), { mode: 0o600, flag: "wx" })
 750          Do  await fsp.rename(temp, this.outboxPath)
 751        Failure  error
 752          Do  await fsp.rm(temp, { force: true }).catch(() => undefined)
 753          Do  logger.error("WsHub", "Could not persist sync outbox", error)
 756      Do  await this.outboxWriteQueue
 759    Operation  private matchesActiveWorkspace(entry: ScopedFileEvent, socket: WebSocket): boolean
 760      Output  socket === this.peerSocket && socket.readyState === WebSocket.OPEN && entry.peerId === this.connectedPeer?.id && entry.workspace === this.syncEngine.getWatchedFolder()
 764    Operation  private resumeWorkspaceOutbox(): void
 765      Bind  workspace = this.syncEngine.getWatchedFolder()
 766      Bind  peerId = this.connectedPeer?.id
 767      Bind  socket = this.peerSocket
 768      When  !workspace || !peerId || !socket
 768        Output  return
 769      When  this.lastPeerByWorkspace.get(workspace) !== peerId
 770        Do  this.lastPeerByWorkspace.set(workspace, peerId)
 771        Do  void this.persistOutbox()
 773      Do  this.sendJson(socket, { type: "SYNC_READY", timestamp: Date.now() })
 774      Do  void this.replayOutbox(socket)
 777    Operation  private async replayOutbox(socket: WebSocket): Promise<void>
 778      Do  await this.outboxLoad
 779      Do  await this.outboxWriteQueue
 780      Repeat  for (const entry of this.pendingFileEvents.values())
 781        When  this.matchesActiveWorkspace(entry, socket)
 781          Do  this.sendJson(socket, entry.message)
 785    Operation  private sendToPeer(message: EngineMessage): void
 786      When  this.peerSocket && this.peerSocket.readyState === WebSocket.OPEN
 787        Do  this.sendJson(this.peerSocket, message)
 791    Operation  private broadcastToUi(message: EngineMessage, exclude?: WebSocket): void
 792      Bind  serialized = JSON.stringify(message)
 793      Repeat  for (const client of this.uiClients)
 794        When  client !== exclude && client.readyState === WebSocket.OPEN
 795          Do  client.send(serialized)
 800    Operation  private sendJson(socket: WebSocket, message: EngineMessage): void
 801      When  socket.readyState === WebSocket.OPEN
 802        Do  socket.send(JSON.stringify(message))
~~~~


<a id="entry-60"></a>

### engine/src/types/protocol.ts


~~~~text
   1  Bind  ENGINE_VERSION = "1.0.0-alpha.3"
   2  Bind  DEFAULT_ENGINE_PORT = 8765
~~~~


<a id="entry-61"></a>

### engine/src/utils/hash.ts


~~~~text
   4  Operation  export function hashBuffer(buffer: Buffer): string
   5    Output  crypto.createHash("sha256").update(buffer).digest("hex")
   8  Operation  export async function hashFile(filePath: string): Promise<string>
   9    Bind  data = await fs.readFile(filePath)
  10    Output  hashBuffer(data)
~~~~


<a id="entry-62"></a>

### engine/src/utils/logger.ts


~~~~text
   3  Operation  function formatMessage(level: LogLevel, scope: string, message: string): string
   4    Bind  ts = new Date().toISOString()
   5    Output  `[${ts}] [${level}] [${scope}] ${message}`
   8  Bind  logger = { info(scope: string, message: string, meta?: unknown): void { if (meta !== undefined) { console.log(formatMessage("INFO", scope, message), meta); } else { console.log(formatMessage("INFO", scope, message)); } }, warn(scope: string, message: string, meta?: unknown): void { if (meta !== undefined) { console.warn(formatMessage("WARN", scope, message), meta); } else { console.warn(formatMessage("WARN", scope, message)); } }, error(scope: string, message: string, meta?: unknown): void { if (meta !== undefined) { console.error(formatMessage("ERROR", scope, message), meta); } else { console.error(formatMessage("ERROR", scope, message)); } }, debug(scope: string, message: string, meta?: unknown): void { if (process.env.ENGINE_DEBUG === "1") { if (meta !== undefined) { console.debug(formatMessage("DEBUG", scope, message), meta); } else { console.debug(formatMessage("DEBUG", scope, message)); } } }, }
~~~~


<a id="entry-63"></a>

### scripts/build-release.mjs


~~~~text
   7  Bind  __filename = fileURLToPath(import.meta.url)
   8  Bind  __dirname = path.dirname(__filename)
   9  Bind  ROOT_DIR = path.resolve(__dirname, "..")
  11  Bind  GO_CORE_DIR = path.join(ROOT_DIR, "go-core")
  12  Bind  ENGINE_DIR = path.join(ROOT_DIR, "engine")
  13  Bind  STUDIO_UI_DIR = path.join(ROOT_DIR, "studio-ui")
  14  Bind  INSTALLER_DIR = path.join(ROOT_DIR, "installer")
  15  Bind  { version } = JSON.parse(fs.readFileSync(path.join(ROOT_DIR, "package.json"), "utf-8"))
  16  Bind  RELEASE_DIR = path.join(ROOT_DIR, "release", `v${version}`)
  17  Bind  SETUP_NAME = `RA-Studio-${version}-setup.exe`
  18  Bind  PORTABLE_NAME = `RA-Studio-${version}-installer.exe`
  20  Bind  NPM_CMD = process.platform === "win32" ? "npm.cmd" : "npm"
  21  Bind  NPX_CMD = process.platform === "win32" ? "npx.cmd" : "npx"
  22  Bind  GO_CMD = process.platform === "win32" ? "go.exe" : "go"
  24  Operation  function runStep(title, cmd, args, cwd, optional = false)
  25    Do  console.log(`\n============================================================`)
  26    Do  console.log(`[Release] ${title}`)
  27    Do  console.log(`> ${cmd} ${args.join(" ")} (cwd: ${path.relative(ROOT_DIR, cwd) || "."})`)
  28    Do  console.log(`============================================================\n`)
  30    Bind  result = spawnSync(cmd, args, { cwd, stdio: "inherit", shell: process.platform === "win32" && cmd.endsWith(".cmd"), })
  36    When  result.status !== 0
  37      When  optional
  38        Do  console.warn(`[Release] Optional step skipped or failed: ${title}`)
  39        Output  false
  41      Do  console.error(`[Release] FAILED at step: ${title} (exit code ${result.status})`)
  42      Do  process.exit(result.status || 1)
  44    Output  true
  47  Operation  function zipDirectory(sourceDir, outZipPath)
  48    Output  new Promise((resolve, reject) => ↴)
  49      Do  fs.mkdirSync(path.dirname(outZipPath), { recursive: true })
  50      Bind  output = fs.createWriteStream(outZipPath)
  51      Bind  archive = archiver("zip", { zlib: { level: 6 } })
  53      Do  output.on("close", () => ↴)
  54        Bind  mb = (archive.pointer() / (1024 * 1024)).toFixed(2)
  55        Do  console.log(`[Release] Created payload.zip (${mb} MB) at ${outZipPath}`)
  56        Do  resolve()
  58      Do  output.on("error", reject)
  59      Do  archive.on("error", reject)
  61      Do  archive.pipe(output)
  62      Do  archive.directory(sourceDir, false)
  63      Do  archive.finalize().catch(reject)
  67  Operation  async function main()
  68    Do  fs.mkdirSync(RELEASE_DIR, { recursive: true })
  69    Do  fs.mkdirSync(path.join(GO_CORE_DIR, "bin"), { recursive: true })
  72    Bind  goCheck = spawnSync(GO_CMD, ["version"], { cwd: GO_CORE_DIR, stdio: "pipe", shell: false, })
  77    When  goCheck.status === 0
  78      Do  runStep( "1/6 Building Go Core Sidecar (ra-core.exe)", GO_CMD, ["build", "-mod=readonly", "-ldflags=-s -w -H=windowsgui", "-o", "bin/ra-core.exe", "."], GO_CORE_DIR )
  84    Otherwise
  85      Do  console.warn( "[Release] Go toolchain not detected in PATH — skipping ra-core.exe compilation. Install Go 1.22+ to bundle the Go sidecar." )
  91    Do  runStep("2/6 Building standalone /engine binary (ra-studio-engine.exe)", NPM_CMD, ["run", "build:exe"], ENGINE_DIR)
  93    Bind  engineExe = path.join(ENGINE_DIR, "bin", "ra-studio-engine.exe")
  94    When  !fs.existsSync(engineExe)
  95      Reject  new Error(`Expected engine binary at ${engineExe}, but it was not generated.`)
  99    Do  runStep("3/6 Building /studio-ui frontend & Electron main", NPM_CMD, ["run", "build"], STUDIO_UI_DIR)
 102    Bind  setupConfig = path.join(INSTALLER_DIR, "electron-builder.setup.yml")
 103    Do  runStep( "4/6 Packaging Native Windows NSIS installer", NPX_CMD, ["electron-builder", "--win", "nsis", "--config", setupConfig, "--publish", "never"], STUDIO_UI_DIR )
 110    Bind  setupSource = path.join(STUDIO_UI_DIR, "dist-release", SETUP_NAME)
 111    Bind  setupDest = path.join(RELEASE_DIR, SETUP_NAME)
 112    When  !fs.existsSync(setupSource)
 113      Reject  new Error(`Expected NSIS setup at ${setupSource}`)
 115    Do  fs.copyFileSync(setupSource, setupDest)
 116    Do  console.log(`[Release] Copied -> ${setupDest}`)
 119    Bind  unpackedDir = path.join(STUDIO_UI_DIR, "dist-release", "win-unpacked")
 120    Bind  payloadZipPath = path.join(INSTALLER_DIR, "resources", "payload.zip")
 121    When  !fs.existsSync(unpackedDir)
 122      Reject  new Error(`Expected win-unpacked directory at ${unpackedDir}`)
 124    Do  console.log(`\n[Release] 5/6 Archiving unpacked Studio + Engine + Go Core into payload.zip...`)
 125    Do  await zipDirectory(unpackedDir, payloadZipPath)
 128    Do  runStep("6a/6 Compiling Custom Installer UI (/installer)", NPM_CMD, ["run", "build"], INSTALLER_DIR)
 130    Bind  installerConfig = path.join(INSTALLER_DIR, "electron-builder.installer.yml")
 131    Do  runStep( "6b/6 Packaging Custom Animated Portable Installer (RA-Studio-Alpha-1.0.0-installer.exe)", NPX_CMD, ["electron-builder", "--win", "portable", "--config", installerConfig, "--publish", "never"], INSTALLER_DIR )
 138    Bind  customSource = path.join(INSTALLER_DIR, "dist-release", PORTABLE_NAME)
 139    Bind  customDest = path.join(RELEASE_DIR, PORTABLE_NAME)
 140    When  !fs.existsSync(customSource)
 141      Reject  new Error(`Expected custom installer at ${customSource}`)
 143    Do  fs.copyFileSync(customSource, customDest)
 145    Do  console.log(`\n============================================================`)
 146    Do  console.log(`[Release] DUAL WINDOWS BUILD COMPLETE (${version})`)
 147    Do  console.log(` 1. Native NSIS Setup: ${setupDest}`)
 148    Do  console.log(` 2. Custom Studio Setup: ${customDest}`)
 149    Do  console.log(`============================================================\n`)
 152  Do  main().catch((err) => ↴)
 153    Do  console.error("[Release] Fatal error:", err)
 154    Do  process.exit(1)
~~~~


## Regression references

Source assertions and test names for cross-checking behavior. These are static references, not execution results.


~~~~text
engine/tests/outbox.test.cjs
  test("offline outbox survives a restart and replays only to its original workspace and peer", { timeout: 8000 }, async (t) => {
  assert.equal(path.dirname(resolved), temp);
  assert.match(path.basename(resolved), /^ra-outbox-/);
  assert.equal((await confirmation)[0].folderPath, folderPath);
  assert.equal((await status)[0].status, "disconnected");
  assert.equal(wrongPeer.messages.some(message => message.type === "FILE_SYNC_EVENT"), false);
  assert.equal(wrongWorkspace.messages.some(message => message.type === "FILE_SYNC_EVENT"), false);
  assert.equal(event.relativePath, "only-in-project-a.txt");
  assert.ok(event.syncId);
engine/tests/snapshots.test.cjs
  test("concurrent backups produce separate completed ZIPs", async (t) => {
  assert.equal(path.dirname(resolved), tempRoot);
  assert.match(path.basename(resolved), /^ra-snapshot-/);
  assert.equal(new Set(results.map((result) => result.fileName)).size, 4);
  assert.deepEqual(publishedFiles.sort(), results.map((result) => result.fileName).sort());
  assert.equal(result.success, true, result.error);
  assert.equal(data.length, result.sizeBytes);
  assert.ok(data.includes("packages/studio/source.ts"));
  assert.ok(!data.includes("excluded.txt"));
  assert.ok(!data.includes("packages/studio/.git"));
  assert.equal(data.readUInt32LE(0), 0x04034b50, "ZIP local file header");
  assert.equal(data.readUInt32LE(data.length - 22), 0x06054b50, "ZIP end of central directory");
engine/tests/startup.test.cjs
  test("local engine readiness does not wait for Tailscale discovery", { timeout: 5000 }, async (t) => {
  assert.equal(JSON.parse((await hello)[0].toString()).type, "ENGINE_HELLO");
  assert.equal(hub.connectedPeer, null, "early peer must wait for the initial discovery result");
  assert.equal((await peerStatus).status, "connected");
engine/src/services/syncEngine.test.ts
  describe("SyncEngine remote write safety", () => {
  it("serializes concurrent updates to one path and preserves arrival order", async () => {
  assert.equal(firstResult, true);
  assert.equal(secondResult, true);
  assert.equal(await fsp.readFile(path.join(folder, "shared.txt"), "utf8"), "second");
  it("preserves a local edit that differs from the last shared version", async () => {
  assert.equal(await sync.applyRemoteChange(change("shared.txt", "shared baseline")), true);
  assert.equal(await sync.applyRemoteChange(change("shared.txt", "remote edit")), false);
  assert.deepEqual(conflicts, ["shared.txt"]);
  assert.equal(await fsp.readFile(path.join(folder, "shared.txt"), "utf8"), "local edit");
  it("cancels queued writes after the watched root is stopped", async () => {
  assert.equal(await pending, false);
  it("rejects content whose SHA-256 does not match", async () => {
  assert.equal(await sync.applyRemoteChange(payload), false);
  it("rejects traversal paths without touching files outside the root", async () => {
  assert.equal(await sync.applyRemoteChange(change("../ra-sync-outside.txt", "blocked")), false);
  it("does not poison the known-hash cache when the target cannot be written", async () => {
  assert.equal(await sync.applyRemoteChange(payload), false);
  assert.equal(await fsp.stat(path.join(folder, "occupied")).then((s) => s.isDirectory()), true);
engine/src/services/wsHub.integration.test.ts
  describe("WsHub local UI authentication integration", () => {
  it("authenticates the first frame before sending ENGINE_HELLO", async () => {
  assert.equal(message.type, "ENGINE_HELLO");
  it("accepts a known Tailscale peer and applies its file event", async () => {
  assert.equal(await fsp.readFile(target, "utf8"), "peer-sync-content");
  it("rejects malformed command payloads after UI authentication", async () => {
  assert.equal(JSON.parse(data.toString()).type, "ENGINE_HELLO");
  assert.equal(response.type, "ENGINE_ERROR");
  assert.match(response.message, /Invalid or rate-limited message/);
  it("rejects an invalid first-frame token without authenticating the client", async () => {
  assert.equal(await closeCode, 1008);
go-core/ipc_test.go
  t.Fatalf("dial websocket: %v", err)
  func TestWebSocketHeartbeatKeepsIdleClientAlive(t *testing.T) {
  t.Fatalf("idle connection closed unexpectedly: %v", err)
  t.Fatalf("expected at least 3 heartbeat pings, got %d", pings.Load())
  t.Fatalf("expected one connected client, got %d", got)
  func TestWebSocketPongAndConcurrentBroadcastWrites(t *testing.T) {
  t.Fatalf("send application ping: %v", err)
  t.Fatalf("websocket read failed: %v", err)
  t.Fatalf("expected client to remain connected, got %d", got)
go-core/tailscale_windows_test.go
  func TestTailscaleCommandDoesNotCreateConsole(t *testing.T) {
  t.Fatal("Tailscale status polling must not open a console")
installer/tests/uninstall.test.cjs
  test("upgrade honors startup opt-out and uninstall preserves user files", { skip: process.platform !== "win32" }, async (t) => {
  assert.equal(path.dirname(resolved), tempRoot);
  assert.match(path.basename(resolved), /^ra-installer-/);
  assert.equal(result.success, true, result.error);
  assert.ok(powershellScripts.some((script) => script.includes("Set-ItemProperty") && script.includes("-Name 'TailStudio'")));
  assert.equal(upgrade.success, true, upgrade.error);
  assert.ok(optOut, "upgrade with startup disabled generates an opt-out command");
  assert.equal(await checkOptOut(`"${upgrade.executablePath}"`), "TailStudio");
  assert.equal(await checkOptOut(`"${path.join(directory, "Other Studio", "RA-Studio.exe")}"`), "");
  assert.equal(registryLines.length, 2);
  assert.match(registryLines[0], /-Name 'TailStudio'/);
  assert.match(registryLines[1], /Uninstall\\RA-Studio/);
  assert.equal(await fs.readFile(path.join(targetDir, "project.txt"), "utf8"), "keep project");
  assert.equal(await fs.readFile(path.join(targetDir, "resources", "my-notes.txt"), "utf8"), "keep notes");
studio-ui/tests/auth-vault.electron.cjs
  assert.equal(empty.hasVault, false, "fresh profile must not have a vault");
  assert.equal(registered.success, true, "registration should create an encrypted local profile");
  assert.equal(status.hasVault, true);
  assert.equal(status.savedUsername, "IntegrationUser");
  assert.equal(status.autoUnlocked, true);
  assert.equal(wrongPassword.success, false);
  assert.equal(wrongPassword.error, "INVALID_PASSWORD");
  assert.equal(login.success, true);
  assert.equal(login.identity.username, "IntegrationUser");
  assert.equal(changed.success, true);
  assert.equal(oldPassword.success, false);
  assert.equal(oldPassword.error, "INVALID_PASSWORD");
  assert.equal(newPassword.success, true);
  assert.equal(deleted.success, true);
  assert.equal((await auth.getStatus()).hasVault, false);
studio-ui/tests/camera-renderer.tsx

studio-ui/tests/camera.electron.cjs

studio-ui/tests/engine-monitor.test.cjs
  test("restarts a process that never becomes ready and stops monitoring on shutdown", (t) => {
  assert.deepEqual(reasons, ["startup timed out"]);
  assert.equal(first.stdout.listenerCount("data"), 0);
  assert.deepEqual(reasons, ["startup timed out"]);
  test("split readiness markers arm health checks and two consecutive misses restart the engine", (t) => {
  assert.equal(ready, false);
  assert.equal(ready, true);
  assert.deepEqual(reasons, ["health endpoint stopped responding"]);
  assert.equal(get.mock.callCount(), 4);
studio-ui/tests/engine-recovery.test.cjs
  test("engine recovery restores only the confirmed folder and explicitly selected poll interval", () => {
  assert.deepEqual(recovery.onHello(null, 10000), {
  assert.deepEqual(recovery.onHello(null, 10000), {
  assert.deepEqual(recovery.onHello("C:\\work\\studio", 20000), {
  assert.equal(recovery.onHello(null, 20000).restoreFolder, null);
  test("fast reconnects back off and reset after engine hello", () => {
  assert.deepEqual(Array.from({ length: 6 }, () => recovery.nextFastRetry()), [150, 350, 750, 1500, undefined, undefined]);
  assert.equal(recovery.nextFastRetry(), 150);
studio-ui/tests/engine-relay-fixture.cjs

studio-ui/tests/media-recovery-renderer.tsx

studio-ui/tests/media-recovery.electron.cjs
~~~~


studio-ui/src/components/AuthGate.tsx · L340

~~~~text
active = opt.value === language
~~~~


studio-ui/src/components/DesktopNotificationOverlay.tsx · L72

~~~~text
palette = ACCENT_MAP[item.accentColor] ?? ACCENT_MAP.cyan
~~~~


studio-ui/src/components/DesktopNotificationOverlay.tsx · L73

~~~~text
durationSec = (item.durationMs ?? 4800) / 1000
~~~~


studio-ui/src/components/DesktopNotificationOverlay.tsx · L74

~~~~text
isLeft = item.position === "bottom-left" || item.position === "top-left"
~~~~


studio-ui/src/components/DesktopNotificationOverlay.tsx · L75

~~~~text
isRtl = item.language === "he"
~~~~


studio-ui/src/components/views/SettingsView.tsx · L338

~~~~text
active = activeTab === tab.id
~~~~


studio-ui/src/components/views/SettingsView.tsx · L417

~~~~text
isSelected = opt.value === language
~~~~


studio-ui/src/components/views/SettingsView.tsx · L532

~~~~text
active = notifSettings.position === pos.id
~~~~


studio-ui/src/components/views/SettingsView.tsx · L567

~~~~text
active = notifSettings.soundPreset === preset.id
~~~~


studio-ui/src/components/views/SettingsView.tsx · L617

~~~~text
active = notifSettings.accentColor === opt.id
~~~~


studio-ui/src/components/views/VoiceScreenView.tsx · L354

~~~~text
isConnected = connectedPeer?.tailscaleIp === peer.tailscaleIp && peerStatus === "connected"
~~~~


studio-ui/src/components/views/WorkspaceView.tsx · L248

~~~~text
colCards = cards.filter((c) => c.column === col.id)
~~~~


## Packaging inputs and environment

These manifests define command entry points, dependencies, bundled resources and executable names. Lockfiles constrain transitive dependencies. The release operations above use these paths.

### package.json

~~~~text
{
  "name": "tailscale-studio-monorepo",
  "version": "1.0.0-alpha.3",
  "private": true,
  "description": "Tailscale Studio 1.0.0-alpha.3 — Monorepo & Dual Windows Release Pipeline",
  "scripts": {
    "install:all": "npm --prefix engine install && npm --prefix studio-ui install && npm --prefix installer install",
    "build:engine": "npm --prefix engine run build:exe",
    "build:ui": "npm --prefix studio-ui run build",
    "build:release": "node scripts/build-release.mjs"
  },
  "devDependencies": {
    "archiver": "^7.0.1",
    "electron-builder": "^25.1.8"
  }
}
~~~~


### go-core/go.mod

~~~~text
module github.com/RA-Network-Dev-Studio/ra-core

go 1.22

require (
	github.com/fsnotify/fsnotify v1.8.0
	github.com/gorilla/websocket v1.5.3
)

require golang.org/x/sys v0.13.0 // indirect
~~~~


### engine/package.json

~~~~text
{
  "name": "@ra-studio/engine",
  "version": "1.0.0-alpha.3",
  "description": "Local P2P backend, Tailscale discovery, WebSocket signaling hub, and real-time repository sync engine for Tailscale Studio.",
  "main": "dist/index.js",
  "scripts": {
    "dev": "tsx watch src/index.ts",
    "build": "tsc",
    "start": "node dist/index.js",
    "typecheck": "tsc --noEmit",
    "bundle": "esbuild src/index.ts --bundle --platform=node --target=node20 --format=cjs --outfile=dist/engine.cjs",
    "build:exe": "npm run build && npm run bundle && pkg dist/engine.cjs --targets node20-win-x64 --output bin/ra-studio-engine.exe",
    "test": "tsx --test src/services/syncEngine.test.ts src/services/wsHub.integration.test.ts"
  },
  "dependencies": {
    "archiver": "^7.0.1",
    "chokidar": "^3.6.0",
    "ws": "^8.18.0"
  },
  "devDependencies": {
    "@types/archiver": "^6.0.2",
    "@types/node": "^20.17.6",
    "@types/ws": "^8.5.13",
    "tsx": "^4.19.2",
    "typescript": "^5.6.3",
    "esbuild": "^0.24.0",
    "@yao-pkg/pkg": "^5.15.0"
  }
}
~~~~


### studio-ui/package.json

~~~~text
{
  "name": "ra-studio-ui",
  "version": "1.0.0-alpha.3",
  "displayVersion": "1.0.0-alpha.3",
  "description": "R&A Studio 1.0.0-alpha.3 — Collaborative P2P Desktop Studio over Tailscale",
  "main": "dist-electron/main.js",
  "scripts": {
    "dev": "concurrently -k \"npm run dev:vite\" \"npm run dev:electron\"",
    "dev:vite": "vite --port 5173",
    "dev:electron": "tsc -p tsconfig.node.json && wait-on http://localhost:5173 && cross-env VITE_DEV_SERVER_URL=http://localhost:5173 electron .",
    "build": "tsc -p tsconfig.json && tsc -p tsconfig.node.json && vite build",
    "start": "electron .",
    "typecheck": "tsc -p tsconfig.json --noEmit && tsc -p tsconfig.node.json --noEmit",
    "test:electron": "electron tests/auth-vault.electron.cjs"
  },
  "dependencies": {
    "framer-motion": "^11.11.17",
    "lucide-react": "^0.460.0",
    "react": "^18.3.1",
    "react-dom": "^18.3.1"
  },
  "devDependencies": {
    "@types/node": "^20.17.6",
    "@types/react": "^18.3.12",
    "@types/react-dom": "^18.3.1",
    "@vitejs/plugin-react": "^4.3.3",
    "autoprefixer": "^10.4.20",
    "concurrently": "^9.1.0",
    "cross-env": "^7.0.3",
    "electron": "^33.2.0",
    "postcss": "^8.4.49",
    "tailwindcss": "^3.4.15",
    "typescript": "^5.6.3",
    "vite": "^5.4.11",
    "wait-on": "^8.0.1"
  }
}
~~~~


### installer/package.json

~~~~text
{
  "name": "tailstudio-custom-installer",
  "version": "1.0.0-alpha.3",
  "description": "TailStudio 1.0.0-alpha.3 — Custom Animated Industrial Dark UI Installer for Windows",
  "main": "dist-electron/main.js",
  "scripts": {
    "dev": "concurrently -k \"npm run dev:vite\" \"npm run dev:electron\"",
    "dev:vite": "vite --port 5174",
    "dev:electron": "tsc -p tsconfig.node.json && wait-on http://localhost:5174 && cross-env VITE_DEV_SERVER_URL=http://localhost:5174 electron .",
    "build": "tsc -p tsconfig.json && tsc -p tsconfig.node.json && vite build",
    "typecheck": "tsc -p tsconfig.json --noEmit && tsc -p tsconfig.node.json --noEmit"
  },
  "dependencies": {
    "adm-zip": "^0.5.16",
    "framer-motion": "^11.11.17",
    "lucide-react": "^0.460.0",
    "react": "^18.3.1",
    "react-dom": "^18.3.1"
  },
  "devDependencies": {
    "@types/adm-zip": "^0.5.5",
    "@types/node": "^20.17.6",
    "@types/react": "^18.3.12",
    "@types/react-dom": "^18.3.1",
    "@vitejs/plugin-react": "^4.3.3",
    "autoprefixer": "^10.4.20",
    "concurrently": "^9.1.0",
    "cross-env": "^7.0.3",
    "electron": "^33.2.0",
    "electron-builder": "^25.1.8",
    "postcss": "^8.4.49",
    "tailwindcss": "^3.4.15",
    "typescript": "^5.6.3",
    "vite": "^5.4.11",
    "wait-on": "^8.0.1"
  }
}
~~~~


### installer/electron-builder.installer.yml

~~~~text
# Custom Animated Portable Installer Configuration -> RA-Studio-${version}-installer.exe
# Run with cwd: /installer
appId: com.rastudio.installer
productName: RA-Studio-Installer
copyright: Copyright © 2026 R&A Studio

directories:
  output: dist-release
  buildResources: assets

files:
  - dist/**/*
  - dist-electron/**/*
  - assets/icon.*
  - package.json

extraResources:
  - from: resources/payload.zip
    to: payload.zip

win:
  target:
    - target: portable
      arch:
        - x64
  icon: assets/icon.ico
  artifactName: RA-Studio-${version}-installer.exe

portable:
  artifactName: RA-Studio-${version}-installer.exe
~~~~


### installer/electron-builder.setup.yml

~~~~text
# Native Windows NSIS Installer Configuration -> RA-Studio-${version}-setup.exe
# Run with cwd: /studio-ui
appId: com.rastudio.desktop
productName: RA-Studio
copyright: Copyright © 2026 R&A Software Studio

directories:
  output: dist-release
  buildResources: assets

files:
  - dist/**/*
  - dist-electron/**/*
  - assets/icon.*
  - package.json

extraResources:
  - from: ../engine/bin/ra-studio-engine.exe
    to: engine/ra-studio-engine.exe
  - from: ../go-core/bin
    to: go-core
    filter:
      - "**/*"

win:
  target:
    - target: nsis
      arch:
        - x64
  icon: assets/icon.ico
  artifactName: RA-Studio-${version}-setup.exe

nsis:
  oneClick: false
  perMachine: false
  allowToChangeInstallationDirectory: true
  createDesktopShortcut: true
  createStartMenuShortcut: true
  shortcutName: R&A Studio
  uninstallDisplayName: R&A Studio 1.0.0-alpha.3
  deleteAppDataOnUninstall: false
  runAfterFinish: true
  license: assets/LICENSE.txt
  installerSidebar: assets/installerSidebar.bmp
  installerHeader: assets/installerHeader.bmp
  uninstallerSidebar: assets/installerSidebar.bmp
~~~~


### scripts/build-release.ps1

~~~~text
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$releaseVersion = (Get-Content -LiteralPath "$root/package.json" -Raw | ConvertFrom-Json).version
Write-Host "Starting R&A Studio v$releaseVersion Windows build..." -ForegroundColor Cyan

if (-not (Test-Path "$root\node_modules")) {
    npm install
}
if (-not (Test-Path "$root\engine\node_modules")) {
    npm --prefix engine install
}
if (-not (Test-Path "$root\studio-ui\node_modules")) {
    npm --prefix studio-ui install
}
if (-not (Test-Path "$root\installer\node_modules")) {
    npm --prefix installer install
}

node "$root\scripts\build-release.mjs"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Done! Artifacts ready in release/v$releaseVersion/" -ForegroundColor Green
~~~~
