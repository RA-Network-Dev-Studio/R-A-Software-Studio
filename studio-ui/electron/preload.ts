import { contextBridge, ipcRenderer } from "electron";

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

const studioBridge = {
  getVersion: (): Promise<string> => ipcRenderer.invoke("app:get-version"),
  openOptions: (): Promise<{ success: boolean; message?: string }> => ipcRenderer.invoke("options:open"),
  getEngineToken: (): Promise<string> => ipcRenderer.invoke("engine:get-token"),
  clearAppCache: (): Promise<{ cleared: boolean; timestamp: number }> =>
    ipcRenderer.invoke("system:clear-cache"),
  getResourceMetrics: (): Promise<{ cpuPercent:number; appMemoryMB:number; totalMemoryMB:number; freeMemoryMB:number; processCount:number; capturedAt:number }> => ipcRenderer.invoke("system:metrics"),
  selectFolder: (): Promise<string | null> => ipcRenderer.invoke("dialog:select-folder"),
  showItemInFolder: (filePath: string): Promise<boolean> =>
    ipcRenderer.invoke("shell:show-in-folder", filePath),
  selectImage: (): Promise<{ dataUrl?: string; canceled?: boolean; error?: string }> =>
    ipcRenderer.invoke("dialog:select-image"),
  getScreenSources: (): Promise<Array<{ id: string; name: string; thumbnailDataUrl: string }>> =>
    ipcRenderer.invoke("screen:get-sources"),

  // Local Encrypted Identity Vault IPC
  authGetStatus: () => ipcRenderer.invoke("auth:status"),
  authRegister: (username: string, password: string, keepSignedIn: boolean) =>
    ipcRenderer.invoke("auth:register", { username, password, keepSignedIn }),
  authLogin: (password: string, keepSignedIn: boolean) =>
    ipcRenderer.invoke("auth:login", { password, keepSignedIn }),
  authLock: () => ipcRenderer.invoke("auth:lock"),
  authUpdateProfile: (payload: {
    username?: string;
    avatarDataUrl?: string | null;
    bannerDataUrl?: string | null;
  }) => ipcRenderer.invoke("auth:update-profile", payload),
  authChangePassword: (currentPassword: string, newPassword: string) =>
    ipcRenderer.invoke("auth:change-password", { currentPassword, newPassword }),
  authDeleteProfile: (currentPassword: string) =>
    ipcRenderer.invoke("auth:delete-profile", { currentPassword }),
  authExportProfile: () => ipcRenderer.invoke("auth:export"),
  authImportProfile: (password: string) => ipcRenderer.invoke("auth:import", { password }),

  // External Desktop Overlay Notifications IPC
  pushDesktopNotification: (payload: DesktopNotificationPayload): void =>
    ipcRenderer.send("notify:push", payload),
  notifyOverlayEmpty: (): void => ipcRenderer.send("notify:empty"),
  onDesktopNotification: (
    callback: (payload: DesktopNotificationPayload) => void
  ): (() => void) => {
    const listener = (_event: Electron.IpcRendererEvent, payload: DesktopNotificationPayload) =>
      callback(payload);
    ipcRenderer.on("notify:show", listener);
    return () => ipcRenderer.removeListener("notify:show", listener);
  },

  // Window & Tray Controls
  minimizeWindow: (): void => ipcRenderer.send("window:minimize"),
  toggleMaximizeWindow: (): void => ipcRenderer.send("window:maximize"),
  closeWindow: (): void => ipcRenderer.send("window:close"),
  openStudioWindow: (): void => ipcRenderer.send("window:open-studio"),
  quitApp: (): void => ipcRenderer.send("app:quit"),

  syncTrayState: (state: TraySyncPayload): void => ipcRenderer.send("tray:sync-state", state),
  requestTrayAction: (
    action: "toggle-mic" | "create-snapshot" | "open-studio" | "restart" | "quit"
  ): void => ipcRenderer.send("tray:action", action),

  onTrayStateUpdate: (callback: (state: TraySyncPayload) => void): (() => void) => {
    const listener = (_event: Electron.IpcRendererEvent, state: TraySyncPayload) => callback(state);
    ipcRenderer.on("tray:state-updated", listener);
    return () => ipcRenderer.removeListener("tray:state-updated", listener);
  },

  onTrayAction: (callback: (action: string) => void): (() => void) => {
    const listener = (_event: Electron.IpcRendererEvent, action: string) => callback(action);
    ipcRenderer.on("studio:tray-action", listener);
    return () => ipcRenderer.removeListener("studio:tray-action", listener);
  },

  onTrayShown: (callback: (timestamp: number) => void): (() => void) => {
    const listener = (_event: Electron.IpcRendererEvent, ts: number) => callback(ts);
    ipcRenderer.on("tray:shown", listener);
    return () => ipcRenderer.removeListener("tray:shown", listener);
  },
};

contextBridge.exposeInMainWorld("studioBridge", studioBridge);
