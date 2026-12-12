import { BrowserWindow, Tray, nativeImage, screen } from "electron";
import path from "path";

const TRAY_ICON_DATA_URL = "data:image/png;base64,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";

const POPOVER_WIDTH = 328;
const POPOVER_HEIGHT = 432;

export class CustomStudioTray {
  private tray: Tray | null = null;
  private popover: BrowserWindow | null = null;
  private readonly preloadPath: string;
  private readonly devServerUrl?: string;
  private readonly distDir: string;

  constructor(preloadPath: string, distDir: string, devServerUrl?: string) {
    this.preloadPath = preloadPath;
    this.distDir = distDir;
    this.devServerUrl = devServerUrl;
  }

  public init(): void {
    const icon = nativeImage.createFromDataURL(TRAY_ICON_DATA_URL).resize({
      width: 18,
      height: 18,
    });

    this.tray = new Tray(icon);
    this.tray.setToolTip("R&A Studio — 1.0.0-alpha.3");

    // Deliberately do NOT attach a native OS context menu.
    // Both left-click and right-click open the custom frameless Studio Tray Popover.
    this.tray.on("click", () => this.togglePopover());
    this.tray.on("right-click", () => this.togglePopover());

    this.createPopoverWindow();
  }

  private createPopoverWindow(): void {
    this.popover = new BrowserWindow({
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
    } else {
      void this.popover.loadFile(path.join(this.distDir, "tray.html"));
    }

    this.popover.on("blur", () => {
      if (this.popover && !this.popover.webContents.isDevToolsOpened()) {
        this.popover.hide();
      }
    });
  }

  public togglePopover(): void {
    if (!this.popover || this.popover.isDestroyed()) {
      this.createPopoverWindow();
    }
    if (!this.popover) return;

    if (this.popover.isVisible()) {
      this.popover.hide();
      return;
    }

    this.positionPopoverNearTray();
    this.popover.show();
    this.popover.focus();
    this.popover.webContents.send("tray:shown", Date.now());
  }

  public hide(): void {
    if (this.popover && this.popover.isVisible()) {
      this.popover.hide();
    }
  }

  public sendToPopover(channel: string, payload: unknown): void {
    if (this.popover && !this.popover.isDestroyed()) {
      this.popover.webContents.send(channel, payload);
    }
  }

  private positionPopoverNearTray(): void {
    if (!this.tray || !this.popover) return;

    const trayBounds = this.tray.getBounds();
    const display = screen.getDisplayNearestPoint({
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

  public destroy(): void {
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
