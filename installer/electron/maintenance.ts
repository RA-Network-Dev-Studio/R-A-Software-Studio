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
  try {
    const { stdout } = await execFileAsync("powershell.exe", [
      "-NoProfile", "-NonInteractive", "-Command",
      `(Get-ItemProperty -LiteralPath '${UNINSTALL_KEY}').InstallLocation`
    ], { windowsHide: true, timeout: 10000 });
    const value = stdout.trim();
    if (value && path.isAbsolute(value)) return path.resolve(value);
  } catch { /* fall back to the default location */ }
  return defaultInstallDir();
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
  try {
    const running = await execFileAsync("tasklist.exe", ["/FI", "IMAGENAME eq RA-Studio.exe", "/FO", "CSV", "/NH"], {
      windowsHide: true, timeout: 10000,
    });
    if (running.stdout.toLowerCase().includes('"ra-studio.exe"')) {
      return { success: false, message: "Close R&A Studio on this computer before running Repair, then try again." };
    }
  } catch { /* tasklist failure is non-fatal; file replacement will report any lock errors */ }
  const archivePath = payloadPath();
  if (!fs.existsSync(archivePath)) {
    return { success: false, message: "Repair package is missing. Rebuild the release package and try again." };
  }
  const rootReal = path.resolve(root);
  const zip = new AdmZip(archivePath);
  const entries = zip.getEntries().filter((entry) => !entry.isDirectory);
  if (!entries.some((entry) => entry.entryName.replace(/^[/\\]+/, "") === "RA-Studio.exe")) {
    return { success: false, message: "Repair package is invalid: RA-Studio.exe is missing." };
  }

  const repaired: string[] = [];
  const staging = path.join(path.dirname(rootReal), `.RA-Studio-repair-${process.pid}-${Date.now()}`);
  try {
    await fsp.mkdir(staging, { recursive: false });
    for (const entry of entries) {
      const destination = safeDestination(rootReal, entry.entryName);
      const relative = path.relative(rootReal, destination);
      const staged = safeDestination(staging, relative);
      const data = entry.getData();
      await fsp.mkdir(path.dirname(staged), { recursive: true });
      await fsp.writeFile(staged, data);
      let valid = false;
      try {
        const current = await fsp.readFile(destination);
        valid = createHash("sha256").update(current).digest("hex") === createHash("sha256").update(data).digest("hex");
      } catch { /* missing file */ }
      if (!valid) {
        await fsp.mkdir(path.dirname(destination), { recursive: true });
        const temporary = destination + `.repair-${process.pid}.tmp`;
        await fsp.copyFile(staged, temporary);
        await fsp.rename(temporary, destination);
        repaired.push(relative);
      }
    }
    return {
      success: true,
      message: repaired.length ? `Repair completed. Restored ${repaired.length} damaged or missing files.` : "All application files are already valid. No repairs were needed.",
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
    const tempPath = path.join(os.tmpdir(), `RA-Studio-update-${Date.now()}.exe`);
    await fsp.writeFile(tempPath, bytes, { flag: "wx" });
    const child = spawn(tempPath, [], { detached: true, stdio: "ignore" });
    child.once("error", () => { void fsp.rm(tempPath, { force: true }); });
    child.unref();
    return { success: true, message: `Verified update ${release.tag_name || ""} downloaded. The setup wizard is starting.`, details: [asset.name || "Setup"] };
  } catch (error) {
    return { success: false, message: error instanceof Error ? error.message : "Update check failed." };
  }
}

export async function uninstallInstallation(): Promise<MaintenanceResult> {
  if (process.platform !== "win32") return { success: false, message: "Uninstall is supported on Windows only." };
  const root = await findInstallDir();
  const launcher = path.join(root, "uninstall-ra-studio.cmd");
  if (!fs.existsSync(launcher)) {
    return { success: false, message: `The registered uninstaller was not found in ${root}. No files were removed.` };
  }
  const child = spawn("cmd.exe", ["/d", "/s", "/c", `"${launcher}"`], {
    cwd: root, detached: true, stdio: "ignore", windowsHide: false,
  });
  child.once("error", () => undefined);
  child.unref();
  return {
    success: true,
    message: "The uninstaller has started. It removes application files, shortcuts and the app's Windows registry entries. Personal documents and other files are preserved.",
  };
}
