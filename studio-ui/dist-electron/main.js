"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
const electron_1 = require("electron");
const path_1 = __importDefault(require("path"));
const authVault_1 = require("./authVault");
const sidecar_1 = require("./sidecar");
const trayWindow_1 = require("./trayWindow");
const APP_DISPLAY_VERSION = "Alpha 1.0.0";
const DEV_SERVER_URL = process.env.VITE_DEV_SERVER_URL;
const DIST_DIR = path_1.default.resolve(__dirname, "..", "dist");
const PRELOAD_PATH = path_1.default.resolve(__dirname, "preload.js");
let mainWindow = null;
let studioTray = null;
let isQuitting = false;
const sidecar = new sidecar_1.EngineSidecar();
const authVault = new authVault_1.AuthVaultService();
function createMainWindow() {
    mainWindow = new electron_1.BrowserWindow({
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
    }
    else {
        void mainWindow.loadFile(path_1.default.join(DIST_DIR, "index.html"));
    }
    mainWindow.on("close", (event) => {
        if (!isQuitting) {
            event.preventDefault();
            mainWindow?.hide();
        }
    });
}
function registerIpcHandlers() {
    electron_1.ipcMain.handle("app:get-version", () => APP_DISPLAY_VERSION);
    // Encrypted Profile Vault IPC
    electron_1.ipcMain.handle("auth:status", () => authVault.getStatus());
    electron_1.ipcMain.handle("auth:register", (_event, payload) => authVault.register(payload.username, payload.password, payload.keepSignedIn));
    electron_1.ipcMain.handle("auth:login", (_event, payload) => authVault.login(payload.password, payload.keepSignedIn));
    electron_1.ipcMain.handle("auth:lock", () => authVault.lockAndSignOut());
    electron_1.ipcMain.handle("auth:export", async () => {
        const result = await electron_1.dialog.showSaveDialog({
            title: "Export Encrypted R&A Studio Profile",
            defaultPath: "ra-studio-profile.rastudio",
            filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }],
        });
        if (result.canceled || !result.filePath)
            return { success: false, canceled: true };
        return authVault.exportEncryptedProfile(result.filePath);
    });
    electron_1.ipcMain.handle("auth:import", async () => {
        const result = await electron_1.dialog.showOpenDialog({
            title: "Import Encrypted R&A Studio Profile",
            properties: ["openFile"],
            filters: [{ name: "R&A Studio Encrypted Profile", extensions: ["rastudio"] }],
        });
        if (result.canceled || result.filePaths.length === 0)
            return { success: false, canceled: true };
        return authVault.importEncryptedProfile(result.filePaths[0]);
    });
    electron_1.ipcMain.handle("dialog:select-folder", async () => {
        const result = await electron_1.dialog.showOpenDialog({
            title: "Select Local Repository Folder to Sync",
            properties: ["openDirectory"],
        });
        if (result.canceled || result.filePaths.length === 0)
            return null;
        return result.filePaths[0];
    });
    electron_1.ipcMain.handle("screen:get-sources", async () => {
        const sources = await electron_1.desktopCapturer.getSources({
            types: ["screen", "window"],
            thumbnailSize: { width: 320, height: 180 },
        });
        return sources.map((src) => ({
            id: src.id,
            name: src.name,
            thumbnailDataUrl: src.thumbnail.toDataURL(),
        }));
    });
    electron_1.ipcMain.on("window:minimize", () => mainWindow?.minimize());
    electron_1.ipcMain.on("window:maximize", () => {
        if (!mainWindow)
            return;
        if (mainWindow.isMaximized())
            mainWindow.unmaximize();
        else
            mainWindow.maximize();
    });
    electron_1.ipcMain.on("window:close", () => mainWindow?.hide());
    electron_1.ipcMain.on("window:open-studio", () => {
        studioTray?.hide();
        if (!mainWindow || mainWindow.isDestroyed()) {
            createMainWindow();
        }
        else {
            mainWindow.show();
            mainWindow.focus();
        }
    });
    electron_1.ipcMain.on("app:quit", () => {
        isQuitting = true;
        electron_1.app.quit();
    });
    electron_1.ipcMain.on("tray:sync-state", (_event, state) => {
        studioTray?.sendToPopover("tray:state-updated", state);
    });
    electron_1.ipcMain.on("tray:action", (_event, action) => {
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
                electron_1.app.relaunch();
                electron_1.app.exit(0);
            });
            return;
        }
        if (action === "quit") {
            isQuitting = true;
            electron_1.app.quit();
            return;
        }
        if (mainWindow && !mainWindow.isDestroyed()) {
            mainWindow.webContents.send("studio:tray-action", action);
        }
    });
}
electron_1.app.whenReady().then(() => {
    const studioRoot = path_1.default.resolve(__dirname, "..");
    sidecar.start(studioRoot);
    registerIpcHandlers();
    createMainWindow();
    studioTray = new trayWindow_1.CustomStudioTray(PRELOAD_PATH, DIST_DIR, DEV_SERVER_URL);
    studioTray.init();
    electron_1.app.on("activate", () => {
        if (!mainWindow || mainWindow.isDestroyed())
            createMainWindow();
        else
            mainWindow.show();
    });
});
electron_1.app.on("before-quit", async (event) => {
    isQuitting = true;
    event.preventDefault();
    studioTray?.destroy();
    await sidecar.stop();
    electron_1.app.exit(0);
});
