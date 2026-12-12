export const ENGINE_VERSION = "1.0.0-alpha.3";
export const DEFAULT_ENGINE_PORT = 8765;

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
