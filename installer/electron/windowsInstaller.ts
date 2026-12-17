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

const APP_DISPLAY_NAME = "R&A Studio 1.0.0-alpha.3";
const APP_VERSION = "1.0.0-alpha.3";
const PUBLISHER = "RA-Studio";
const UNINSTALL_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio";
const RUN_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_REG_VALUE = "TailStudio";
const MAX_ARCHIVE_ENTRIES = 10000;
const MAX_ARCHIVE_FILE_BYTES = 512 * 1024 * 1024;
const MAX_ARCHIVE_TOTAL_BYTES = 2 * 1024 * 1024 * 1024;

function safeArchiveEntryPath(entryName: string, isDirectory: boolean): string {
  if (typeof entryName !== "string" || entryName.length === 0 || entryName.includes("\0")) {
    throw new Error("Blocked invalid archive entry name.");
  }
  const slashes = entryName.replace(/\\/g, "/");
  const normalized = isDirectory && slashes.endsWith("/") ? slashes.slice(0, -1) : slashes;
  const segments = normalized.split("/");
  if (!normalized || normalized.startsWith("/") || /^[a-zA-Z]:/.test(normalized) ||
      segments.some((part) => !part || part === "." || part === ".." || part.includes(":"))) {
    throw new Error(`Blocked unsafe archive entry: ${entryName}`);
  }
  return segments.join(path.sep);
}

async function assertNoReparsePath(root: string, target: string): Promise<void> {
  const relative = path.relative(root, target);
  if (relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("Archive path escaped the installation directory.");
  }
  let cursor = root;
  for (const segment of relative ? relative.split(path.sep) : []) {
    cursor = path.join(cursor, segment);
    try {
      if ((await fsp.lstat(cursor)).isSymbolicLink()) {
        throw new Error(`Refusing to write through a reparse point: ${cursor}`);
      }
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") break;
      throw error;
    }
  }
}
const UNINSTALL_SCRIPT = "uninstall-ra-studio.ps1";
const UNINSTALL_LAUNCHER = "uninstall-ra-studio.cmd";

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
  files: string[],
  shortcuts: string[]
): Promise<string> {
  const uninstallerPath = path.join(targetDir, UNINSTALL_LAUNCHER);
  const scriptPath = path.join(targetDir, UNINSTALL_SCRIPT);
  const quote = (value: string) => `\x27${escapePsString(value)}\x27`;
  const script = `
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$directories = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)

function Assert-RegularPath([string]$item) {
  while ($true) {
    $entry = Get-Item -LiteralPath $item -Force -ErrorAction SilentlyContinue
    if ($entry -and ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
      throw "Cannot uninstall through a redirected path: $item"
    }
    if ($item -eq $root) { break }
    $item = [IO.Path]::GetDirectoryName($item)
  }
}

try {
  $files = @(${files.map(quote).join(", ")})
  Assert-RegularPath $root
  foreach ($relativePath in $files) {
    $file = Join-Path $root $relativePath
    Assert-RegularPath $file
    $entry = Get-Item -LiteralPath $file -Force -ErrorAction SilentlyContinue
    if ($entry -and -not $entry.PSIsContainer) {
      Remove-Item -LiteralPath $file -Force
    }
    $parent = [IO.Path]::GetDirectoryName($file)
    while ($parent -ne $root) {
      [void]$directories.Add($parent)
      $parent = [IO.Path]::GetDirectoryName($parent)
    }
  }
  foreach ($directory in ($directories | Sort-Object Length -Descending)) {
    if ([IO.Directory]::Exists($directory)) {
      try { [IO.Directory]::Delete($directory, $false) } catch [IO.IOException] { }
    }
  }
  foreach ($shortcut in @(${shortcuts.map(quote).join(", ")})) {
    if (Test-Path -LiteralPath $shortcut -PathType Leaf) {
      Remove-Item -LiteralPath $shortcut -Force
    }
  }
  Remove-ItemProperty -LiteralPath ${quote(RUN_REG_KEY)} -Name ${quote(RUN_REG_VALUE)} -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath ${quote(UNINSTALL_REG_KEY)} -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $PSCommandPath -Force
} catch {
  Write-Error "Uninstall incomplete. Close R&A Studio and try again. $($_.Exception.Message)" -ErrorAction Continue
  exit 1
}
`;
  const launcher = `@echo off
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0${UNINSTALL_SCRIPT}"
if errorlevel 1 (
  pause
  exit /b 1
)
del /f /q "%~f0"
`;
  await fsp.writeFile(scriptPath, `\uFEFF${script}`, "utf-8");
  await fsp.writeFile(uninstallerPath, launcher, "utf-8");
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

async function configureStartupEntry(exePath: string, enabled: boolean): Promise<void> {
  const executable = escapePsString(exePath);
  const command = `"${executable}"`;
  const ps = enabled ? `
New-Item -Path '${RUN_REG_KEY}' -Force | Out-Null
Set-ItemProperty -LiteralPath '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}' -Value '${command}'
` : `
$current = Get-ItemPropertyValue -LiteralPath '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}' -ErrorAction SilentlyContinue
if ($current -eq '${command}' -or $current -eq '${executable}') {
  Remove-ItemProperty -LiteralPath '${RUN_REG_KEY}' -Name '${RUN_REG_VALUE}'
}
`;
  await runPowerShell(ps.trim());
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
    await assertNoReparsePath(path.parse(targetDir).root, targetDir);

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
    if (entries.length === 0 || entries.length > MAX_ARCHIVE_ENTRIES) {
      throw new Error("The installation archive contains an invalid number of entries.");
    }
    if (!entries.some((entry) => !entry.isDirectory && entry.entryName === "RA-Studio.exe")) {
      throw new Error("The installation archive is missing RA-Studio.exe.");
    }
    const installedFiles: string[] = [];
    const totalEntries = Math.max(1, entries.length);
    let totalBytes = 0;

    for (let i = 0; i < entries.length; i++) {
      const entry = entries[i];
      const normalized = safeArchiveEntryPath(entry.entryName, entry.isDirectory);
      const outPath = path.resolve(targetDir, normalized);
      const relative = path.relative(targetDir, outPath);
      if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
        throw new Error(`Blocked unsafe archive entry: ${entry.entryName}`);
      }

      const header = entry.header as unknown as { size?: number; attr?: number };
      const declaredSize = Number(header.size);
      const attributes = Number(header.attr ?? 0);
      const unixFileType = (attributes >>> 16) & 0xf000;
      if (unixFileType === 0xa000 || (attributes & 0x400) !== 0) {
        throw new Error(`Blocked symbolic link in installation archive: ${entry.entryName}`);
      }
      if (!Number.isSafeInteger(declaredSize) || declaredSize < 0 ||
          (!entry.isDirectory && declaredSize > MAX_ARCHIVE_FILE_BYTES)) {
        throw new Error(`Blocked oversized or malformed archive entry: ${entry.entryName}`);
      }
      totalBytes += declaredSize;
      if (totalBytes > MAX_ARCHIVE_TOTAL_BYTES) {
        throw new Error("The installation archive exceeds the uncompressed size limit.");
      }

      if (entry.isDirectory) {
        await fsp.mkdir(outPath, { recursive: true });
        await assertNoReparsePath(targetDir, outPath);
      } else {
        await fsp.mkdir(path.dirname(outPath), { recursive: true });
        await assertNoReparsePath(targetDir, outPath);
        const data = entry.getData();
        if (data.length !== declaredSize || data.length > MAX_ARCHIVE_FILE_BYTES) {
          throw new Error(`Archive entry size mismatch: ${entry.entryName}`);
        }
        await fsp.writeFile(outPath, data);
        installedFiles.push(relative);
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

    emit({
      percent: 91,
      stage: "Configuring Windows Startup",
      logLine: options.launchOnStartup
        ? "[REGISTRY] Enabling Studio at Windows startup"
        : "[REGISTRY] Disabling Studio at Windows startup for this installation",
    });
    await configureStartupEntry(exePath, options.launchOnStartup);

    // Write uninstaller script & Windows Apps & Features Registry entry
    emit({
      percent: 95,
      stage: "Registering Windows Apps entry",
      logLine: `[REGISTRY] Registering ${APP_DISPLAY_NAME} in Windows Uninstall keys`,
    });
    const shortcuts = options.createDesktopShortcut ? [startMenuShortcut, desktopShortcut] : [startMenuShortcut];
    const uninstallerPath = await writeUninstallerScript(targetDir, installedFiles, shortcuts);
    await registerUninstallEntry(targetDir, exePath, uninstallerPath, totalBytes / 1024);

    emit({
      percent: 100,
      stage: "Installation complete",
      logLine: `[DONE] R&A Studio 1.0.0-alpha.3 installed cleanly (${(totalBytes / (1024 * 1024)).toFixed(1)} MB).`,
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

export function launchInstalledStudio(executablePath: string): Promise<boolean> {
  if (!fs.existsSync(executablePath)) return Promise.resolve(false);
  return new Promise((resolve) => {
    const child = spawn(executablePath, [], {
      cwd: path.dirname(executablePath),
      detached: true,
      stdio: "ignore",
    });
    child.once("error", () => resolve(false));
    child.once("spawn", () => {
      child.unref();
      resolve(true);
    });
  });
}
