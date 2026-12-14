import { app, BrowserWindow, desktopCapturer, dialog, ipcMain, nativeImage, session, shell, IpcMainEvent, IpcMainInvokeEvent } from "electron";
import fs from "fs";
import fsp from "fs/promises";
import path from "path";
import os from "os";
import crypto from "crypto";
import { AuthVaultService } from "./authVault";
import { DesktopNotificationPayload, DesktopNotificationWindow } from "./notificationWindow";
import { EngineSidecar } from "./sidecar";
import { CustomStudioTray } from "./trayWindow";

const APP_DISPLAY_VERSION = "1.0.0-alpha.3";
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
const engineLocalToken = crypto.randomBytes(32).toString("hex");

function isTrustedIpcSender(event: IpcMainEvent | IpcMainInvokeEvent): boolean {
  const frame = event.senderFrame;
  if (!frame || frame !== event.sender.mainFrame) return false;

  try {
    const senderUrl = new URL(frame.url);
    if (DEV_SERVER_URL) {
      return senderUrl.origin === new URL(DEV_SERVER_URL).origin;
    }
    if (senderUrl.protocol !== "file:") return false;
    const fileName = path.basename(decodeURIComponent(senderUrl.pathname)).toLowerCase();
    return ["index.html", "tray.html", "notification.html"].includes(fileName);
  } catch {
    return false;
  }
}

function secureHandle(
  channel: string,
  handler: (event: IpcMainInvokeEvent, ...args: any[]) => any
): void {
  ipcMain.handle(channel, (event, ...args) => {
    if (!isTrustedIpcSender(event)) {
      throw new Error("IPC request rejected: untrusted renderer frame.");
    }
    return handler(event, ...args);
  });
}

function secureOn(
  channel: string,
  handler: (event: IpcMainEvent, ...args: any[]) => void
): void {
  ipcMain.on(channel, (event, ...args) => {
    if (!isTrustedIpcSender(event)) {
      event.preventDefault();
      return;
    }
    handler(event, ...args);
  });
}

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

  mainWindow.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  mainWindow.webContents.on("will-navigate", (event, targetUrl) => {
    const allowed = DEV_SERVER_URL
      ? targetUrl.startsWith(new URL(DEV_SERVER_URL).origin)
      : targetUrl.startsWith("file://");
    if (!allowed) event.preventDefault();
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
  secureHandle("app:get-version", () => APP_DISPLAY_VERSION);
  secureHandle("options:open", async () => {
    if (process.platform !== "win32") return { success: false, message: "Options is supported on Windows only." };
    const executableDir = path.dirname(app.getPath("exe"));
    const candidates = [
      path.join(executableDir, "RA-Studio-Options.exe"),
      path.join(process.resourcesPath, "RA-Studio-Options.exe"),
    ];
    const optionsExe = candidates.find((candidate) => fs.existsSync(candidate));
    if (!optionsExe) {
      return { success: false, message: "The Options utility is not installed. Run the latest R&A Studio installer to add it." };
    }
    const { spawn } = await import("child_process");
    const child = spawn(optionsExe, [], { detached: true, stdio: "ignore", windowsHide: false });
    child.once("error", (error) => console.error("[Options] Failed to launch:", error));
    child.unref();
    return { success: true };
  });
  secureHandle("engine:get-token", () => engineLocalToken);
  secureHandle("system:clear-cache", async () => {
    await session.defaultSession.clearCache();
    return { cleared: true, timestamp: Date.now() };
  });

  secureHandle("system:metrics", () => {
    const metrics = app.getAppMetrics();
    const appCpuPercent = metrics.reduce((sum, item) => sum + (item.cpu?.percentCPUUsage || 0), 0);
    const appMemoryMB = metrics.reduce((sum, item) => sum + (item.memory?.workingSetSize || 0), 0) / 1024;
    const totalMemoryMB = os.totalmem() / (1024 * 1024);
    const freeMemoryMB = os.freemem() / (1024 * 1024);
    return {
      cpuPercent: Math.round(appCpuPercent * 10) / 10,
      appMemoryMB: Math.round(appMemoryMB),
      totalMemoryMB: Math.round(totalMemoryMB),
      freeMemoryMB: Math.round(freeMemoryMB),
      processCount: metrics.length,
      capturedAt: Date.now(),
    };
  });

  // Encrypted Profile Vault IPC
  secureHandle("auth:status", () => authVault.getStatus());
  secureHandle(
    "auth:register",
    (_event, payload: { username: string; password: string; keepSignedIn: boolean }) =>
      authVault.register(payload.username, payload.password, payload.keepSignedIn)
  );
  secureHandle(
    "auth:login",
    (_event, payload: { password: string; keepSignedIn: boolean }) =>
      authVault.login(payload.password, payload.keepSignedIn)
  );
  secureHandle("auth:lock", () => authVault.lockAndSignOut());

  secureHandle(
    "auth:update-profile",
    (
      _event,
      payload: { username?: string; avatarDataUrl?: string | null; bannerDataUrl?: string | null }
    ) => authVault.updateProfile(payload)
  );

  secureHandle(
    "auth:change-password",
    (_event, payload: { currentPassword: string; newPassword: string }) =>
      authVault.changePassword(payload.currentPassword, payload.newPassword)
  );

  secureHandle(
    "auth:delete-profile",
    (_event, payload: { currentPassword: string }) => authVault.deleteProfile(payload.currentPassword)
  );

  secureHandle("auth:export", async () => {
    const result = await dialog.showSaveDialog({
      title: "Export Encrypted R&A Studio Profile",
      defaultPath: "ra-studio-profile.rastudio",
      filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }],
    });
    if (result.canceled || !result.filePath) return { success: false, canceled: true };
    return authVault.exportEncryptedProfile(result.filePath);
  });

  secureHandle("auth:import", async (_event, payload: { password: string }) => {
    const result = await dialog.showOpenDialog({
      title: "Import Encrypted R&A Studio Profile",
      properties: ["openFile"],
      filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }],
    });
    if (result.canceled || result.filePaths.length === 0) return { success: false, canceled: true };
    if (!payload || typeof payload.password !== "string" || payload.password.length < 1 || payload.password.length > 1024) {
      return { success: false, error: "PASSWORD_REQUIRED" };
    }
    return authVault.importEncryptedProfile(result.filePaths[0], payload.password);
  });

  secureHandle("dialog:select-image", async () => {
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

  secureHandle("shell:show-in-folder", (_event, targetPath: string) => {
    if (typeof targetPath === "string" && targetPath.trim()) {
      shell.showItemInFolder(targetPath);
      return true;
    }
    return false;
  });

  secureHandle("dialog:select-folder", async () => {
    const result = await dialog.showOpenDialog({
      title: "Select Local Repository Folder to Sync",
      properties: ["openDirectory"],
    });
    if (result.canceled || result.filePaths.length === 0) return null;
    return result.filePaths[0];
  });

  secureHandle("screen:get-sources", async () => {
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
  secureOn("notify:push", (_event, payload: DesktopNotificationPayload) => {
    desktopNotifications?.push(payload);
  });

  secureOn("notify:empty", () => {
    desktopNotifications?.hideIfEmpty();
  });

  secureOn("window:minimize", () => mainWindow?.minimize());
  secureOn("window:maximize", () => {
    if (!mainWindow) return;
    if (mainWindow.isMaximized()) mainWindow.unmaximize();
    else mainWindow.maximize();
  });
  secureOn("window:close", () => mainWindow?.hide());

  secureOn("window:open-studio", () => {
    studioTray?.hide();
    if (!mainWindow || mainWindow.isDestroyed()) {
      createMainWindow();
    } else {
      mainWindow.show();
      mainWindow.focus();
    }
  });

  secureOn("app:quit", () => {
    isQuitting = true;
    app.quit();
  });

  secureOn("tray:sync-state", (_event, state) => {
    studioTray?.sendToPopover("tray:state-updated", state);
  });

  secureOn("tray:action", (_event, action: string) => {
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
  sidecar.start(studioRoot, engineLocalToken);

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
