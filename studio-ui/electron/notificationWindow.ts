import { BrowserWindow, screen } from "electron";
import path from "path";

export type NotificationPosition = "bottom-right" | "bottom-left" | "top-right" | "top-left";

export interface DesktopNotificationPayload {
  id: string;
  title: string;
  detail?: string;
  variant?: "info" | "success" | "error";
  position: NotificationPosition;
  accentColor: "cyan" | "electric" | "emerald" | "amber";
  soundPreset: "tactile-pulse" | "cyber-chime" | "minimal-soft" | "mute";
  language: "he" | "en";
  durationMs?: number;
}

const OVERLAY_WIDTH = 412;
const OVERLAY_HEIGHT = 280;
const SCREEN_MARGIN = 16;
const IDLE_DESTROY_MS = 8000;

export class DesktopNotificationWindow {
  private win: BrowserWindow | null = null;
  private ready = false;
  private pendingQueue: DesktopNotificationPayload[] = [];
  private hideTimer: NodeJS.Timeout | null = null;
  private idleDestroyTimer: NodeJS.Timeout | null = null;

  private readonly preloadPath: string;
  private readonly distDir: string;
  private readonly devServerUrl?: string;

  constructor(preloadPath: string, distDir: string, devServerUrl?: string) {
    this.preloadPath = preloadPath;
    this.distDir = distDir;
    this.devServerUrl = devServerUrl;
  }

  private ensureWindow(): void {
    if (this.win && !this.win.isDestroyed()) return;

    this.ready = false;
    this.win = new BrowserWindow({
      width: OVERLAY_WIDTH,
      height: OVERLAY_HEIGHT,
      show: false,
      frame: false,
      transparent: true,
      alwaysOnTop: true,
      skipTaskbar: true,
      focusable: false,
      resizable: false,
      movable: false,
      minimizable: false,
      maximizable: false,
      fullscreenable: false,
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

    this.win.setAlwaysOnTop(true, "screen-saver");
    this.win.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true });

    this.win.webContents.on("did-finish-load", () => {
      this.ready = true;
      while (this.pendingQueue.length > 0) {
        const next = this.pendingQueue.shift();
        if (next) this.dispatchToWindow(next);
      }
    });

    if (this.devServerUrl) {
      void this.win.loadURL(`${this.devServerUrl}/notification.html`);
    } else {
      void this.win.loadFile(path.join(this.distDir, "notification.html"));
    }
  }

  public push(payload: DesktopNotificationPayload): void {
    if (this.idleDestroyTimer) {
      clearTimeout(this.idleDestroyTimer);
      this.idleDestroyTimer = null;
    }
    if (this.hideTimer) {
      clearTimeout(this.hideTimer);
      this.hideTimer = null;
    }

    this.ensureWindow();
    if (!this.ready) {
      this.pendingQueue.push(payload);
      return;
    }
    this.dispatchToWindow(payload);
  }

  private dispatchToWindow(payload: DesktopNotificationPayload): void {
    if (!this.win || this.win.isDestroyed()) return;
    this.positionWindow(payload.position);
    this.win.setAlwaysOnTop(true, "screen-saver");
    if (!this.win.isVisible()) {
      this.win.showInactive();
    }
    this.win.webContents.send("notify:show", payload);
  }

  public hideIfEmpty(): void {
    if (this.hideTimer) clearTimeout(this.hideTimer);
    this.hideTimer = setTimeout(() => {
      if (this.win && !this.win.isDestroyed() && this.win.isVisible()) {
        this.win.hide();
      }
      // Destroy idle overlay window after cooldown to keep RAM & GPU usage at zero
      if (this.idleDestroyTimer) clearTimeout(this.idleDestroyTimer);
      this.idleDestroyTimer = setTimeout(() => {
        this.destroy();
      }, IDLE_DESTROY_MS);
    }, 320);
  }

  private positionWindow(position: NotificationPosition): void {
    if (!this.win) return;
    const { workArea } = screen.getPrimaryDisplay();

    const x =
      position === "bottom-left" || position === "top-left"
        ? workArea.x + SCREEN_MARGIN
        : workArea.x + workArea.width - OVERLAY_WIDTH - SCREEN_MARGIN;

    const y =
      position === "top-left" || position === "top-right"
        ? workArea.y + SCREEN_MARGIN
        : workArea.y + workArea.height - OVERLAY_HEIGHT - SCREEN_MARGIN;

    this.win.setPosition(Math.round(x), Math.round(y), false);
  }

  public destroy(): void {
    if (this.hideTimer) {
      clearTimeout(this.hideTimer);
      this.hideTimer = null;
    }
    if (this.idleDestroyTimer) {
      clearTimeout(this.idleDestroyTimer);
      this.idleDestroyTimer = null;
    }
    if (this.win && !this.win.isDestroyed()) {
      this.win.destroy();
    }
    this.win = null;
    this.ready = false;
  }
}
