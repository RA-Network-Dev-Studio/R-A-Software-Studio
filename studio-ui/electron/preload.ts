import { contextBridge, ipcRenderer } from "electron";

export interface TraySyncPayload {
  tailscaleConnected: boolean;
  engineOnline: boolean;
  selfHost: string;
  displayName: string;
  language: "he" | "en";
  themeMode: "system" | "dark" | "light";
  selfIp: string;
  connectedPeerHost: string | null;
  connectedPeerIp: string | null;
  micMuted: boolean;
  voiceActive: boolean;
  watchedFolder: string | null;
  lastSnapshotName: string | null;
}

const studioBridge = {
  getVersion: (): Promise<string> => ipcRenderer.invoke("app:get-version"),
  selectFolder: (): Promise<string | null> => ipcRenderer.invoke("dialog:select-folder"),
  getScreenSources: (): Promise<Array<{ id: string; name: string; thumbnailDataUrl: string }>> =>
    ipcRenderer.invoke("screen:get-sources"),

  // Local Encrypted Identity Vault IPC
  authGetStatus: () => ipcRenderer.invoke("auth:status"),
  authRegister: (username: string, password: string, keepSignedIn: boolean) =>
    ipcRenderer.invoke("auth:register", { username, password, keepSignedIn }),
  authLogin: (password: string, keepSignedIn: boolean) =>
    ipcRenderer.invoke("auth:login", { password, keepSignedIn }),
  authLock: () => ipcRenderer.invoke("auth:lock"),
  authExportProfile: () => ipcRenderer.invoke("auth:export"),
  authImportProfile: () => ipcRenderer.invoke("auth:import"),

  // Window & Tray Controls
  minimizeWindow: (): void => ipcRenderer.send("window:minimize"),
  toggleMaximizeWindow: (): void => ipcRenderer.send("window:maximize"),
  closeWindow: (): void => ipcRenderer.send("window:close"),
  openStudioWindow: (): void => ipcRenderer.send("window:open-studio"),
  quitApp: (): void => ipcRenderer.send("app:quit"),

  syncTrayState: (state: TraySyncPayload): void => ipcRenderer.send("tray:sync-state", state),
  requestTrayAction: (action: "toggle-mic" | "create-snapshot" | "open-studio" | "restart" | "quit"): void =>
    ipcRenderer.send("tray:action", action),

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
