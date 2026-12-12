import { app, BrowserWindow, dialog, ipcMain, IpcMainEvent, IpcMainInvokeEvent, shell } from "electron";
import path from "path";
import { pathToFileURL } from "url";
import { checkTailscaleStatus } from "./tailscaleCheck";
import {
  getDefaultInstallDir,
  InstallOptions,
  launchInstalledStudio,
  runWindowsInstallation,
} from "./windowsInstaller";

const DEV_SERVER_URL = app.isPackaged ? undefined : process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path.resolve(__dirname, "preload.js");

const INSTALLER_PAGE = path.join(DIST_DIR, "index.html");
let installerWindow: BrowserWindow | null = null;
let installInProgress = false;
let installedExecutable: string | null = null;

function isInstallerUrl(value: string): boolean {
  try {
    const url = new URL(value);
    return DEV_SERVER_URL
      ? url.origin === new URL(DEV_SERVER_URL).origin
      : url.href === pathToFileURL(INSTALLER_PAGE).href;
  } catch {
    return false;
  }
}

function isInstallerSender(event: IpcMainEvent | IpcMainInvokeEvent): boolean {
  const frame = event.senderFrame;
  return !!installerWindow && !installerWindow.isDestroyed() && !!frame &&
    event.sender === installerWindow.webContents && frame === event.sender.mainFrame &&
    isInstallerUrl(frame.url);
}

function isInstallOptions(value: unknown): value is InstallOptions {
  if (!value || typeof value !== "object") return false;
  const options = value as Partial<InstallOptions>;
  if (typeof options.targetDir !== "string" || !path.isAbsolute(options.targetDir)) return false;
  const target = path.resolve(options.targetDir);
  return target !== path.parse(target).root &&
    typeof options.createDesktopShortcut === "boolean" && typeof options.launchOnStartup === "boolean";
}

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
    title: "TailStudio 1.0.0-alpha.3 — Installer",
    webPreferences: {
      preload: PRELOAD_PATH,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  installerWindow.on("close", (event) => {
    if (installInProgress) event.preventDefault();
  });
  installerWindow.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  installerWindow.webContents.on("will-navigate", (event, url) => {
    if (!isInstallerUrl(url)) event.preventDefault();
  });
  installerWindow.webContents.on("will-redirect", (event, url) => {
    if (!isInstallerUrl(url)) event.preventDefault();
  });

  if (DEV_SERVER_URL) {
    void installerWindow.loadURL(DEV_SERVER_URL);
  } else {
    void installerWindow.loadFile(INSTALLER_PAGE);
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

  ipcMain.handle("installer:start", async (event, options: unknown) => {
    if (!isInstallerSender(event)) throw new Error("Untrusted installer window.");
    if (!isInstallOptions(options)) {
      return { success: false, targetDir: "", error: "Choose a valid installation folder." };
    }
    if (installInProgress) {
      return { success: false, targetDir: options.targetDir, error: "Installation is already running." };
    }
    installInProgress = true;
    installedExecutable = null;
    try {
      const result = await runWindowsInstallation(options, (progress) => {
        if (!event.sender.isDestroyed()) event.sender.send("installer:progress", progress);
      });
      if (result.success) installedExecutable = result.executablePath ?? null;
      return result;
    } finally {
      installInProgress = false;
    }
  });

  ipcMain.handle("installer:launch-and-quit", async (event) => {
    if (!isInstallerSender(event) || !installedExecutable || installInProgress) return false;
    if (!(await launchInstalledStudio(installedExecutable))) return false;
    app.quit();
    return true;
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
