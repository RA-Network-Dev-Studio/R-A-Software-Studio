# Tailscale Studio — Wire Protocol Specification (1.0.0-alpha.3)

All communication between `/studio-ui` (local Electron renderer & tray), `/engine` (local Node.js sidecar), and a remote peer's `/engine` occurs over **WebSockets on port `8765`** using UTF-8 JSON frames.

## Connection Endpoints
- **Local UI -> Local Engine**: `ws://127.0.0.1:8765?role=ui` followed by a first-frame `UI_AUTH` message.
- **Local Engine -> Remote Peer Engine**: `ws://<peer-tailscale-ip>:8765?role=peer&host=<self-hostname>&ip=<self-tailscale-ip>`

## Connection Authorization (Roy branch)

- The Electron main process generates a cryptographically random local UI token for each app launch. It passes the token to the Engine sidecar and exposes it to the renderer only through the trusted preload bridge.
- The renderer sends `{ type: "UI_AUTH", token: "<per-launch-token>" }` as its first WebSocket frame. The Engine requires this frame within five seconds, validates the token with a constant-time comparison, and only then registers the UI client and sends `ENGINE_HELLO`.
- The token is not placed in the WebSocket URL, reducing exposure through URL/access logs. The Engine accepts `role=ui` only from loopback and only after successful first-frame authentication.
- The Engine accepts `role=peer` only when the actual socket source IP matches an online peer returned by local Tailscale discovery; an optional claimed `ip` parameter must match that source IP.
- Tailscale membership and Tailscale ACLs are the remote collaborator admission boundary. This is intentionally not restricted to two hard-coded devices. All permitted tailnet members should be treated as potential collaborators until application-level roles and project permissions are added.
- WebSocket compression is disabled and incoming frames are capped at 21 MiB.

## Envelope Format
Every frame is a JSON object with a discriminated `type` field:

```ts
interface BaseMessage {
  type: string;
  timestamp: number; // Unix epoch ms
}
```

## Message Types

### 1. Discovery & Peer Session
- `ENGINE_HELLO` (Engine -> UI): `{ type: "ENGINE_HELLO", version: "1.0.0-alpha.3", port: 8765, self: PeerInfo | null, watchedFolder: string | null, connectedPeer: PeerInfo | null, timestamp }`
- `PEER_LIST_REQUEST` (UI -> Engine): `{ type: "PEER_LIST_REQUEST", timestamp }`
- `PEER_LIST_RESPONSE` (Engine -> UI): `{ type: "PEER_LIST_RESPONSE", self: PeerInfo | null, peers: PeerInfo[], error?: string, timestamp }`
- `CONNECT_PEER` (UI -> Engine): `{ type: "CONNECT_PEER", peerIp: string, peerHostName?: string, timestamp }`
- `DISCONNECT_PEER` (UI -> Engine): `{ type: "DISCONNECT_PEER", timestamp }`
- `PEER_STATUS` (Engine -> UI): `{ type: "PEER_STATUS", status: "disconnected" | "connecting" | "connected" | "error", peer: PeerInfo | null, reason?: string, timestamp }`

### 2. Live Repo Sync & Snapshots
- `WATCH_FOLDER` (UI -> Engine): `{ type: "WATCH_FOLDER", folderPath: string, timestamp }`
- `UNWATCH_FOLDER` (UI -> Engine): `{ type: "UNWATCH_FOLDER", timestamp }`
- `WATCH_STATUS` (Engine -> UI): `{ type: "WATCH_STATUS", active: boolean, folderPath: string | null, error?: string, timestamp }`
- `FILE_SYNC_EVENT` (Bidirectional P2P + Engine -> UI):
  ```json
  {
    "type": "FILE_SYNC_EVENT",
    "action": "add | change | unlink | addDir | unlinkDir",
    "relativePath": "src/components/App.tsx",
    "contentBase64": "<base64-payload-when-add-or-change>",
    "hash": "<sha256-hex>",
    "originHost": "adam-workstation",
    "direction": "outbound | inbound",
    "timestamp": 1765300000000
  }
  ```
- `FILE_CHUNK` (Bidirectional P2P): Files larger than 256 KiB use a resumable sequence of 256 KiB raw-data chunks. Small files and existing `FILE_SYNC_EVENT` messages remain supported.
  - Begin: `{ type: "FILE_CHUNK", phase: "begin", transferId, syncId, action: "add | change", relativePath, originHost, totalBytes, totalChunks, sha256, timestamp }`
  - Data: `{ type: "FILE_CHUNK", phase: "data", transferId, chunkIndex, totalChunks, offset, contentBase64, timestamp }`
  - End: `{ type: "FILE_CHUNK", phase: "end", transferId, sha256, timestamp }`
  - Abort: `{ type: "FILE_CHUNK", phase: "abort", transferId, timestamp }`. The receiver discards that peer's incomplete transfer and its temporary file. Abort is idempotent and has no acknowledgement. A delete also discards incomplete transfers for the same peer and path, including descendants for a directory delete. Idle partial transfers expire after 60 seconds, so reconnects can resume within that window.
  - `transferId` is a UUID and remains stable across reconnects. `totalChunks` is `ceil(totalBytes / 262144)`. The receiver verifies the final SHA-256 before atomically applying the file. Send deadlines scale with encoded chunk size and are capped at 15 seconds.
- `FILE_CHUNK_ACK` (Bidirectional P2P): `{ type: "FILE_CHUNK_ACK", transferId, nextOffset, complete?, error?, timestamp }`. The receiver acknowledges the resumable byte offset after begin and each chunk. On reconnect, its begin acknowledgement identifies the first missing offset; the sender resumes there. Final success sets `complete: true`; a conflict can return `error: "conflict"`.
- `SYNC_ACK` (Peer -> sending Engine): `{ type: "SYNC_ACK", syncId, hash?, timestamp }`. Chunked transfers include the SHA-256 hash that was actually verified and committed, so the sender records the correct synchronization baseline.
- `FILE_TRANSFER_PROGRESS` (Engine -> UI): `{ type: "FILE_TRANSFER_PROGRESS", transferId, relativePath, direction: "inbound | outbound", bytesTransferred, totalBytes, progressPercent, timestamp }`. Progress metadata is sent separately; file payloads are not sent to the UI.
- `SNAPSHOT_CREATE` (UI -> Engine): `{ type: "SNAPSHOT_CREATE", timestamp }`
- `SNAPSHOT_RESULT` (Engine -> UI): `{ type: "SNAPSHOT_RESULT", success: boolean, fileName?: string, filePath?: string, sizeBytes?: number, error?: string, timestamp }`

### 3. WebRTC Signaling Relay (Voice & Screen Share)
- `WEBRTC_SIGNAL` (UI <-> Engine <-> Peer Engine <-> Peer UI):
  ```json
  {
    "type": "WEBRTC_SIGNAL",
    "signalType": "offer | answer | ice-candidate | hangup",
    "mediaKind": "voice | screen",
    "sdp": "<RTCSessionDescriptionInit>",
    "candidate": "<RTCIceCandidateInit>",
    "senderHost": "adam-workstation",
    "timestamp": 1765300000000
  }
  ```

### 4. Collaborative Board & Quick Chat Relay
- `BOARD_SYNC` (UI <-> Engine <-> Peer Engine <-> Peer UI):
  ```json
  {
    "type": "BOARD_SYNC",
    "action": "upsert | delete | full-sync",
    "card": { "...BoardCard" },
    "cardId": "card-123",
    "cards": [],
    "senderHost": "adam-workstation",
    "timestamp": 1765300000000
  }
  ```
- `CHAT_MESSAGE` (UI <-> Engine <-> Peer Engine <-> Peer UI):
  ```json
  {
    "type": "CHAT_MESSAGE",
    "id": "msg-123",
    "sender": "adam-workstation",
    "text": "Pushed the updated socket handler.",
    "codeSnippet": "export const PORT = 8765;",
    "language": "ts",
    "timestamp": 1765300000000
  }
  ```
