"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.CustomStudioTray = void 0;
const electron_1 = require("electron");
const path_1 = __importDefault(require("path"));
const TRAY_ICON_DATA_URL = "data:image/png;base64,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";
const POPOVER_WIDTH = 328;
const POPOVER_HEIGHT = 432;
class CustomStudioTray {
    tray = null;
    popover = null;
    preloadPath;
    devServerUrl;
    distDir;
    constructor(preloadPath, distDir, devServerUrl) {
        this.preloadPath = preloadPath;
        this.distDir = distDir;
        this.devServerUrl = devServerUrl;
    }
    init() {
        const icon = electron_1.nativeImage.createFromDataURL(TRAY_ICON_DATA_URL).resize({
            width: 18,
            height: 18,
        });
        this.tray = new electron_1.Tray(icon);
        this.tray.setToolTip("R&A Studio — Alpha 1.0.0");
        // Deliberately do NOT attach a native OS context menu.
        // Both left-click and right-click open the custom frameless Studio Tray Popover.
        this.tray.on("click", () => this.togglePopover());
        this.tray.on("right-click", () => this.togglePopover());
        this.createPopoverWindow();
    }
    createPopoverWindow() {
        this.popover = new electron_1.BrowserWindow({
            width: POPOVER_WIDTH,
            height: POPOVER_HEIGHT,
            show: false,
            frame: false,
            transparent: true,
            resizable: false,
            movable: false,
            minimizable: false,
            maximizable: false,
            fullscreenable: false,
            skipTaskbar: true,
            alwaysOnTop: true,
            hasShadow: false,
            backgroundColor: "#00000000",
            webPreferences: {
                preload: this.preloadPath,
                contextIsolation: true,
                nodeIntegration: false,
                sandbox: true,
                webSecurity: true,
            },
        });
        if (this.devServerUrl) {
            void this.popover.loadURL(`${this.devServerUrl}/tray.html`);
        }
        else {
            void this.popover.loadFile(path_1.default.join(this.distDir, "tray.html"));
        }
        this.popover.on("blur", () => {
            if (this.popover && !this.popover.webContents.isDevToolsOpened()) {
                this.popover.hide();
            }
        });
    }
    togglePopover() {
        if (!this.popover || this.popover.isDestroyed()) {
            this.createPopoverWindow();
        }
        if (!this.popover)
            return;
        if (this.popover.isVisible()) {
            this.popover.hide();
            return;
        }
        this.positionPopoverNearTray();
        this.popover.show();
        this.popover.focus();
        this.popover.webContents.send("tray:shown", Date.now());
    }
    hide() {
        if (this.popover && this.popover.isVisible()) {
            this.popover.hide();
        }
    }
    sendToPopover(channel, payload) {
        if (this.popover && !this.popover.isDestroyed()) {
            this.popover.webContents.send(channel, payload);
        }
    }
    positionPopoverNearTray() {
        if (!this.tray || !this.popover)
            return;
        const trayBounds = this.tray.getBounds();
        const display = electron_1.screen.getDisplayNearestPoint({
            x: trayBounds.x,
            y: trayBounds.y,
        });
        const workArea = display.workArea;
        // Horizontal: center on tray icon, clamped to work area with 10px margin
        let x = Math.round(trayBounds.x + trayBounds.width / 2 - POPOVER_WIDTH / 2);
        x = Math.max(workArea.x + 10, Math.min(x, workArea.x + workArea.width - POPOVER_WIDTH - 10));
        // Vertical: open above taskbar (Windows/Linux bottom tray) or below menu bar (macOS/top tray)
        const isTopBar = trayBounds.y < workArea.y + workArea.height / 2;
        let y = isTopBar
            ? Math.round(trayBounds.y + trayBounds.height + 8)
            : Math.round(trayBounds.y - POPOVER_HEIGHT - 8);
        y = Math.max(workArea.y + 10, Math.min(y, workArea.y + workArea.height - POPOVER_HEIGHT - 10));
        this.popover.setPosition(x, y, false);
    }
    destroy() {
        if (this.popover && !this.popover.isDestroyed()) {
            this.popover.destroy();
        }
        this.popover = null;
        if (this.tray && !this.tray.isDestroyed()) {
            this.tray.destroy();
        }
        this.tray = null;
    }
}
exports.CustomStudioTray = CustomStudioTray;
