import { execFile } from "child_process";
import fs from "fs";
import { promisify } from "util";

const execFileAsync = promisify(execFile);

export interface TailscalePreflightResult {
  installed: boolean;
  running: boolean;
  version?: string;
  tailscaleIp?: string;
  hostName?: string;
  detail: string;
}

function findTailscaleBinary(): string | null {
  const candidates = [
    "C:\\Program Files\\Tailscale\\tailscale.exe",
    "C:\\Program Files (x86)\\Tailscale\\tailscale.exe",
  ];
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  return null;
}

export async function checkTailscaleStatus(): Promise<TailscalePreflightResult> {
  const detectedPath = findTailscaleBinary();
  const binary = detectedPath || "tailscale";

  try {
    const { stdout: verOut } = await execFileAsync(binary, ["version"], { timeout: 4000, windowsHide: true });
    const version = verOut.split(/\r?\n/)[0]?.trim() || "installed";

    try {
      const { stdout: statusOut } = await execFileAsync(binary, ["status", "--json"], {
        timeout: 5000,
        windowsHide: true,
        maxBuffer: 2 * 1024 * 1024,
      });
      const parsed = JSON.parse(statusOut);
      const backendState = String(parsed.BackendState || "");
      const running = backendState === "Running";
      const ips: string[] = parsed.Self?.TailscaleIPs || [];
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
    } catch {
      return {
        installed: true,
        running: false,
        version,
        detail: `Tailscale ${version} detected, but service is not signed in or running.`,
      };
    }
  } catch {
    return {
      installed: Boolean(detectedPath),
      running: false,
      detail: "Tailscale was not found on this machine. Install Tailscale for P2P mesh sync.",
    };
  }
}
