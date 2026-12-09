import { app, BrowserWindow, desktopCapturer, dialog, ipcMain } from "electron";
import path from "path";
import { AuthVaultService } from "./authVault";
import { EngineSidecar } from "./sidecar";
import { CustomStudioTray } from "./trayWindow";

const APP_DISPLAY_VERSION = "Alpha 1.0.0";
const DEV_SERVER_URL = process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path.resolve(__dirname, "preload.js");

let mainWindow: BrowserWindow | null = null;
let studioTray: CustomStudioTray | null = null;
let isQuitting = false;
const sidecar = new EngineSidecar();
const authVault = new AuthVaultService();

function createMainWindow(): void {
  mainWindow = new BrowserWindow({
    width: 1380,
    height: 860,
    minWidth: 1040,
    minHeight: 660,
    frame: false,
    backgroundColor: "#070F1C",
    title: `R&A Studio — ${APP_DISPLAY_VERSION}`,
    webPreferences: {
      preload: PRELOAD_PATH,
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      webSecurity: true,
    },
  });

  if (DEV_SERVER_URL) {
    void mainWindow.loadURL(DEV_SERVER_URL);
  } else {
    void mainWindow.loadFile(path.join(DIST_DIR, "index.html"));
  }

  mainWindow.on("close", (event) => {
    if (!isQuitting) {
      event.preventDefault();
      mainWindow?.hide();
    }
  });
}

function registerIpcHandlers(): void {
  ipcMain.handle("app:get-version", () => APP_DISPLAY_VERSION);

  // Encrypted Profile Vault IPC
  ipcMain.handle("auth:status", () => authVault.getStatus());
  ipcMain.handle(
    "auth:register",
    (_event, payload: { username: string; password: string; keepSignedIn: boolean }) =>
      authVault.register(payload.username, payload.password, payload.keepSignedIn)
  );
  ipcMain.handle(
    "auth:login",
    (_event, payload: { password: string; keepSignedIn: boolean }) =>
      authVault.login(payload.password, payload.keepSignedIn)
  );
  ipcMain.handle("auth:lock", () => authVault.lockAndSignOut());

  ipcMain.handle("auth:export", async () => {
    const result = await dialog.showSaveDialog({
      title: "Export Encrypted R&A Studio Profile",
      defaultPath: "ra-studio-profile.rastudio",
      filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }],
    });
    if (result.canceled || !result.filePath) return { success: false, canceled: true };
    return authVault.exportEncryptedProfile(result.filePath);
  });

  ipcMain.handle("auth:import", async () => {
    const result = await dialog.showOpenDialog({
      title: "Import Encrypted R&A Studio Profile",
      properties: ["openFile"],
      filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }],
    });
    if (result.canceled || result.filePaths.length === 0) return { success: false, canceled: true };
    return authVault.importEncryptedProfile(result.filePaths[0]);
  });

  ipcMain.handle("dialog:select-folder", async () => {
    const result = await dialog.showOpenDialog({
      title: "Select Local Repository Folder to Sync",
      properties: ["openDirectory"],
    });
    if (result.canceled || result.filePaths.length === 0) return null;
    return result.filePaths[0];
  });

  ipcMain.handle("screen:get-sources", async () => {
    const sources = await desktopCapturer.getSources({
      types: ["screen", "window"],
      thumbnailSize: { width: 320, height: 180 },
    });
    return sources.map((src) => ({
      id: src.id,
      name: src.name,
      thumbnailDataUrl: src.thumbnail.toDataURL(),
    }));
  });

  ipcMain.on("window:minimize", () => mainWindow?.minimize());
  ipcMain.on("window:maximize", () => {
    if (!mainWindow) return;
    if (mainWindow.isMaximized()) mainWindow.unmaximize();
    else mainWindow.maximize();
  });
  ipcMain.on("window:close", () => mainWindow?.hide());

  ipcMain.on("window:open-studio", () => {
    studioTray?.hide();
    if (!mainWindow || mainWindow.isDestroyed()) {
      createMainWindow();
    } else {
      mainWindow.show();
      mainWindow.focus();
    }
  });

  ipcMain.on("app:quit", () => {
    isQuitting = true;
    app.quit();
  });

  ipcMain.on("tray:sync-state", (_event, state) => {
    studioTray?.sendToPopover("tray:state-updated", state);
  });

  ipcMain.on("tray:action", (_event, action: string) => {
    if (action === "open-studio") {
      studioTray?.hide();
      mainWindow?.show();
      mainWindow?.focus();
      return;
    }
    if (action === "restart") {
      isQuitting = true;
      studioTray?.destroy();
      void sidecar.stop().finally(() => {
        app.relaunch();
        app.exit(0);
      });
      return;
    }
    if (action === "quit") {
      isQuitting = true;
      app.quit();
      return;
    }
    if (mainWindow && !mainWindow.isDestroyed()) {
      mainWindow.webContents.send("studio:tray-action", action);
    }
  });
}

app.whenReady().then(() => {
  const studioRoot = path.resolve(__dirname, "..");
  sidecar.start(studioRoot);

  registerIpcHandlers();
  createMainWindow();

  studioTray = new CustomStudioTray(PRELOAD_PATH, DIST_DIR, DEV_SERVER_URL);
  studioTray.init();

  app.on("activate", () => {
    if (!mainWindow || mainWindow.isDestroyed()) createMainWindow();
    else mainWindow.show();
  });
});

app.on("before-quit", async (event) => {
  isQuitting = true;
  event.preventDefault();
  studioTray?.destroy();
  await sidecar.stop();
  app.exit(0);
});
