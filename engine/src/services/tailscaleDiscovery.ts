import { execFile } from "child_process";
import { EventEmitter } from "events";
import fs from "fs";
import os from "os";
import { promisify } from "util";
import { PeerInfo } from "../types/protocol";
import { logger } from "../utils/logger";

const execFileAsync = promisify(execFile);

interface TailscaleNodeRaw {
  ID?: string;
  HostName?: string;
  DNSName?: string;
  OS?: string;
  TailscaleIPs?: string[];
  Online?: boolean;
  Active?: boolean;
  LastSeen?: string;
}

interface TailscaleStatusJson {
  BackendState?: string;
  Self?: TailscaleNodeRaw;
  Peer?: Record<string, TailscaleNodeRaw>;
}

export interface DiscoveryResult {
  self: PeerInfo | null;
  peers: PeerInfo[];
  error?: string;
}

const IPV4_REGEX = /^(\d{1,3}\.){3}\d{1,3}$/;
const MIN_POLL_MS = 5000;
const MAX_POLL_MS = 60000;

const IGNORED_STUB_HOSTNAMES = new Set([
  "device-of-shared-to-user",
  "unknown-node",
  "localhost",
  "",
]);

function resolveTailscaleBinary(): string {
  if (process.env.TAILSCALE_BIN) return process.env.TAILSCALE_BIN;

  const platform = os.platform();
  const candidates: string[] = [];

  if (platform === "win32") {
    candidates.push(
      "C:\\Program Files\\Tailscale\\tailscale.exe",
      "C:\\Program Files (x86)\\Tailscale\\tailscale.exe"
    );
  } else if (platform === "darwin") {
    candidates.push(
      "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
      "/usr/local/bin/tailscale",
      "/opt/homebrew/bin/tailscale"
    );
  } else {
    candidates.push("/usr/bin/tailscale", "/usr/local/bin/tailscale");
  }

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }

  return "tailscale";
}

function extractIPv4(ips?: string[]): string {
  if (!Array.isArray(ips) || ips.length === 0) return "";
  return ips.find((ip) => IPV4_REGEX.test(ip)) ?? "";
}

function mapRawNode(key: string, raw: TailscaleNodeRaw): PeerInfo {
  const cleanDns = (raw.DNSName ?? "").replace(/\.$/, "");
  const hostName = (raw.HostName || cleanDns.split(".")[0] || "").trim();
  return {
    id: raw.ID ?? key,
    hostName,
    dnsName: cleanDns,
    tailscaleIp: extractIPv4(raw.TailscaleIPs),
    os: (raw.OS ?? "").trim() || "unknown",
    online: Boolean(raw.Online),
    active: Boolean(raw.Active),
    lastSeen: raw.LastSeen,
  };
}

function isRealPeer(peer: PeerInfo, selfIp?: string): boolean {
  if (!peer.tailscaleIp) return false;
  if (selfIp && peer.tailscaleIp === selfIp) return false;
  const normalizedHost = peer.hostName.toLowerCase();
  if (IGNORED_STUB_HOSTNAMES.has(normalizedHost)) return false;
  if (normalizedHost.startsWith("device-of-shared")) return false;
  return true;
}

function deduplicatePeers(rawPeers: PeerInfo[]): PeerInfo[] {
  const byIp = new Map<string, PeerInfo>();
  const byHost = new Map<string, PeerInfo>();

  for (const peer of rawPeers) {
    const ipKey = peer.tailscaleIp;
    const hostKey = peer.hostName.toLowerCase();

    const existingByIp = byIp.get(ipKey);
    if (existingByIp) {
      if (!existingByIp.online && peer.online) {
        byIp.set(ipKey, peer);
        byHost.set(hostKey, peer);
      }
      continue;
    }

    const existingByHost = byHost.get(hostKey);
    if (existingByHost) {
      if (!existingByHost.online && peer.online) {
        byIp.delete(existingByHost.tailscaleIp);
        byIp.set(ipKey, peer);
        byHost.set(hostKey, peer);
      }
      continue;
    }

    byIp.set(ipKey, peer);
    byHost.set(hostKey, peer);
  }

  return Array.from(byIp.values()).sort((a, b) => a.hostName.localeCompare(b.hostName));
}

export class TailscaleDiscovery extends EventEmitter {
  private readonly binaryPath: string;
  private cachedSelf: PeerInfo | null = null;
  private cachedPeers: PeerInfo[] = [];
  private previousOnlineMap = new Map<string, boolean>();
  private hasBaseline = false;

  private pollTimer: NodeJS.Timeout | null = null;
  private pollIntervalMs = 10000;
  private inFlight: Promise<DiscoveryResult> | null = null;

  constructor() {
    super();
    this.binaryPath = resolveTailscaleBinary();
  }

  public getSelf(): PeerInfo | null {
    return this.cachedSelf;
  }

  public getCachedPeers(): PeerInfo[] {
    return this.cachedPeers;
  }

  public getPollIntervalMs(): number {
    return this.pollIntervalMs;
  }

  public startBackgroundMonitoring(intervalMs = 10000): void {
    this.setPollInterval(intervalMs);
  }

  public setPollInterval(intervalMs: number): void {
    const clamped = Math.max(MIN_POLL_MS, Math.min(MAX_POLL_MS, Math.round(intervalMs)));
    this.pollIntervalMs = clamped;
    this.stopBackgroundMonitoring();

    this.pollTimer = setInterval(() => {
      void this.discover();
    }, this.pollIntervalMs);
    this.pollTimer.unref?.();

    logger.info("TailscaleDiscovery", `Background peer monitor active (every ${this.pollIntervalMs}ms)`);
  }

  public stopBackgroundMonitoring(): void {
    if (this.pollTimer) {
      clearInterval(this.pollTimer);
      this.pollTimer = null;
    }
  }

  public discover(): Promise<DiscoveryResult> {
    this.inFlight ??= this.scan().finally(() => { this.inFlight = null; });
    return this.inFlight;
  }

  private async scan(): Promise<DiscoveryResult> {

    try {
      const { stdout } = await execFileAsync(this.binaryPath, ["status", "--json"], {
        timeout: 5500,
        windowsHide: true,
        maxBuffer: 4 * 1024 * 1024,
      });

      const parsed = JSON.parse(stdout) as TailscaleStatusJson;
      const self = parsed.Self ? mapRawNode("self", parsed.Self) : null;

      const peerEntries = parsed.Peer ? Object.entries(parsed.Peer) : [];
      const realPeers = peerEntries
        .map(([key, raw]) => mapRawNode(key, raw))
        .filter((peer) => isRealPeer(peer, self?.tailscaleIp));

      // Keep only real, online, deduplicated devices from the Tailnet
      const onlinePeers = deduplicatePeers(realPeers.filter((peer) => peer.online));

      for (const peer of onlinePeers) {
        const wasOnline = this.previousOnlineMap.get(peer.tailscaleIp) ?? false;
        if (!wasOnline && this.hasBaseline) {
          logger.info("TailscaleDiscovery", `Peer came online: ${peer.hostName} (${peer.tailscaleIp})`);
          this.emit("peerOnline", peer);
        }
      }

      this.previousOnlineMap.clear();
      for (const peer of onlinePeers) {
        this.previousOnlineMap.set(peer.tailscaleIp, true);
      }

      this.hasBaseline = true;
      this.cachedSelf = self;
      this.cachedPeers = onlinePeers;

      this.emit("peersUpdated", { self, peers: onlinePeers });
      return { self, peers: onlinePeers };
    } catch (err) {
      const errorMessage =
        err instanceof Error ? err.message : "Failed to execute tailscale status --json";
      logger.debug("TailscaleDiscovery", `Discovery failed: ${errorMessage}`);
      return {
        self: this.cachedSelf,
        peers: this.cachedPeers,
        error: errorMessage,
      };
    }
  }
}
