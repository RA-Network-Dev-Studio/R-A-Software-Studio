import { app, BrowserWindow, desktopCapturer, dialog, ipcMain, nativeImage, session, shell } from "electron";
import fs from "fs";
import fsp from "fs/promises";
import path from "path";
import { AuthVaultService } from "./authVault";
import { DesktopNotificationPayload, DesktopNotificationWindow } from "./notificationWindow";
import { EngineSidecar } from "./sidecar";
import { CustomStudioTray } from "./trayWindow";

const APP_DISPLAY_VERSION = "Alpha 1.0.0";
if (process.platform === "win32") {
  app.setAppUserModelId("com.rastudio.desktop");
}

function resolveAppIcon() {
  const candidates = [
    path.join(app.getAppPath(), "assets", "icon.ico"),
    path.join(app.getAppPath(), "assets", "icon.png"),
    path.resolve(__dirname, "..", "assets", "icon.ico"),
    path.resolve(__dirname, "..", "assets", "icon.png"),
  ];
  for (const p of candidates) {
    if (fs.existsSync(p)) {
      const img = nativeImage.createFromPath(p);
      if (!img.isEmpty()) return img;
    }
  }
  return undefined;
}
const DEV_SERVER_URL = process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path.resolve(__dirname, "preload.js");
const MAX_IMAGE_BYTES = 2.5 * 1024 * 1024;

let mainWindow: BrowserWindow | null = null;
let studioTray: CustomStudioTray | null = null;
let desktopNotifications: DesktopNotificationWindow | null = null;
let isQuitting = false;
const sidecar = new EngineSidecar();
const authVault = new AuthVaultService();

function createMainWindow(): void {
  const appIcon = resolveAppIcon();
  mainWindow = new BrowserWindow({
    icon: appIcon,
    width: 1380,
    height: 860,
    minWidth: 1040,
    minHeight: 660,
    frame: false,
    backgroundColor: "#0D0F12",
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

  mainWindow.once("ready-to-show", () => {
    console.log(`[Startup] Main window ready after ${Math.round(process.uptime() * 1000)} ms.`);
  });

  mainWindow.on("close", (event) => {
    if (!isQuitting) {
      event.preventDefault();
      mainWindow?.hide();
    }
  });
}

function registerIpcHandlers(): void {
  ipcMain.handle("app:get-version", () => APP_DISPLAY_VERSION);
  ipcMain.handle("system:clear-cache", async () => {
    await session.defaultSession.clearCache();
    return { cleared: true, timestamp: Date.now() };
  });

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

  ipcMain.handle(
    "auth:update-profile",
    (
      _event,
      payload: { username?: string; avatarDataUrl?: string | null; bannerDataUrl?: string | null }
    ) => authVault.updateProfile(payload)
  );

  ipcMain.handle(
    "auth:change-password",
    (_event, payload: { currentPassword: string; newPassword: string }) =>
      authVault.changePassword(payload.currentPassword, payload.newPassword)
  );

  ipcMain.handle(
    "auth:delete-profile",
    (_event, payload: { currentPassword: string }) => authVault.deleteProfile(payload.currentPassword)
  );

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

  ipcMain.handle("dialog:select-image", async () => {
    const result = await dialog.showOpenDialog({
      title: "Select Profile Image",
      properties: ["openFile"],
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (result.canceled || result.filePaths.length === 0) return { canceled: true };

    const filePath = result.filePaths[0];
    const stat = await fsp.stat(filePath);
    if (stat.size > MAX_IMAGE_BYTES) {
      return { error: "IMAGE_TOO_LARGE" };
    }

    const ext = path.extname(filePath).toLowerCase().replace(".", "");
    const mime = ext === "png" ? "image/png" : ext === "webp" ? "image/webp" : "image/jpeg";
    const data = await fsp.readFile(filePath);
    return { dataUrl: `data:${mime};base64,${data.toString("base64")}` };
  });

  ipcMain.handle("shell:show-in-folder", (_event, targetPath: string) => {
    if (typeof targetPath === "string" && targetPath.trim()) {
      shell.showItemInFolder(targetPath);
      return true;
    }
    return false;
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
      thumbnailSize: { width: 400, height: 225 },
    });
    return sources.map((src) => ({
      id: src.id,
      name: src.name,
      thumbnailDataUrl: src.thumbnail.toDataURL(),
    }));
  });

  // External Desktop Floating Overlay Notifications IPC
  ipcMain.on("notify:push", (_event, payload: DesktopNotificationPayload) => {
    desktopNotifications?.push(payload);
  });

  ipcMain.on("notify:empty", () => {
    desktopNotifications?.hideIfEmpty();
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
      desktopNotifications?.destroy();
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

  // Register Electron 33 display media handler for reliable Screen Share
  session.defaultSession.setDisplayMediaRequestHandler(async (_request, callback) => {
    try {
      const sources = await desktopCapturer.getSources({ types: ["screen", "window"] });
      if (sources.length > 0) {
        callback({ video: sources[0] });
      } else {
        callback({});
      }
    } catch {
      callback({});
    }
  });

  // Lazy-instantiated only when an alert fires (0 idle RAM/CPU)
  desktopNotifications = new DesktopNotificationWindow(PRELOAD_PATH, DIST_DIR, DEV_SERVER_URL);

  app.on("activate", () => {
    if (!mainWindow || mainWindow.isDestroyed()) createMainWindow();
    else mainWindow.show();
  });
});

app.on("before-quit", async (event) => {
  isQuitting = true;
  event.preventDefault();
  studioTray?.destroy();
  desktopNotifications?.destroy();
  await sidecar.stop();
  app.exit(0);
});
