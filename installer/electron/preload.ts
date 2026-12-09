import { contextBridge, ipcRenderer } from "electron";

const installerBridge = {
  getDefaultDir: (): Promise<string> => ipcRenderer.invoke("installer:default-dir"),
  browseDirectory: (currentPath: string): Promise<string | null> =>
    ipcRenderer.invoke("installer:browse-dir", currentPath),
  checkTailscale: () => ipcRenderer.invoke("installer:check-tailscale"),
  openTailscaleDownload: (): void => ipcRenderer.send("installer:open-tailscale-url"),
  startInstall: (options: {
    targetDir: string;
    createDesktopShortcut: boolean;
    launchOnStartup: boolean;
  }) => ipcRenderer.invoke("installer:start", options),
  launchStudioAndQuit: (executablePath: string): void =>
    ipcRenderer.send("installer:launch-and-quit", executablePath),
  minimizeWindow: (): void => ipcRenderer.send("installer:minimize"),
  closeWindow: (): void => ipcRenderer.send("installer:close"),
  onProgress: (
    callback: (evt: { percent: number; stage: string; logLine: string }) => void
  ): (() => void) => {
    const listener = (
      _event: Electron.IpcRendererEvent,
      payload: { percent: number; stage: string; logLine: string }
    ) => callback(payload);
    ipcRenderer.on("installer:progress", listener);
    return () => ipcRenderer.removeListener("installer:progress", listener);
  },
};

contextBridge.exposeInMainWorld("installerBridge", installerBridge);
