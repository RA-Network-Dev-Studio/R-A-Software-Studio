import AdmZip from "adm-zip";
import { execFile, spawn } from "child_process";
import { app } from "electron";
import fs from "fs";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import { promisify } from "util";

const execFileAsync = promisify(execFile);

export interface InstallOptions {
  targetDir: string;
  createDesktopShortcut: boolean;
  launchOnStartup: boolean;
}

export interface InstallProgressEvent {
  percent: number;
  stage: string;
  logLine: string;
}

export interface InstallResult {
  success: boolean;
  executablePath?: string;
  targetDir: string;
  error?: string;
}

const APP_DISPLAY_NAME = "R&A Studio Alpha 1.0.0";
const APP_VERSION = "1.0.0-alpha.1";
const PUBLISHER = "RA-Studio";
const UNINSTALL_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio";
const RUN_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_REG_VALUE = "TailStudio";

export function getDefaultInstallDir(): string {
  const localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
  return path.join(localAppData, "RA-Studio");
}

function resolvePayloadZipPath(): string {
  if (app.isPackaged) {
    return path.join(process.resourcesPath, "payload.zip");
  }
  return path.resolve(__dirname, "..", "resources", "payload.zip");
}

function escapePsString(val: string): string {
  return val.replace(/'/g, "''");
}

async function runPowerShell(script: string): Promise<void> {
  if (process.platform !== "win32") {
    return;
  }
  await execFileAsync(
    "powershell.exe",
    ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script],
    { timeout: 15000, windowsHide: true }
  );
}

async function createWindowsShortcut(
  shortcutPath: string,
  targetExePath: string,
  workingDir: string,
  description: string
): Promise<void> {
  const ps = `
$ws = New-Object -ComObject WScript.Shell;
$sc = $ws.CreateShortcut('${escapePsString(shortcutPath)}');
$sc.TargetPath = '${escapePsString(targetExePath)}';
$sc.WorkingDirectory = '${escapePsString(workingDir)}';
$sc.IconLocation = '${escapePsString(targetExePath)},0';
$sc.Description = '${escapePsString(description)}';
$sc.Save();
`.trim();
  await runPowerShell(ps);
}

async function writeUninstallerScript(
  targetDir: string,
  desktopShortcutPath: string,
  startMenuDir: string
): Promise<string> {
  const uninstallerPath = path.join(targetDir, "uninstall-ra-studio.cmd");
  const script = `@echo off
setlocal
echo Uninstalling ${APP_DISPLAY_NAME}...
taskkill /IM RA-Studio.exe /F >nul 2>&1
taskkill /IM ra-studio-engine.exe /F >nul 2>&1
reg delete "${RUN_REG_KEY.replace("HKCU:", "HKCU")}" /v "${RUN_REG_VALUE}" /f >nul 2>&1
reg delete "${UNINSTALL_REG_KEY.replace("HKCU:", "HKCU")}" /f >nul 2>&1
if exist "${desktopShortcutPath}" del /f /q "${desktopShortcutPath}"
if exist "${startMenuDir}" rmdir /s /q "${startMenuDir}"
start "" /b cmd /c "timeout /t 2 /nobreak >nul & rmdir /s /q "${targetDir}""
exit /b 0
`;
  await fsp.writeFile(uninstallerPath, script, "utf-8");
  return uninstallerPath;
}

async function registerUninstallEntry(
  targetDir: string,
  exePath: string,
  uninstallerPath: string,
  estimatedSizeKb: number
): Promise<void> {
  const ps = `
New-Item -Path '${UNINSTALL_REG_KEY}' -Force | Out-Null;
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'DisplayName' -Value '${escapePsString(APP_DISPLAY_NAME)}';
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'DisplayVersion' -Value '${APP_VERSION}';
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'Publisher' -Value '${PUBLISHER}';
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'InstallLocation' -Value '${escapePsString(targetDir)}';
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'DisplayIcon' -Value '${escapePsString(exePath)},0';
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'UninstallString' -Value '"${escapePsString(uninstallerPath)}"';
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'EstimatedSize' -Type DWord -Value ${Math.max(1024, Math.round(estimatedSizeKb))};
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'NoModify' -Type DWord -Value 1;
Set-ItemProperty -Path '${UNINSTALL_REG_KEY}' -Name 'NoRepair' -Type DWord -Value 1;
`.trim();
  await runPowerShell(ps);
}

async function registerStartupEntry(exePath: string): Promise<void> {
  const ps = `
New-Item -Path '${RUN_REG_KEY}' -Force | Out-Null;
Set-ItemProperty -Path '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}' -Value '"${escapePsString(exePath)}"';
`.trim();
  await runPowerShell(ps);
}

export async function runWindowsInstallation(
  options: InstallOptions,
  emit: (evt: InstallProgressEvent) => void
): Promise<InstallResult> {
  const targetDir = path.resolve(options.targetDir);
  const payloadPath = resolvePayloadZipPath();

  try {
    emit({
      percent: 4,
      stage: "Preparing destination",
      logLine: `[INIT] Target directory: ${targetDir}`,
    });

    await fsp.mkdir(targetDir, { recursive: true });

    if (!fs.existsSync(payloadPath)) {
      throw new Error(
        `Payload archive missing at ${payloadPath}. Run "npm run build:release" to bundle payload.zip.`
      );
    }

    emit({
      percent: 10,
      stage: "Reading payload archive",
      logLine: `[ARCHIVE] Loading ${path.basename(payloadPath)}...`,
    });

    const zip = new AdmZip(payloadPath);
    const entries = zip.getEntries();
    const totalEntries = Math.max(1, entries.length);
    let totalBytes = 0;

    for (let i = 0; i < entries.length; i++) {
      const entry = entries[i];
      const normalized = entry.entryName.replace(/^[/\\]+/, "");
      const outPath = path.resolve(targetDir, normalized);

      // Guard against Zip Slip path traversal
      if (outPath !== targetDir && !outPath.startsWith(`${targetDir}${path.sep}`)) {
        throw new Error(`Blocked unsafe archive entry: ${entry.entryName}`);
      }

      if (entry.isDirectory) {
        await fsp.mkdir(outPath, { recursive: true });
      } else {
        await fsp.mkdir(path.dirname(outPath), { recursive: true });
        const data = entry.getData();
        totalBytes += data.length;
        await fsp.writeFile(outPath, data);
      }

      // Report smooth progress between 12% and 78%
      if (i % 6 === 0 || i === entries.length - 1) {
        const pct = Math.round(12 + ((i + 1) / totalEntries) * 66);
        emit({
          percent: pct,
          stage: "Extracting Studio & Engine",
          logLine: `[EXTRACT] ${normalized}`,
        });
      }
    }

    const exePath = path.join(targetDir, "RA-Studio.exe");
    const appData = process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming");
    const startMenuDir = path.join(appData, "Microsoft", "Windows", "Start Menu", "Programs", "RA-Studio");
    const startMenuShortcut = path.join(startMenuDir, "R&A Studio.lnk");
    const desktopShortcut = path.join(os.homedir(), "Desktop", "R&A Studio.lnk");

    // Create Start Menu shortcut
    emit({
      percent: 82,
      stage: "Creating Start Menu entry",
      logLine: `[SHORTCUT] Creating Start Menu link -> ${startMenuShortcut}`,
    });
    await fsp.mkdir(startMenuDir, { recursive: true });
    await createWindowsShortcut(startMenuShortcut, exePath, targetDir, APP_DISPLAY_NAME);

    // Optional Desktop shortcut
    if (options.createDesktopShortcut) {
      emit({
        percent: 87,
        stage: "Creating Desktop shortcut",
        logLine: `[SHORTCUT] Creating Desktop link -> ${desktopShortcut}`,
      });
      await createWindowsShortcut(desktopShortcut, exePath, targetDir, APP_DISPLAY_NAME);
    }

    // Optional Launch on Windows Startup
    if (options.launchOnStartup) {
      emit({
        percent: 91,
        stage: "Configuring Windows Startup",
        logLine: `[REGISTRY] Writing HKCU Run entry for TailStudio`,
      });
      await registerStartupEntry(exePath);
    }

    // Write uninstaller script & Windows Apps & Features Registry entry
    emit({
      percent: 95,
      stage: "Registering Windows Apps entry",
      logLine: `[REGISTRY] Registering ${APP_DISPLAY_NAME} in Windows Uninstall keys`,
    });
    const uninstallerPath = await writeUninstallerScript(targetDir, desktopShortcut, startMenuDir);
    await registerUninstallEntry(targetDir, exePath, uninstallerPath, totalBytes / 1024);

    emit({
      percent: 100,
      stage: "Installation complete",
      logLine: `[DONE] R&A Studio Alpha 1.0.0 installed cleanly (${(totalBytes / (1024 * 1024)).toFixed(1)} MB).`,
    });

    return {
      success: true,
      executablePath: exePath,
      targetDir,
    };
  } catch (err) {
    const message = err instanceof Error ? err.message : "Unknown installation error";
    emit({
      percent: 100,
      stage: "Installation failed",
      logLine: `[ERROR] ${message}`,
    });
    return {
      success: false,
      targetDir,
      error: message,
    };
  }
}

export function launchInstalledStudio(executablePath: string): void {
  if (!fs.existsSync(executablePath)) return;
  const child = spawn(executablePath, [], {
    cwd: path.dirname(executablePath),
    detached: true,
    stdio: "ignore",
  });
  child.unref();
}
