"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const electron_1 = require("electron");
const installerBridge = {
    getDefaultDir: () => electron_1.ipcRenderer.invoke("installer:default-dir"),
    browseDirectory: (currentPath) => electron_1.ipcRenderer.invoke("installer:browse-dir", currentPath),
    checkTailscale: () => electron_1.ipcRenderer.invoke("installer:check-tailscale"),
    openTailscaleDownload: () => electron_1.ipcRenderer.send("installer:open-tailscale-url"),
    startInstall: (options) => electron_1.ipcRenderer.invoke("installer:start", options),
    launchStudioAndQuit: (executablePath) => electron_1.ipcRenderer.send("installer:launch-and-quit", executablePath),
    minimizeWindow: () => electron_1.ipcRenderer.send("installer:minimize"),
    closeWindow: () => electron_1.ipcRenderer.send("installer:close"),
    onProgress: (callback) => {
        const listener = (_event, payload) => callback(payload);
        electron_1.ipcRenderer.on("installer:progress", listener);
        return () => electron_1.ipcRenderer.removeListener("installer:progress", listener);
    },
};
electron_1.contextBridge.exposeInMainWorld("installerBridge", installerBridge);
