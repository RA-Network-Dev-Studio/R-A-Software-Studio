# Tailscale Studio — Wire Protocol Specification (Alpha 1.0.0)

All communication between `/studio-ui` (local Electron renderer & tray), `/engine` (local Node.js sidecar), and a remote peer's `/engine` occurs over **WebSockets on port `8765`** using UTF-8 JSON frames.

## Connection Endpoints
- **Local UI -> Local Engine**: `ws://127.0.0.1:8765?role=ui`
- **Local Engine -> Remote Peer Engine**: `ws://<peer-tailscale-ip>:8765?role=peer&host=<self-hostname>&ip=<self-tailscale-ip>`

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
- `ENGINE_HELLO` (Engine -> UI): `{ type: "ENGINE_HELLO", version: "Alpha 1.0.0", port: 8765, self: PeerInfo | null, watchedFolder: string | null, connectedPeer: PeerInfo | null, timestamp }`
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
