import { Language } from "../i18n/translations";

export const STUDIO_NAME = "R&A Studio";
export const STUDIO_VERSION = "Alpha 1.0.0";

export type ThemeMode = "system" | "dark" | "light";
export type NavCategory = "workspace" | "sync" | "comms" | "settings";
export type SettingsCategory = "general" | "security" | "network" | "performance" | "about";

export interface DecryptedIdentity {
  username: string;
  identityKeyHex: string;
  createdAt: number;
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
  selectFolder: () => Promise<string | null>;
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
  authExportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  authImportProfile: () => Promise<{
    success: boolean;
    canceled?: boolean;
    username?: string;
    error?: string;
  }>;

  minimizeWindow: () => void;
  toggleMaximizeWindow: () => void;
  closeWindow: () => void;
  openStudioWindow: () => void;
  quitApp: () => void;
  syncTrayState: (state: TraySyncState) => void;
  requestTrayAction: (action: "toggle-mic" | "create-snapshot" | "open-studio" | "restart" | "quit") => void;
  onTrayStateUpdate: (callback: (state: TraySyncState) => void) => () => void;
  onTrayAction: (callback: (action: string) => void) => () => void;
  onTrayShown: (callback: (timestamp: number) => void) => () => void;
}

declare global {
  interface Window {
    studioBridge?: StudioBridgeAPI;
  }
}
