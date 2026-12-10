import { app, BrowserWindow, dialog, ipcMain, nativeImage, shell } from "electron";
import fs from "fs";
import path from "path";
import { checkTailscaleStatus } from "./tailscaleCheck";
import {
  getDefaultInstallDir,
  InstallOptions,
  launchInstalledStudio,
  runWindowsInstallation,
} from "./windowsInstaller";

const DEV_SERVER_URL = process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path.resolve(__dirname, "preload.js");

let installerWindow: BrowserWindow | null = null;

function createInstallerWindow(): void {
  installerWindow = new BrowserWindow({
    width: 760,
    height: 480,
    resizable: false,
    maximizable: false,
    fullscreenable: false,
    frame: false,
    transparent: true,
    backgroundColor: "#00000000",
    center: true,
    title: "TailStudio Alpha 1.0.0 — Installer",
    webPreferences: {
      preload: PRELOAD_PATH,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  if (DEV_SERVER_URL) {
    void installerWindow.loadURL(DEV_SERVER_URL);
  } else {
    void installerWindow.loadFile(path.join(DIST_DIR, "index.html"));
  }
}

function registerIpc(): void {
  ipcMain.handle("installer:default-dir", () => getDefaultInstallDir());

  ipcMain.handle("installer:browse-dir", async (_event, currentPath: string) => {
    const result = await dialog.showOpenDialog({
      title: "Select TailStudio Installation Directory",
      defaultPath: currentPath || getDefaultInstallDir(),
      properties: ["openDirectory", "createDirectory"],
    });
    if (result.canceled || result.filePaths.length === 0) return null;
    return result.filePaths[0];
  });

  ipcMain.handle("installer:check-tailscale", async () => {
    return checkTailscaleStatus();
  });

  ipcMain.on("installer:open-tailscale-url", () => {
    void shell.openExternal("https://tailscale.com/download/windows");
  });

  ipcMain.handle("installer:start", async (_event, options: InstallOptions) => {
    return runWindowsInstallation(options, (evt) => {
      if (installerWindow && !installerWindow.isDestroyed()) {
        installerWindow.webContents.send("installer:progress", evt);
      }
    });
  });

  ipcMain.on("installer:launch-and-quit", (_event, executablePath: string) => {
    launchInstalledStudio(executablePath);
    app.quit();
  });

  ipcMain.on("installer:minimize", () => installerWindow?.minimize());
  ipcMain.on("installer:close", () => app.quit());
}

app.whenReady().then(() => {
  registerIpc();
  createInstallerWindow();
});

app.on("window-all-closed", () => {
  app.quit();
});
