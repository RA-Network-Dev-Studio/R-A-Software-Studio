"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.checkTailscaleStatus = checkTailscaleStatus;
const child_process_1 = require("child_process");
const fs_1 = __importDefault(require("fs"));
const util_1 = require("util");
const execFileAsync = (0, util_1.promisify)(child_process_1.execFile);
function findTailscaleBinary() {
    const candidates = [
        "C:\\Program Files\\Tailscale\\tailscale.exe",
        "C:\\Program Files (x86)\\Tailscale\\tailscale.exe",
    ];
    for (const p of candidates) {
        if (fs_1.default.existsSync(p))
            return p;
    }
    return null;
}
async function checkTailscaleStatus() {
    const detectedPath = findTailscaleBinary();
    const binary = detectedPath || "tailscale";
    try {
        const { stdout: verOut } = await execFileAsync(binary, ["version"], { timeout: 4000 });
        const version = verOut.split(/\r?\n/)[0]?.trim() || "installed";
        try {
            const { stdout: statusOut } = await execFileAsync(binary, ["status", "--json"], {
                timeout: 5000,
                maxBuffer: 2 * 1024 * 1024,
            });
            const parsed = JSON.parse(statusOut);
            const backendState = String(parsed.BackendState || "");
            const running = backendState === "Running";
            const ips = parsed.Self?.TailscaleIPs || [];
            const ipv4 = ips.find((ip) => /^(\d{1,3}\.){3}\d{1,3}$/.test(ip));
            const hostName = parsed.Self?.HostName || undefined;
            return {
                installed: true,
                running,
                version,
                tailscaleIp: ipv4,
                hostName,
                detail: running
                    ? `Connected to Tailnet (${ipv4 || "active"})`
                    : `Installed (${version}), daemon state: ${backendState || "Stopped"}`,
            };
        }
        catch {
            return {
                installed: true,
                running: false,
                version,
                detail: `Tailscale ${version} detected, but service is not signed in or running.`,
            };
        }
    }
    catch {
        return {
            installed: Boolean(detectedPath),
            running: false,
            detail: "Tailscale was not found on this machine. Install Tailscale for P2P mesh sync.",
        };
    }
}
