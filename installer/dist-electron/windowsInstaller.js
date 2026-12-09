"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.getDefaultInstallDir = getDefaultInstallDir;
exports.runWindowsInstallation = runWindowsInstallation;
exports.launchInstalledStudio = launchInstalledStudio;
const adm_zip_1 = __importDefault(require("adm-zip"));
const child_process_1 = require("child_process");
const electron_1 = require("electron");
const fs_1 = __importDefault(require("fs"));
const promises_1 = __importDefault(require("fs/promises"));
const os_1 = __importDefault(require("os"));
const path_1 = __importDefault(require("path"));
const util_1 = require("util");
const execFileAsync = (0, util_1.promisify)(child_process_1.execFile);
const APP_DISPLAY_NAME = "R&A Studio Alpha 1.0.0";
const APP_VERSION = "1.0.0-alpha.1";
const PUBLISHER = "RA-Studio";
const UNINSTALL_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RA-Studio";
const RUN_REG_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
function getDefaultInstallDir() {
    const localAppData = process.env.LOCALAPPDATA || path_1.default.join(os_1.default.homedir(), "AppData", "Local");
    return path_1.default.join(localAppData, "RA-Studio");
}
function resolvePayloadZipPath() {
    if (electron_1.app.isPackaged) {
        return path_1.default.join(process.resourcesPath, "payload.zip");
    }
    return path_1.default.resolve(__dirname, "..", "resources", "payload.zip");
}
function escapePsString(val) {
    return val.replace(/'/g, "''");
}
async function runPowerShell(script) {
    if (process.platform !== "win32") {
        return;
    }
    await execFileAsync("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script], { timeout: 15000, windowsHide: true });
}
async function createWindowsShortcut(shortcutPath, targetExePath, workingDir, description) {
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
async function writeUninstallerScript(targetDir, desktopShortcutPath, startMenuDir) {
    const uninstallerPath = path_1.default.join(targetDir, "uninstall-ra-studio.cmd");
    const script = `@echo off
setlocal
echo Uninstalling ${APP_DISPLAY_NAME}...
taskkill /IM RA-Studio.exe /F >nul 2>&1
taskkill /IM ra-studio-engine.exe /F >nul 2>&1
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "RA-Studio" /f >nul 2>&1
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\TailStudio" /f >nul 2>&1
if exist "${desktopShortcutPath}" del /f /q "${desktopShortcutPath}"
if exist "${startMenuDir}" rmdir /s /q "${startMenuDir}"
start "" /b cmd /c "timeout /t 2 /nobreak >nul & rmdir /s /q "${targetDir}""
exit /b 0
`;
    await promises_1.default.writeFile(uninstallerPath, script, "utf-8");
    return uninstallerPath;
}
async function registerUninstallEntry(targetDir, exePath, uninstallerPath, estimatedSizeKb) {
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
async function registerStartupEntry(exePath) {
    const ps = `
New-Item -Path '${RUN_REG_KEY}' -Force | Out-Null;
Set-ItemProperty -Path '${RUN_REG_KEY}' -Name 'TailStudio' -Value '"${escapePsString(exePath)}"';
`.trim();
    await runPowerShell(ps);
}
async function runWindowsInstallation(options, emit) {
    const targetDir = path_1.default.resolve(options.targetDir);
    const payloadPath = resolvePayloadZipPath();
    try {
        emit({
            percent: 4,
            stage: "Preparing destination",
            logLine: `[INIT] Target directory: ${targetDir}`,
        });
        await promises_1.default.mkdir(targetDir, { recursive: true });
        if (!fs_1.default.existsSync(payloadPath)) {
            throw new Error(`Payload archive missing at ${payloadPath}. Run "npm run build:release" to bundle payload.zip.`);
        }
        emit({
            percent: 10,
            stage: "Reading payload archive",
            logLine: `[ARCHIVE] Loading ${path_1.default.basename(payloadPath)}...`,
        });
        const zip = new adm_zip_1.default(payloadPath);
        const entries = zip.getEntries();
        const totalEntries = Math.max(1, entries.length);
        let totalBytes = 0;
        for (let i = 0; i < entries.length; i++) {
            const entry = entries[i];
            const normalized = entry.entryName.replace(/^[/\\]+/, "");
            const outPath = path_1.default.resolve(targetDir, normalized);
            // Guard against Zip Slip path traversal
            if (outPath !== targetDir && !outPath.startsWith(`${targetDir}${path_1.default.sep}`)) {
                throw new Error(`Blocked unsafe archive entry: ${entry.entryName}`);
            }
            if (entry.isDirectory) {
                await promises_1.default.mkdir(outPath, { recursive: true });
            }
            else {
                await promises_1.default.mkdir(path_1.default.dirname(outPath), { recursive: true });
                const data = entry.getData();
                totalBytes += data.length;
                await promises_1.default.writeFile(outPath, data);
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
        const exePath = path_1.default.join(targetDir, "RA-Studio.exe");
        const appData = process.env.APPDATA || path_1.default.join(os_1.default.homedir(), "AppData", "Roaming");
        const startMenuDir = path_1.default.join(appData, "Microsoft", "Windows", "Start Menu", "Programs", "RA-Studio");
        const startMenuShortcut = path_1.default.join(startMenuDir, "R&A Studio.lnk");
        const desktopShortcut = path_1.default.join(os_1.default.homedir(), "Desktop", "R&A Studio.lnk");
        // Create Start Menu shortcut
        emit({
            percent: 82,
            stage: "Creating Start Menu entry",
            logLine: `[SHORTCUT] Creating Start Menu link -> ${startMenuShortcut}`,
        });
        await promises_1.default.mkdir(startMenuDir, { recursive: true });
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
    }
    catch (err) {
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
function launchInstalledStudio(executablePath) {
    if (!fs_1.default.existsSync(executablePath))
        return;
    const child = (0, child_process_1.spawn)(executablePath, [], {
        cwd: path_1.default.dirname(executablePath),
        detached: true,
        stdio: "ignore",
    });
    child.unref();
}
