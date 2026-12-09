"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const electron_1 = require("electron");
const studioBridge = {
    getVersion: () => electron_1.ipcRenderer.invoke("app:get-version"),
    selectFolder: () => electron_1.ipcRenderer.invoke("dialog:select-folder"),
    getScreenSources: () => electron_1.ipcRenderer.invoke("screen:get-sources"),
    // Local Encrypted Identity Vault IPC
    authGetStatus: () => electron_1.ipcRenderer.invoke("auth:status"),
    authRegister: (username, password, keepSignedIn) => electron_1.ipcRenderer.invoke("auth:register", { username, password, keepSignedIn }),
    authLogin: (password, keepSignedIn) => electron_1.ipcRenderer.invoke("auth:login", { password, keepSignedIn }),
    authLock: () => electron_1.ipcRenderer.invoke("auth:lock"),
    authExportProfile: () => electron_1.ipcRenderer.invoke("auth:export"),
    authImportProfile: () => electron_1.ipcRenderer.invoke("auth:import"),
    // Window & Tray Controls
    minimizeWindow: () => electron_1.ipcRenderer.send("window:minimize"),
    toggleMaximizeWindow: () => electron_1.ipcRenderer.send("window:maximize"),
    closeWindow: () => electron_1.ipcRenderer.send("window:close"),
    openStudioWindow: () => electron_1.ipcRenderer.send("window:open-studio"),
    quitApp: () => electron_1.ipcRenderer.send("app:quit"),
    syncTrayState: (state) => electron_1.ipcRenderer.send("tray:sync-state", state),
    requestTrayAction: (action) => electron_1.ipcRenderer.send("tray:action", action),
    onTrayStateUpdate: (callback) => {
        const listener = (_event, state) => callback(state);
        electron_1.ipcRenderer.on("tray:state-updated", listener);
        return () => electron_1.ipcRenderer.removeListener("tray:state-updated", listener);
    },
    onTrayAction: (callback) => {
        const listener = (_event, action) => callback(action);
        electron_1.ipcRenderer.on("studio:tray-action", listener);
        return () => electron_1.ipcRenderer.removeListener("studio:tray-action", listener);
    },
    onTrayShown: (callback) => {
        const listener = (_event, ts) => callback(ts);
        electron_1.ipcRenderer.on("tray:shown", listener);
        return () => electron_1.ipcRenderer.removeListener("tray:shown", listener);
    },
};
electron_1.contextBridge.exposeInMainWorld("studioBridge", studioBridge);
