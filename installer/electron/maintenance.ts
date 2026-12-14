import AdmZip from "adm-zip";
import { createHash } from "crypto";
import { spawn } from "child_process";
import { app } from "electron";
import fs from "fs";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import { execFile } from "child_process";
import { promisify } from "util";

const execFileAsync = promisify(execFile);
const OWNER = "RA-Network-Dev-Studio";
const REPOSITORY = "R-A-Software-Studio";
const UNINSTALL_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio";

export interface MaintenanceResult {
  success: boolean;
  message: string;
  details?: string[];
}

function defaultInstallDir(): string {
  return path.join(process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local"), "RA-Studio");
}

async function findInstallDir(): Promise<string> {
  const candidates = new Set<string>([
    defaultInstallDir(),
    path.join(process.env.LOCALAPPDATA || "", "Programs", "RA-Studio"),
    path.join(process.env.ProgramFiles || "C:\\Program Files", "RA-Studio"),
  ].filter(Boolean).map((item) => path.resolve(item)));

  // Prefer the registered install location, but never trust it without checking
  // that it actually contains the Studio executable.
  try {
    const { stdout } = await execFileAsync("reg.exe", [
      "query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio",
      "/v", "InstallLocation",
    ], { windowsHide: true, timeout: 10000 });
    const match = stdout.match(/InstallLocation\s+REG_SZ\s+(.+)/i);
    if (match?.[1]?.trim()) candidates.add(path.resolve(match[1].trim()));
  } catch { /* registry entry may not exist */ }

  for (const candidate of candidates) {
    if (fs.existsSync(path.join(candidate, "RA-Studio.exe"))) return candidate;
  }
  // Return the default so the caller can provide a useful missing-install error.
  return defaultInstallDir();
}

function rollbackRoot(): string {
  return path.join(process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local"), "RA-Studio-Rollback");
}

async function createRollbackBackup(): Promise<string | null> {
  const installDir = await findInstallDir();
  if (!fs.existsSync(path.join(installDir, "RA-Studio.exe"))) return null;
  const root = rollbackRoot();
  const backupDir = path.join(root, new Date().toISOString().replace(/[:.]/g, "-"));
  await fsp.mkdir(root, { recursive: true });
  await fsp.cp(installDir, backupDir, { recursive: true, errorOnExist: true, force: false });
  await fsp.writeFile(path.join(root, "latest.json"), JSON.stringify({ backupDir, installDir, createdAt: Date.now() }, null, 2), "utf8");
  return backupDir;
}

export async function rollbackLastUpdate(): Promise<MaintenanceResult> {
  if (process.platform !== "win32") return { success: false, message: "Rollback is supported on Windows only." };
  const root = rollbackRoot();
  const pointer = path.join(root, "latest.json");
  if (!fs.existsSync(pointer)) return { success: false, message: "No verified pre-update backup was found on this computer." };
  try {
    const metadata = JSON.parse(await fsp.readFile(pointer, "utf8")) as { backupDir?: string; installDir?: string };
    if (!metadata.backupDir || !metadata.installDir || !fs.existsSync(path.join(metadata.backupDir, "RA-Studio.exe"))) {
      throw new Error("The rollback backup is incomplete or missing.");
    }
    const current = await findInstallDir();
    if (path.resolve(current) !== path.resolve(metadata.installDir)) throw new Error("The installation folder changed since the backup was created.");
    await execFileAsync("taskkill.exe", ["/IM", "RA-Studio.exe", "/T", "/F"], { windowsHide: true, timeout: 10000 }).catch(() => undefined);
    await new Promise((resolve) => setTimeout(resolve, 900));
    await fsp.cp(metadata.backupDir, current, { recursive: true, force: true });
    return { success: true, message: "The previous application files were restored. Start R&A Studio again.", details: [metadata.backupDir, current] };
  } catch (error) {
    return { success: false, message: error instanceof Error ? error.message : "Rollback failed." };
  }
}

function payloadPath(): string {
  return app.isPackaged
    ? path.join(process.resourcesPath, "payload.zip")
    : path.resolve(__dirname, "..", "resources", "payload.zip");
}

function safeDestination(root: string, entryName: string): string {
  const normalized = entryName.replace(/^[/\\]+/, "");
  const destination = path.resolve(root, normalized);
  if (destination !== root && !destination.startsWith(root + path.sep)) {
    throw new Error(`Unsafe path in repair archive: ${entryName}`);
  }
  return destination;
}

export async function repairInstallation(): Promise<MaintenanceResult> {
  if (process.platform !== "win32") return { success: false, message: "Repair is supported on Windows only." };
  const root = await findInstallDir();
  const archivePath = payloadPath();

  if (!fs.existsSync(path.join(root, "RA-Studio.exe"))) {
    return { success: false, message: `R&A Studio was not found in the detected installation folder: ${root}. Reinstall the application first.` };
  }
  if (!fs.existsSync(archivePath)) {
    return { success: false, message: `The repair package is missing: ${archivePath}. Rebuild or reinstall using the latest installer.` };
  }

  try {
    const running = await execFileAsync("tasklist.exe", ["/FI", "IMAGENAME eq RA-Studio.exe", "/FO", "CSV", "/NH"], {
      windowsHide: true, timeout: 10000,
    });
    if (running.stdout.toLowerCase().includes('"ra-studio.exe"')) {
      return { success: false, message: "Close R&A Studio on this computer before running Repair, then try again." };
    }
  } catch { /* file locks will be reported during replacement */ }

  const repaired: string[] = [];
  const staging = path.join(os.tmpdir(), `RA-Studio-repair-stage-${process.pid}-${Date.now()}`);
  try {
    const zip = new AdmZip(archivePath);
    const entries = zip.getEntries().filter((entry) => !entry.isDirectory);
    const normalizedNames = entries.map((entry) => entry.entryName.replace(/^[\\/]+/, "").replace(/\\\\/g, "/"));
    if (!normalizedNames.includes("RA-Studio.exe") || entries.length < 5) {
      throw new Error("Repair package is incomplete or invalid. No application files were changed.");
    }

    await fsp.mkdir(staging, { recursive: false });
    for (const entry of entries) {
      const relative = entry.entryName.replace(/^[\\/]+/, "").replace(/\\\\/g, path.sep);
      const destination = safeDestination(path.resolve(root), relative);
      const staged = safeDestination(staging, relative);
      const data = entry.getData();
      await fsp.mkdir(path.dirname(staged), { recursive: true });
      await fsp.writeFile(staged, data);

      let valid = false;
      try {
        const current = await fsp.readFile(destination);
        valid = createHash("sha256").update(current).digest("hex") === createHash("sha256").update(data).digest("hex");
      } catch { /* absent or unreadable file is restored below */ }

      if (!valid) {
        await fsp.mkdir(path.dirname(destination), { recursive: true });
        const temporary = destination + `.repair-${process.pid}.tmp`;
        await fsp.copyFile(staged, temporary);
        await fsp.rm(destination, { force: true }).catch(() => undefined);
        await fsp.rename(temporary, destination);
        repaired.push(relative);
      }
    }
    return {
      success: true,
      message: repaired.length
        ? `Repair completed. Restored ${repaired.length} missing or damaged application files.`
        : "All application files match the repair package. No repairs were needed.",
      details: repaired,
    };
  } catch (error) {
    return { success: false, message: error instanceof Error ? error.message : "Repair failed.", details: repaired };
  } finally {
    await fsp.rm(staging, { recursive: true, force: true }).catch(() => undefined);
  }
}

export async function checkForLatestUpdate(): Promise<MaintenanceResult> {
  if (process.platform !== "win32") return { success: false, message: "Updates are supported on Windows only." };
  try {
    const response = await fetch(`https://api.github.com/repos/${OWNER}/${REPOSITORY}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json", "User-Agent": "RA-Studio-Options" },
      signal: AbortSignal.timeout(15000),
    });
    if (!response.ok) {
      throw new Error(response.status === 404
        ? "Latest release could not be accessed. The repository may be private or no public release is available."
        : `GitHub update check failed (HTTP ${response.status}).`);
    }
    const release = await response.json() as {
      tag_name?: string;
      html_url?: string;
      assets?: Array<{ name?: string; browser_download_url?: string; digest?: string | null; size?: number }>;
    };
    const asset = release.assets?.find((item) =>
      item.name?.toLowerCase().endsWith("-setup.exe") && item.browser_download_url && item.digest?.startsWith("sha256:")
    );
    if (!asset?.browser_download_url || !asset.digest) {
      return {
        success: false,
        message: "A latest release exists, but it has no SHA-256 verified setup asset. Update was stopped for safety.",
        details: [release.tag_name || "Latest release", release.html_url || ""].filter(Boolean),
      };
    }
    const download = await fetch(asset.browser_download_url, { signal: AbortSignal.timeout(120000) });
    if (!download.ok) throw new Error(`Setup download failed (HTTP ${download.status}).`);
    const bytes = Buffer.from(await download.arrayBuffer());
    if (asset.size && bytes.length !== asset.size) throw new Error("Downloaded setup size does not match GitHub release metadata.");
    const actual = createHash("sha256").update(bytes).digest("hex");
    if (actual.toLowerCase() !== asset.digest.slice("sha256:".length).toLowerCase()) {
      throw new Error("Setup integrity check failed. The downloaded file was not executed.");
    }
    const backupDir = await createRollbackBackup();
    const tempPath = path.join(os.tmpdir(), `RA-Studio-update-${Date.now()}.exe`);
    await fsp.writeFile(tempPath, bytes, { flag: "wx" });
    const child = spawn(tempPath, [], { detached: true, stdio: "ignore" });
    child.once("error", () => { void fsp.rm(tempPath, { force: true }); });
    child.unref();
    return { success: true, message: `Verified update ${release.tag_name || ""} downloaded. The setup wizard is starting.`, details: [asset.name || "Setup", ...(backupDir ? [`Rollback backup: ${backupDir}`] : ["No existing installation backup was needed or found."])] };
  } catch (error) {
    return { success: false, message: error instanceof Error ? error.message : "Update check failed." };
  }
}

export async function uninstallInstallation(): Promise<MaintenanceResult> {
  if (process.platform !== "win32") return { success: false, message: "Uninstall is supported on Windows only." };
  const root = await findInstallDir();
  if (!fs.existsSync(path.join(root, "RA-Studio.exe"))) {
    return { success: false, message: `The application folder was not found at ${root}. No files were removed.` };
  }

  const local = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
  const roaming = process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming");
  const desktop = path.join(os.homedir(), "Desktop");
  const startMenu = path.join(roaming, "Microsoft", "Windows", "Start Menu", "Programs");
  const exactTargets = [
    root,
    path.join(local, "RA-Studio"),
    path.join(roaming, "RA-Studio"),
    path.join(roaming, "R&A Studio"),
    path.join(local, "R&A Studio"),
    rollbackRoot(),
  ];
  const shortcuts = [
    path.join(desktop, "R&A Studio.lnk"),
    path.join(startMenu, "R&A Studio.lnk"),
    path.join(startMenu, "RA-Studio", "R&A Studio.lnk"),
  ];

  const ps = [
    "$ErrorActionPreference = 'Continue'",
    `while (Get-Process -Id ${process.pid} -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 400 }`,
    "Get-Process -Name 'RA-Studio' -ErrorAction SilentlyContinue | Stop-Process -Force",
    "Start-Sleep -Milliseconds 700",
    ...exactTargets.map((target) => `if (Test-Path -LiteralPath ${JSON.stringify(target)}) { Remove-Item -LiteralPath ${JSON.stringify(target)} -Recurse -Force -ErrorAction Stop }`),
    ...shortcuts.map((target) => `if (Test-Path -LiteralPath ${JSON.stringify(target)}) { Remove-Item -LiteralPath ${JSON.stringify(target)} -Force }`),
    "Remove-ItemProperty -LiteralPath 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'TailStudio' -ErrorAction SilentlyContinue",
    "Remove-Item -LiteralPath 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio' -Recurse -Force -ErrorAction SilentlyContinue",
    "$remaining = @(" + exactTargets.map((target) => `(Test-Path -LiteralPath ${JSON.stringify(target)})`).join(",") + ")",
    "if ($remaining -contains $true) { exit 2 }",
  ].join("; ");
  const encoded = Buffer.from(ps, "utf16le").toString("base64");
  try {
    const cleanup = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encoded], {
      detached: true, stdio: "ignore", windowsHide: true,
    });
    cleanup.once("error", (error) => console.error("[Options] Could not start delayed cleanup:", error));
    cleanup.unref();
    return {
      success: true,
      message: "Full removal has been scheduled. The maintenance utility will close, then Windows will remove the application files, app-owned data folders, shortcuts, rollback backups and uninstall registration. Personal files outside those folders are not touched.",
      details: [...exactTargets, ...shortcuts],
    };
  } catch (error) {
    return {
      success: false,
      message: `Uninstall could not remove every application file. Close R&A Studio and try again. ${error instanceof Error ? error.message : ""}`,
      details: exactTargets,
    };
  }
}
