export interface TailscalePreflightResult {
  installed: boolean;
  running: boolean;
  version?: string;
  tailscaleIp?: string;
  hostName?: string;
  detail: string;
}
export interface InstallProgressEvent { percent: number; stage: string; logLine: string; }
export interface InstallResult { success: boolean; executablePath?: string; targetDir: string; error?: string; }
export interface MaintenanceResult { success: boolean; message: string; details?: string[]; }
export interface InstallerBridgeAPI {
  getDefaultDir: () => Promise<string>;
  browseDirectory: (currentPath: string) => Promise<string | null>;
  checkTailscale: () => Promise<TailscalePreflightResult>;
  openTailscaleDownload: () => void;
  startInstall: (options: { targetDir: string; createDesktopShortcut: boolean; launchOnStartup: boolean }) => Promise<InstallResult>;
  launchStudioAndQuit: () => Promise<boolean>;
  checkForUpdate: () => Promise<MaintenanceResult>;
  repairInstallation: () => Promise<MaintenanceResult>;
  rollbackInstallation: () => Promise<MaintenanceResult>;
  uninstallInstallation: () => Promise<MaintenanceResult>;
  minimizeWindow: () => void;
  closeWindow: () => void;
  onProgress: (callback: (evt: InstallProgressEvent) => void) => () => void;
}
declare global { interface Window { installerBridge?: InstallerBridgeAPI; } }
