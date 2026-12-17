import http from "http";
import crypto from "crypto";
import os from "os";
import path from "path";
import fsp from "fs/promises";
import { URL } from "url";
import WebSocket, { WebSocketServer } from "ws";
import {
  DEFAULT_ENGINE_PORT,
  ENGINE_VERSION,
  EngineMessage,
  FileSyncPayload,
  PeerInfo,
} from "../types/protocol";
import { logger } from "../utils/logger";
import { SnapshotService } from "./snapshotService";
import { SyncEngine } from "./syncEngine";
import { TailscaleDiscovery } from "./tailscaleDiscovery";

type FileSyncMessage = Extract<EngineMessage, { type: "FILE_SYNC_EVENT" }>;

interface ScopedFileEvent {
  workspace: string;
  peerId: string;
  message: FileSyncMessage;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value);
}

function jsonWithinLimit(value: unknown, maxBytes: number): boolean {
  try {
    const serialized = JSON.stringify(value);
    return typeof serialized === "string" && Buffer.byteLength(serialized, "utf8") <= maxBytes;
  } catch {
    return false;
  }
}

function validWebRtcSignal(msg: Record<string, unknown>): boolean {
  switch (msg.signalType) {
    case "offer":
    case "answer": {
      const sdp = msg.sdp;
      return isRecord(sdp) && sdp.type === msg.signalType &&
        typeof sdp.sdp === "string" && sdp.sdp.length > 0 && sdp.sdp.length <= 65536 &&
        msg.candidate === undefined && jsonWithinLimit(sdp, 100000);
    }
    case "ice-candidate": {
      const candidate = msg.candidate;
      if (!isRecord(candidate) || typeof candidate.candidate !== "string" ||
          candidate.candidate.length > 8192 || msg.sdp !== undefined) return false;
      const optionalText = (key: string, max: number) =>
        candidate[key] === undefined || candidate[key] === null ||
        (typeof candidate[key] === "string" && (candidate[key] as string).length <= max);
      const lineIndex = candidate.sdpMLineIndex;
      return optionalText("sdpMid", 256) && optionalText("usernameFragment", 256) &&
        (lineIndex === undefined || lineIndex === null ||
          (typeof lineIndex === "number" && Number.isInteger(lineIndex) && lineIndex >= 0 && lineIndex <= 65535)) &&
        jsonWithinLimit(candidate, 10000);
    }
    case "hangup":
      return msg.sdp === undefined && msg.candidate === undefined;
    default:
      return false;
  }
}

export class WsHub {
  private readonly port: number;
  private readonly localUiToken: string;
  private readonly discovery: TailscaleDiscovery;
  private readonly syncEngine: SyncEngine;
  private readonly snapshotService: SnapshotService;

  private httpServer: http.Server | null = null;
  private wss: WebSocketServer | null = null;

  private readonly uiClients = new Set<WebSocket>();
  private readonly messageWindows = new WeakMap<WebSocket, { startedAt: number; count: number; bytes: number }>();
  private peerSocket: WebSocket | null = null;
  private connectedPeer: PeerInfo | null = null;
  private readonly outboxPath = path.join(os.homedir(), ".ra-studio-sync-outbox-v2.json");
  private readonly pendingFileEvents = new Map<string, ScopedFileEvent>();
  private readonly lastPeerByWorkspace = new Map<string, string>();
  private outboxLoad: Promise<void> | null = null;
  private outboxWriteQueue: Promise<void> = Promise.resolve();

  constructor(
    discovery: TailscaleDiscovery,
    syncEngine: SyncEngine,
    snapshotService: SnapshotService,
    port = DEFAULT_ENGINE_PORT
  ) {
    this.discovery = discovery;
    this.syncEngine = syncEngine;
    this.snapshotService = snapshotService;
    this.port = port;
    this.localUiToken = process.env.ENGINE_LOCAL_TOKEN ?? "";
    this.outboxLoad = this.loadOutbox();
    this.syncEngine.on("syncConflict", (conflict: { relativePath: string; localHash: string; remoteHash: string; originHost: string; detectedAt: number }) => {
      const event: EngineMessage = { type: "SYNC_CONFLICT_EVENT", ...conflict, timestamp: Date.now() };
      this.broadcastToUi(event);
      this.sendToPeer(event);
    });

    this.syncEngine.on("localChange", (payload: FileSyncPayload) => {
      this.handleLocalFileChange(payload);
    });

    this.discovery.on("peerOnline", (peer: PeerInfo) => {
      if (this.connectedPeer?.tailscaleIp === peer.tailscaleIp) return;
      this.broadcastToUi({
        type: "PEER_ONLINE_EVENT",
        peer,
        timestamp: Date.now(),
      });
    });

    this.discovery.on("peersUpdated", (result: { self: PeerInfo | null; peers: PeerInfo[] }) => {
      if (result.self?.hostName) this.syncEngine.setHostName(result.self.hostName);
      if (this.uiClients.size === 0) return;
      this.broadcastToUi({
        type: "PEER_LIST_RESPONSE",
        self: result.self,
        peers: result.peers,
        timestamp: Date.now(),
      });
    });
  }

  public getBoundPort(): number {
    const address = this.httpServer?.address();
    return address && typeof address === "object" ? address.port : this.port;
  }

  public async start(): Promise<void> {
    const discoveryStartedAt = performance.now();
    const initialDiscovery = this.discovery.discover().then((result) => {
      const duration = Math.round(performance.now() - discoveryStartedAt);
      logger.info("WsHub", `Initial Tailscale check finished in ${duration} ms (${result.peers.length} online peers)`);
    });
    this.discovery.startBackgroundMonitoring();

    this.httpServer = http.createServer((req, res) => {
      const remoteIp = this.normalizeIp(req.socket.remoteAddress ?? "");
      if (!this.isLoopbackAddress(remoteIp)) {
        res.writeHead(404);
        res.end();
        return;
      }
      res.writeHead(200, {
        "Content-Type": "application/json",
        "Cache-Control": "no-store",
        "X-Content-Type-Options": "nosniff",
      });
      res.end(
        JSON.stringify({
          service: "ra-studio-engine",
          version: ENGINE_VERSION,
          port: this.port,
          status: "ok",
        })
      );
    });

    this.wss = new WebSocketServer({
      server: this.httpServer,
      maxPayload: 21 * 1024 * 1024,
      perMessageDeflate: false,
    });

    this.wss.on("connection", (socket, request) => {
      const parameters = new URLSearchParams((request.url ?? "").split("?", 2)[1]);
      if (parameters.get("role") !== "peer") {
        this.handleIncomingConnection(socket, request);
        return;
      }

      // The local UI can open immediately. Peer admission still uses the initial Tailscale results.
      socket.pause();
      const onError = (error: Error) => logger.debug("WsHub", "Peer disconnected before discovery completed", error);
      socket.on("error", onError);
      void initialDiscovery.then(() => {
        socket.off("error", onError);
        if (socket.readyState !== WebSocket.OPEN) return;
        this.handleIncomingConnection(socket, request);
        socket.resume();
      });
    });

    await new Promise<void>((resolve, reject) => {
      this.httpServer?.once("error", reject);
      this.httpServer?.listen(this.port, "0.0.0.0", () => {
        logger.info("WsHub", `WebSocket hub listening on ws://0.0.0.0:${this.port}`);
        resolve();
      });
    });
  }

  public async stop(): Promise<void> {
    this.discovery.stopBackgroundMonitoring();
    this.disconnectPeer("Engine shutting down");

    for (const client of this.uiClients) {
      client.close(1001, "Engine shutting down");
    }
    this.uiClients.clear();

    const wss = this.wss;
    if (wss) {
      const forceClose = setTimeout(() => {
        for (const client of wss.clients) client.terminate();
      }, 750);
      try {
        await new Promise<void>((resolve) => wss.close(() => resolve()));
      } finally {
        clearTimeout(forceClose);
      }
    }

    await new Promise<void>((resolve) => {
      if (!this.httpServer) return resolve();
      this.httpServer.close(() => resolve());
    });

    logger.info("WsHub", "WebSocket hub stopped cleanly.");
  }

  private normalizeIp(value: string): string {
    return value.replace(/^::ffff:/, "").replace(/^\[|\]$/g, "").trim();
  }

  private isLoopbackAddress(value: string): boolean {
    const ip = this.normalizeIp(value);
    return ip === "127.0.0.1" || ip === "::1";
  }

  private isValidLocalUiToken(candidate: string | null): boolean {
    if (!this.localUiToken || !candidate) return false;
    const expected = Buffer.from(this.localUiToken, "utf8");
    const supplied = Buffer.from(candidate, "utf8");
    return expected.length === supplied.length && crypto.timingSafeEqual(expected, supplied);
  }

  private isKnownTailnetPeer(value: string): PeerInfo | undefined {
    const ip = this.normalizeIp(value);
    return this.discovery.getCachedPeers().find(
      (peer) => peer.online && peer.tailscaleIp === ip
    );
  }

  private rejectSocket(socket: WebSocket, reason: string): void {
    logger.warn("WsHub", `Rejected WebSocket connection: ${reason}`);
    socket.close(1008, "Connection not authorized");
  }

  private handleIncomingConnection(socket: WebSocket, request: http.IncomingMessage): void {
    const parsedUrl = new URL(request.url ?? "/", `http://localhost:${this.port}`);
    const role = parsedUrl.searchParams.get("role");
    const remoteIp = this.normalizeIp(request.socket.remoteAddress ?? "");

    if (role === "peer") {
      const knownPeer = this.isKnownTailnetPeer(remoteIp);
      const claimedIp = this.normalizeIp(parsedUrl.searchParams.get("ip") ?? "");
      if (!knownPeer || (claimedIp && claimedIp !== remoteIp)) {
        this.rejectSocket(socket, `peer source is not an online Tailscale node (${remoteIp})`);
        return;
      }

      const remoteHost = knownPeer.hostName || "remote-peer";
      const remoteDisplayName = parsedUrl.searchParams.get("displayName") || remoteHost;
      logger.info("WsHub", `Accepted Tailscale peer connection from ${remoteHost} (${remoteIp})`);
      this.attachPeerSocket(socket, {
        ...knownPeer,
        displayName: remoteDisplayName,
        online: true,
        active: true,
      });
      return;
    }

    // Renderer connections are local-only; never expose the privileged UI channel to LAN/tailnet.
    if (
      role !== "ui" ||
      !this.isLoopbackAddress(remoteIp)
    ) {
      this.rejectSocket(socket, `non-local or invalid UI connection from ${remoteIp}`);
      return;
    }

    // Authenticate the first WebSocket frame instead of placing the secret in
    // the URL, where reverse-proxy/access logs and diagnostics may retain it.
    const authTimeout = setTimeout(() => {
      this.rejectSocket(socket, "UI authentication timed out");
    }, 5000);
    socket.once("message", (raw) => {
      clearTimeout(authTimeout);
      const authBytes = Array.isArray(raw)
        ? raw.reduce((total, chunk) => total + chunk.byteLength, 0)
        : raw.byteLength;
      if (authBytes > 1024) {
        this.rejectSocket(socket, "oversized UI authentication frame");
        return;
      }
      let auth: { type?: unknown; token?: unknown };
      try {
        auth = JSON.parse(raw.toString()) as { type?: unknown; token?: unknown };
      } catch {
        this.rejectSocket(socket, "malformed UI authentication frame");
        return;
      }
      if (
        auth.type !== "UI_AUTH" ||
        typeof auth.token !== "string" ||
        !this.isValidLocalUiToken(auth.token)
      ) {
        this.rejectSocket(socket, "invalid UI authentication");
        return;
      }

      this.attachAuthenticatedUiClient(socket);
    });
  }

  private attachAuthenticatedUiClient(socket: WebSocket): void {
    this.uiClients.add(socket);
    logger.info("WsHub", `Local UI connected (active UI clients: ${this.uiClients.size})`);

    this.sendJson(socket, {
      type: "ENGINE_HELLO",
      version: ENGINE_VERSION,
      port: this.port,
      self: this.discovery.getSelf(),
      watchedFolder: this.syncEngine.getWatchedFolder(),
      connectedPeer: this.connectedPeer,
      pollIntervalMs: this.discovery.getPollIntervalMs(),
      timestamp: Date.now(),
    });

    socket.on("message", (raw) => {
      void this.handleUiMessage(socket, raw.toString());
    });

    socket.on("close", () => {
      this.uiClients.delete(socket);
      logger.info("WsHub", `Local UI disconnected (active UI clients: ${this.uiClients.size})`);
    });

    socket.on("error", (err) => {
      logger.warn("WsHub", "UI socket error", err.message);
    });
  }

  private consumeMessageBudget(socket: WebSocket, byteLength: number): boolean {
    const now = Date.now();
    let windowState = this.messageWindows.get(socket);
    if (!windowState || now - windowState.startedAt >= 1000) {
      windowState = { startedAt: now, count: 0, bytes: 0 };
      this.messageWindows.set(socket, windowState);
    }
    windowState.count += 1;
    windowState.bytes += byteLength;
    if (windowState.count > 120 || windowState.bytes > 64 * 1024 * 1024) {
      logger.warn("WsHub", "WebSocket message or byte rate limit exceeded.");
      socket.close(1008, "Message rate limit exceeded");
      return false;
    }
    return true;
  }

  private isAllowedMessage(socket: WebSocket, value: unknown): value is EngineMessage {
    if (!value || typeof value !== "object" || Array.isArray(value)) return false;
    const msg = value as Record<string, unknown>;
    if (typeof msg.type !== "string" || typeof msg.timestamp !== "number" || !Number.isFinite(msg.timestamp)) return false;
    const bounded = (field: unknown, max: number) => typeof field === "string" && field.length <= max;
    switch (msg.type) {
      case "SYNC_ACK":
        return bounded(msg.syncId, 128);
      case "SYNC_READY":
        return true;
      case "SYNC_CONFLICT_EVENT":
        return bounded(msg.relativePath, 4096) && bounded(msg.localHash, 64) && bounded(msg.remoteHash, 64) && bounded(msg.originHost, 255) && typeof msg.detectedAt === "number";
      case "PING":
      case "PONG":
      case "PEER_LIST_REQUEST":
      case "DISCONNECT_PEER":
      case "UNWATCH_FOLDER":
      case "SNAPSHOT_CREATE":
        return true;
      case "ENGINE_CONFIG":
        return msg.pollIntervalMs === undefined || (typeof msg.pollIntervalMs === "number" && Number.isFinite(msg.pollIntervalMs) && msg.pollIntervalMs >= 5000 && msg.pollIntervalMs <= 60000);
      case "CONNECT_PEER":
        return bounded(msg.peerIp, 64) && (msg.peerHostName === undefined || bounded(msg.peerHostName, 255)) && (msg.localDisplayName === undefined || bounded(msg.localDisplayName, 80));
      case "WATCH_FOLDER": {
        const folderPath = msg.folderPath;
        return typeof folderPath === "string" && folderPath.length > 0 && folderPath.length <= 4096;
      }
      case "FILE_SYNC_EVENT":
        return ["add", "change", "unlink", "addDir", "unlinkDir"].includes(String(msg.action)) &&
          bounded(msg.relativePath, 4096) && bounded(msg.originHost, 255) &&
          (msg.contentBase64 === undefined || bounded(msg.contentBase64, 20 * 1024 * 1024)) &&
          (msg.hash === undefined || /^[a-f0-9]{64}$/i.test(String(msg.hash)));
      case "VAULT_SYNC":
        return ["upsert", "delete"].includes(String(msg.action)) &&
          (msg.senderHost === undefined || bounded(msg.senderHost, 255)) &&
          (msg.snippetId === undefined || bounded(msg.snippetId, 128)) &&
          (msg.snippet === undefined || (typeof msg.snippet === "object" && msg.snippet !== null && bounded((msg.snippet as Record<string, unknown>).id, 128) && JSON.stringify(msg.snippet).length <= 100000));
      case "CHAT_MESSAGE":
        return bounded(msg.id, 128) && bounded(msg.sender, 80) && bounded(msg.text, 10000) &&
          (msg.codeSnippet === undefined || bounded(msg.codeSnippet, 20000)) &&
          (msg.language === undefined || bounded(msg.language, 64));
      case "WEBRTC_SIGNAL":
        return validWebRtcSignal(msg) &&
          ["voice", "screen"].includes(String(msg.mediaKind)) &&
          (msg.cameraSupported === undefined || (msg.mediaKind === "voice" && typeof msg.cameraSupported === "boolean")) &&
          (msg.cameraId === undefined || (msg.mediaKind === "voice" && typeof msg.cameraId === "string" &&
            /^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i.test(msg.cameraId))) &&
          (msg.senderHost === undefined || bounded(msg.senderHost, 255));
      case "BOARD_SYNC":
        return ["upsert", "delete", "full-sync"].includes(String(msg.action)) &&
          (msg.senderHost === undefined || bounded(msg.senderHost, 255)) &&
          (msg.cardId === undefined || bounded(msg.cardId, 128)) &&
          (msg.card === undefined || (typeof msg.card === "object" && JSON.stringify(msg.card).length <= 50000)) &&
          (msg.cards === undefined || (Array.isArray(msg.cards) && msg.cards.length <= 200 && JSON.stringify(msg.cards).length <= 2_000_000));
      default:
        return false;
    }
  }

  private async handleUiMessage(sender: WebSocket, rawText: string): Promise<void> {
    if (!this.consumeMessageBudget(sender, Buffer.byteLength(rawText, "utf8"))) return;
    let msg: EngineMessage;
    try {
      msg = JSON.parse(rawText) as EngineMessage;
    } catch {
      this.sendJson(sender, {
        type: "ENGINE_ERROR",
        message: "Malformed JSON payload received from UI.",
        timestamp: Date.now(),
      });
      return;
    }

    let allowed = false;
    try {
      allowed = this.isAllowedMessage(sender, msg);
    } catch {
      allowed = false;
    }
    if (!allowed) {
      this.sendJson(sender, { type: "ENGINE_ERROR", message: "Invalid or rate-limited message.", timestamp: Date.now() });
      return;
    }

    switch (msg.type) {
      case "ENGINE_CONFIG": {
        if (typeof msg.pollIntervalMs === "number") {
          this.discovery.setPollInterval(msg.pollIntervalMs);
        }
        break;
      }

      case "PING": {
        this.sendJson(sender, { type: "PONG", timestamp: Date.now() });
        break;
      }

      case "PEER_LIST_REQUEST": {
        const result = await this.discovery.discover();
        if (result.self?.hostName) {
          this.syncEngine.setHostName(result.self.hostName);
        }
        this.broadcastToUi({
          type: "PEER_LIST_RESPONSE",
          self: result.self,
          peers: result.peers,
          error: result.error,
          timestamp: Date.now(),
        });
        break;
      }

      case "CONNECT_PEER": {
        this.connectToPeer(msg.peerIp, msg.peerHostName, msg.localDisplayName);
        break;
      }

      case "DISCONNECT_PEER": {
        this.disconnectPeer("Disconnected by user");
        break;
      }

      case "WATCH_FOLDER": {
        try {
          await this.outboxLoad;
          await this.syncEngine.startWatching(msg.folderPath);
          this.resumeWorkspaceOutbox();
          this.broadcastToUi({
            type: "WATCH_STATUS",
            active: true,
            folderPath: this.syncEngine.getWatchedFolder(),
            timestamp: Date.now(),
          });
        } catch (err) {
          this.broadcastToUi({
            type: "WATCH_STATUS",
            active: false,
            folderPath: null,
            error: err instanceof Error ? err.message : "Failed to watch folder",
            timestamp: Date.now(),
          });
        }
        break;
      }

      case "UNWATCH_FOLDER": {
        await this.syncEngine.stopWatching();
        this.broadcastToUi({
          type: "WATCH_STATUS",
          active: false,
          folderPath: null,
          timestamp: Date.now(),
        });
        break;
      }

      case "SNAPSHOT_CREATE": {
        const folder = this.syncEngine.getWatchedFolder();
        if (!folder) {
          this.broadcastToUi({
            type: "SNAPSHOT_RESULT",
            success: false,
            error: "No repository folder is currently selected for sync.",
            timestamp: Date.now(),
          });
          return;
        }
        const output = await this.snapshotService.createSnapshot(folder);
        this.broadcastToUi({
          type: "SNAPSHOT_RESULT",
          ...output,
          timestamp: Date.now(),
        });
        break;
      }

      case "WEBRTC_SIGNAL":
      case "BOARD_SYNC":
      case "VAULT_SYNC":
      case "CHAT_MESSAGE": {
        // Relay to connected remote peer
        this.sendToPeer(msg);
        // Mirror to other local UI windows (e.g. main <-> tray)
        this.broadcastToUi(msg, sender);
        break;
      }

      default:
        logger.debug("WsHub", `Unhandled UI message type: ${msg.type}`);
    }
  }

  private connectToPeer(peerIp: string, peerHostName?: string, localDisplayName?: string): void {
    const cleanIp = this.normalizeIp(peerIp);
    if (!cleanIp || !this.isKnownTailnetPeer(cleanIp)) {
      this.broadcastToUi({
        type: "PEER_STATUS",
        status: "error",
        peer: null,
        reason: "The selected device is not an online member of this Tailscale network.",
        timestamp: Date.now(),
      });
      return;
    }

    this.disconnectPeer("Switching peer connection");

    const self = this.discovery.getSelf();
    const selfHost = encodeURIComponent(self?.hostName || os.hostname());
    const selfIp = encodeURIComponent(self?.tailscaleIp || "");
    const encodedName = encodeURIComponent(localDisplayName || self?.hostName || os.hostname());
    const targetUrl = `ws://${cleanIp}:${this.port}?role=peer&host=${selfHost}&displayName=${encodedName}&ip=${selfIp}`;

    const knownPeer = this.discovery.getCachedPeers().find((p) => p.tailscaleIp === cleanIp);
    const peerInfo: PeerInfo = knownPeer ?? {
      id: `peer-${cleanIp}`,
      hostName: peerHostName || cleanIp,
      dnsName: peerHostName || cleanIp,
      tailscaleIp: cleanIp,
      os: "unknown",
      online: true,
      active: true,
    };

    this.broadcastToUi({
      type: "PEER_STATUS",
      status: "connecting",
      peer: peerInfo,
      timestamp: Date.now(),
    });

    logger.info("WsHub", `Connecting outbound P2P socket to ${targetUrl}`);
    const outboundSocket = new WebSocket(targetUrl, { handshakeTimeout: 6000 });

    outboundSocket.on("open", () => {
      logger.info("WsHub", `Outbound P2P connection established with ${peerInfo.hostName} (${cleanIp})`);
      this.attachPeerSocket(outboundSocket, peerInfo);
    });

    outboundSocket.on("error", (err) => {
      logger.warn("WsHub", `Outbound P2P error (${cleanIp}): ${err.message}`);
      if (this.peerSocket === outboundSocket || !this.peerSocket) {
        this.connectedPeer = null;
        this.peerSocket = null;
        this.broadcastToUi({
          type: "PEER_STATUS",
          status: "error",
          peer: null,
          reason: err.message,
          timestamp: Date.now(),
        });
      }
    });
  }

  private attachPeerSocket(socket: WebSocket, peer: PeerInfo): void {
    if (this.peerSocket && this.peerSocket !== socket) {
      this.peerSocket.removeAllListeners("message");
      this.peerSocket.close(1000, "Replaced by newer peer session");
    }

    this.peerSocket = socket;
    this.connectedPeer = peer;

    this.broadcastToUi({
      type: "PEER_STATUS",
      status: "connected",
      peer,
      timestamp: Date.now(),
    });

    this.resumeWorkspaceOutbox();

    socket.on("message", (raw) => {
      void this.handlePeerMessage(raw.toString(), socket);
    });

    socket.on("close", (_code, reasonBuf) => {
      const reason = reasonBuf.toString() || "Peer closed connection";
      if (this.peerSocket === socket) {
        this.peerSocket = null;
        this.connectedPeer = null;
        logger.info("WsHub", `Peer disconnected (${peer.hostName}): ${reason}`);
        this.broadcastToUi({
          type: "PEER_STATUS",
          status: "disconnected",
          peer: null,
          reason,
          timestamp: Date.now(),
        });
      }
    });

    socket.on("error", (err) => {
      logger.warn("WsHub", `Peer socket error (${peer.hostName}): ${err.message}`);
    });
  }

  private disconnectPeer(reason: string): void {
    if (this.peerSocket) {
      const sock = this.peerSocket;
      this.peerSocket = null;
      this.connectedPeer = null;
      sock.removeAllListeners("message");
      if (sock.readyState === WebSocket.OPEN || sock.readyState === WebSocket.CONNECTING) {
        sock.close(1000, reason);
      }
      this.broadcastToUi({
        type: "PEER_STATUS",
        status: "disconnected",
        peer: null,
        reason,
        timestamp: Date.now(),
      });
    }
  }

  private async handlePeerMessage(rawText: string, sender: WebSocket): Promise<void> {
    if (!this.consumeMessageBudget(sender, Buffer.byteLength(rawText, "utf8"))) return;
    let msg: EngineMessage;
    try {
      msg = JSON.parse(rawText) as EngineMessage;
    } catch {
      logger.warn("WsHub", "Dropped malformed JSON frame from remote peer.");
      return;
    }

    let allowed = false;
    try {
      allowed = this.isAllowedMessage(sender, msg);
    } catch {
      allowed = false;
    }
    if (!allowed) {
      logger.warn("WsHub", "Dropped invalid or rate-limited message from remote peer.");
      return;
    }

    if (msg.type === "SYNC_READY") {
      await this.replayOutbox(sender);
      return;
    }

    if (msg.type === "SYNC_ACK") {
      const pending = this.pendingFileEvents.get(msg.syncId);
      if (!pending || !this.matchesActiveWorkspace(pending, sender)) return;
      this.syncEngine.acknowledgeLocalChange(pending.message);
      this.pendingFileEvents.delete(msg.syncId);
      await this.persistOutbox();
      return;
    }

    if (msg.type === "FILE_SYNC_EVENT") {
      const applied = await this.syncEngine.applyRemoteChange(msg);
      if (applied && msg.syncId) this.sendJson(sender, { type: "SYNC_ACK", syncId: msg.syncId, timestamp: Date.now() });
      if (applied) {
        this.broadcastToUi({
          ...msg,
          direction: "inbound",
        });
      }
      return;
    }

    if (
      msg.type === "WEBRTC_SIGNAL" ||
      msg.type === "BOARD_SYNC" ||
      msg.type === "VAULT_SYNC" ||
      msg.type === "CHAT_MESSAGE" ||
      msg.type === "SYNC_CONFLICT_EVENT"
    ) {
      this.broadcastToUi(msg);
      return;
    }

    if (msg.type === "PING") {
      this.sendToPeer({ type: "PONG", timestamp: Date.now() });
    }
  }

  private handleLocalFileChange(payload: FileSyncPayload): void {
    const message: FileSyncMessage = {
      type: "FILE_SYNC_EVENT",
      ...payload,
      syncId: crypto.randomUUID(),
      direction: "outbound",
    };

    const workspace = this.syncEngine.getWatchedFolder();
    const peerId = workspace ? this.lastPeerByWorkspace.get(workspace) : undefined;
    if (workspace && peerId && message.syncId) {
      const entry = { workspace, peerId, message };
      this.pendingFileEvents.set(message.syncId, entry);
      void this.persistOutbox().then(() => {
        const socket = this.peerSocket;
        if (socket && this.matchesActiveWorkspace(entry, socket)) this.sendJson(socket, message);
      });
    }
    // Notify local UI (without sending heavy base64 payload to UI feed)
    this.broadcastToUi({
      ...message,
      contentBase64: undefined,
    });
  }

  private async loadOutbox(): Promise<void> {
    try {
      const raw = await fsp.readFile(this.outboxPath, "utf-8");
      const parsed: unknown = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object") return;
      const state = parsed as { workspaces?: unknown; events?: unknown };
      if (Array.isArray(state.workspaces)) {
        for (const binding of state.workspaces) {
          if (!Array.isArray(binding)) continue;
          const [workspace, peerId] = binding;
          if (typeof workspace === "string" && path.isAbsolute(workspace) && typeof peerId === "string" && peerId &&
              !this.lastPeerByWorkspace.has(workspace)) this.lastPeerByWorkspace.set(workspace, peerId);
        }
      }
      if (!Array.isArray(state.events)) return;
      for (const item of state.events) {
        if (!item || typeof item !== "object") continue;
        const entry = item as Partial<ScopedFileEvent>;
        if (typeof entry.workspace !== "string" || !path.isAbsolute(entry.workspace) ||
            typeof entry.peerId !== "string" || !entry.peerId ||
            entry.message?.type !== "FILE_SYNC_EVENT" || typeof entry.message.syncId !== "string") continue;
        const { workspace, peerId, message } = entry as ScopedFileEvent;
        this.pendingFileEvents.set(entry.message.syncId, { workspace, peerId, message });
      }
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") logger.warn("WsHub", "Could not load sync outbox", error);
    }
  }

  private async persistOutbox(): Promise<void> {
    await this.outboxLoad;
    this.outboxWriteQueue = this.outboxWriteQueue.then(async () => {
      const temp = this.outboxPath + "." + crypto.randomBytes(6).toString("hex") + ".tmp";
      try {
        await fsp.mkdir(path.dirname(this.outboxPath), { recursive: true });
        const data = { workspaces: [...this.lastPeerByWorkspace], events: [...this.pendingFileEvents.values()] };
        await fsp.writeFile(temp, JSON.stringify(data), { mode: 0o600, flag: "wx" });
        await fsp.rename(temp, this.outboxPath);
      } catch (error) {
        await fsp.rm(temp, { force: true }).catch(() => undefined);
        logger.error("WsHub", "Could not persist sync outbox", error);
      }
    });
    await this.outboxWriteQueue;
  }

  private matchesActiveWorkspace(entry: ScopedFileEvent, socket: WebSocket): boolean {
    return socket === this.peerSocket && socket.readyState === WebSocket.OPEN &&
      entry.peerId === this.connectedPeer?.id && entry.workspace === this.syncEngine.getWatchedFolder();
  }

  private resumeWorkspaceOutbox(): void {
    const workspace = this.syncEngine.getWatchedFolder();
    const peerId = this.connectedPeer?.id;
    const socket = this.peerSocket;
    if (!workspace || !peerId || !socket) return;
    if (this.lastPeerByWorkspace.get(workspace) !== peerId) {
      this.lastPeerByWorkspace.set(workspace, peerId);
      void this.persistOutbox();
    }
    this.sendJson(socket, { type: "SYNC_READY", timestamp: Date.now() });
    void this.replayOutbox(socket);
  }

  private async replayOutbox(socket: WebSocket): Promise<void> {
    await this.outboxLoad;
    await this.outboxWriteQueue;
    for (const entry of this.pendingFileEvents.values()) {
      if (this.matchesActiveWorkspace(entry, socket)) this.sendJson(socket, entry.message);
    }
  }

  private sendToPeer(message: EngineMessage): void {
    if (this.peerSocket && this.peerSocket.readyState === WebSocket.OPEN) {
      this.sendJson(this.peerSocket, message);
    }
  }

  private broadcastToUi(message: EngineMessage, exclude?: WebSocket): void {
    const serialized = JSON.stringify(message);
    for (const client of this.uiClients) {
      if (client !== exclude && client.readyState === WebSocket.OPEN) {
        client.send(serialized);
      }
    }
  }

  private sendJson(socket: WebSocket, message: EngineMessage): void {
    if (socket.readyState === WebSocket.OPEN) {
      socket.send(JSON.stringify(message));
    }
  }
}
