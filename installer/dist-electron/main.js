"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
const electron_1 = require("electron");
const path_1 = __importDefault(require("path"));
const tailscaleCheck_1 = require("./tailscaleCheck");
const windowsInstaller_1 = require("./windowsInstaller");
const DEV_SERVER_URL = process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path_1.default.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path_1.default.resolve(__dirname, "preload.js");
let installerWindow = null;
function createInstallerWindow() {
    installerWindow = new electron_1.BrowserWindow({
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
    }
    else {
        void installerWindow.loadFile(path_1.default.join(DIST_DIR, "index.html"));
    }
}
function registerIpc() {
    electron_1.ipcMain.handle("installer:default-dir", () => (0, windowsInstaller_1.getDefaultInstallDir)());
    electron_1.ipcMain.handle("installer:browse-dir", async (_event, currentPath) => {
        const result = await electron_1.dialog.showOpenDialog({
            title: "Select TailStudio Installation Directory",
            defaultPath: currentPath || (0, windowsInstaller_1.getDefaultInstallDir)(),
            properties: ["openDirectory", "createDirectory"],
        });
        if (result.canceled || result.filePaths.length === 0)
            return null;
        return result.filePaths[0];
    });
    electron_1.ipcMain.handle("installer:check-tailscale", async () => {
        return (0, tailscaleCheck_1.checkTailscaleStatus)();
    });
    electron_1.ipcMain.on("installer:open-tailscale-url", () => {
        void electron_1.shell.openExternal("https://tailscale.com/download/windows");
    });
    electron_1.ipcMain.handle("installer:start", async (_event, options) => {
        return (0, windowsInstaller_1.runWindowsInstallation)(options, (evt) => {
            if (installerWindow && !installerWindow.isDestroyed()) {
                installerWindow.webContents.send("installer:progress", evt);
            }
        });
    });
    electron_1.ipcMain.on("installer:launch-and-quit", (_event, executablePath) => {
        (0, windowsInstaller_1.launchInstalledStudio)(executablePath);
        electron_1.app.quit();
    });
    electron_1.ipcMain.on("installer:minimize", () => installerWindow?.minimize());
    electron_1.ipcMain.on("installer:close", () => electron_1.app.quit());
}
electron_1.app.whenReady().then(() => {
    registerIpc();
    createInstallerWindow();
});
electron_1.app.on("window-all-closed", () => {
    electron_1.app.quit();
});
