import { Language } from "../i18n/translations";
import { NotificationSoundPreset } from "../utils/sound";

export const STUDIO_NAME = "R&A Studio";
export const STUDIO_VERSION = "1.0.0-alpha.3";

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
  dueDate?: string;
  priority?: "low" | "medium" | "high";
  labels?: string[];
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
  openOptions: () => Promise<{ success: boolean; message?: string }>;
  getEngineToken: () => Promise<string>;
  clearAppCache: () => Promise<{ cleared: boolean; timestamp: number }>;
  getResourceMetrics: () => Promise<{ cpuPercent:number; appMemoryMB:number; totalMemoryMB:number; freeMemoryMB:number; processCount:number; capturedAt:number }>;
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

declare global {
  interface Window {
    studioBridge?: StudioBridgeAPI;
  }
}
