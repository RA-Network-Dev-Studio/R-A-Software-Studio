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
import { checkForLatestUpdate, repairInstallation, rollbackLastUpdate, uninstallInstallation } from "./maintenance";

const DEV_SERVER_URL = app.isPackaged ? undefined : process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path.resolve(__dirname, "preload.js");
const INSTALLER_PAGE = path.join(DIST_DIR, "index.html");
let installerWindow: BrowserWindow | null = null;
let installInProgress = false;
let installedExecutable: string | null = null;
const maintenanceMode = app.commandLine.hasSwitch("options") || process.argv.includes("--options") || app.getName().toLowerCase().includes("options") || path.basename(process.execPath).toLowerCase().includes("options");

function isInstallerUrl(value: string): boolean {
  try {
    const url = new URL(value);
    if (DEV_SERVER_URL) return url.origin === new URL(DEV_SERVER_URL).origin;
    const expected = pathToFileURL(INSTALLER_PAGE);
    return url.protocol === "file:" &&
      decodeURIComponent(url.pathname).toLowerCase() === decodeURIComponent(expected.pathname).toLowerCase() &&
      (url.search === "" || url.search === "?mode=options");
  } catch { return false; }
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
    width: maintenanceMode ? 820 : 760,
    height: maintenanceMode ? 560 : 480,
    minWidth: maintenanceMode ? 760 : 0,
    minHeight: maintenanceMode ? 520 : 0,
    resizable: maintenanceMode,
    maximizable: maintenanceMode,
    fullscreenable: false,
    frame: false,
    transparent: true,
    backgroundColor: "#00000000",
    center: true,
    title: maintenanceMode ? "R&A Studio — Options" : "R&A Studio — Setup",
    webPreferences: { preload: PRELOAD_PATH, contextIsolation: true, nodeIntegration: false },
  });
  installerWindow.on("close", (event) => { if (installInProgress) event.preventDefault(); });
  installerWindow.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  installerWindow.webContents.on("will-navigate", (event, url) => { if (!isInstallerUrl(url)) event.preventDefault(); });
  installerWindow.webContents.on("will-redirect", (event, url) => { if (!isInstallerUrl(url)) event.preventDefault(); });
  if (DEV_SERVER_URL) void installerWindow.loadURL(maintenanceMode ? `${DEV_SERVER_URL}?mode=options` : DEV_SERVER_URL);
  else void installerWindow.loadFile(INSTALLER_PAGE, maintenanceMode ? { query: { mode: "options" } } : undefined);
}

function registerIpc(): void {
  ipcMain.handle("installer:default-dir", () => getDefaultInstallDir());
  ipcMain.handle("installer:browse-dir", async (_event, currentPath: string) => {
    const result = await dialog.showOpenDialog({ title: "Select TailStudio Installation Directory", defaultPath: currentPath || getDefaultInstallDir(), properties: ["openDirectory", "createDirectory"] });
    if (result.canceled || result.filePaths.length === 0) return null;
    return result.filePaths[0];
  });
  ipcMain.handle("installer:check-tailscale", async () => checkTailscaleStatus());
  ipcMain.on("installer:open-tailscale-url", () => { void shell.openExternal("https://tailscale.com/download/windows"); });
  ipcMain.handle("installer:start", async (event, options: unknown) => {
    if (!isInstallerSender(event)) throw new Error("Untrusted installer window.");
    if (!isInstallOptions(options)) return { success: false, targetDir: "", error: "Choose a valid installation folder." };
    if (installInProgress) return { success: false, targetDir: options.targetDir, error: "Installation is already running." };
    installInProgress = true;
    installedExecutable = null;
    try {
      const result = await runWindowsInstallation(options, (progress) => {
        if (!event.sender.isDestroyed()) event.sender.send("installer:progress", progress);
      });
      if (result.success) installedExecutable = result.executablePath ?? null;
      return result;
    } finally { installInProgress = false; }
  });
  ipcMain.handle("installer:launch-and-quit", async (event) => {
    if (!isInstallerSender(event) || !installedExecutable || installInProgress) return false;
    if (!(await launchInstalledStudio(installedExecutable))) return false;
    app.quit();
    return true;
  });
  ipcMain.handle("options:check-update", async (event) => {
    if (!isInstallerSender(event) || !maintenanceMode) throw new Error("Untrusted maintenance request.");
    return checkForLatestUpdate();
  });
  ipcMain.handle("options:repair", async (event) => {
    if (!isInstallerSender(event) || !maintenanceMode) throw new Error("Untrusted maintenance request.");
    return repairInstallation();
  });
  ipcMain.handle("options:rollback", async (event) => {
    if (!isInstallerSender(event) || !maintenanceMode) throw new Error("Untrusted maintenance request.");
    return rollbackLastUpdate();
  });
  ipcMain.handle("options:uninstall", async (event) => {
    if (!isInstallerSender(event) || !maintenanceMode) throw new Error("Untrusted maintenance request.");
    const confirmation = await dialog.showMessageBox(installerWindow!, {
      type: "warning", buttons: ["Cancel", "Uninstall"], defaultId: 0, cancelId: 0,
      title: "Uninstall R&A Studio",
      message: "Remove R&A Studio from this computer?",
      detail: "Application files, shortcuts and Windows app registration will be removed. Personal documents and files not installed by R&A Studio are preserved.",
    });
    if (confirmation.response !== 1) return { success: false, message: "Uninstall cancelled." };
    const result = await uninstallInstallation();
    if (result.success) setTimeout(() => app.quit(), 1200);
    return result;
  });
  ipcMain.on("installer:minimize", () => installerWindow?.minimize());
  ipcMain.on("installer:close", () => app.quit());
}

app.whenReady().then(() => { registerIpc(); createInstallerWindow(); });
app.on("window-all-closed", () => { app.quit(); });
