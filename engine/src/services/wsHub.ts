import http from "http";
import os from "os";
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

export class WsHub {
  private readonly port: number;
  private readonly discovery: TailscaleDiscovery;
  private readonly syncEngine: SyncEngine;
  private readonly snapshotService: SnapshotService;

  private httpServer: http.Server | null = null;
  private wss: WebSocketServer | null = null;

  private readonly uiClients = new Set<WebSocket>();
  private peerSocket: WebSocket | null = null;
  private connectedPeer: PeerInfo | null = null;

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

  public async start(): Promise<void> {
    const discoveryStartedAt = performance.now();
    const initialDiscovery = this.discovery.discover().then((result) => {
      const duration = Math.round(performance.now() - discoveryStartedAt);
      logger.info("WsHub", `Initial Tailscale check finished in ${duration} ms (${result.peers.length} online peers)`);
    });
    this.discovery.startBackgroundMonitoring();

    this.httpServer = http.createServer((_req, res) => {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          service: "ra-studio-engine",
          version: ENGINE_VERSION,
          port: this.port,
          status: "ok",
        })
      );
    });

    this.wss = new WebSocketServer({ server: this.httpServer });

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

  private handleIncomingConnection(socket: WebSocket, request: http.IncomingMessage): void {
    const parsedUrl = new URL(request.url ?? "/", `http://localhost:${this.port}`);
    const role = parsedUrl.searchParams.get("role") ?? "ui";

    if (role === "peer") {
      const remoteHost = parsedUrl.searchParams.get("host") || "remote-peer";
      const remoteDisplayName = parsedUrl.searchParams.get("displayName") || remoteHost;
      const remoteIp =
        parsedUrl.searchParams.get("ip") ||
        (request.socket.remoteAddress ?? "").replace(/^::ffff:/, "");

      logger.info("WsHub", `Accepted inbound P2P peer connection from ${remoteHost} (${remoteIp})`);
      this.attachPeerSocket(socket, {
        id: `peer-${remoteIp}`,
        hostName: remoteHost,
        displayName: remoteDisplayName,
        dnsName: remoteHost,
        tailscaleIp: remoteIp,
        os: "unknown",
        online: true,
        active: true,
      });
      return;
    }

    // Default role: local Studio UI (Main window or Tray Popover)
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

  private async handleUiMessage(sender: WebSocket, rawText: string): Promise<void> {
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
          await this.syncEngine.startWatching(msg.folderPath);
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
    const cleanIp = peerIp.trim();
    if (!cleanIp) return;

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

    socket.on("message", (raw) => {
      void this.handlePeerMessage(raw.toString());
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

  private async handlePeerMessage(rawText: string): Promise<void> {
    let msg: EngineMessage;
    try {
      msg = JSON.parse(rawText) as EngineMessage;
    } catch {
      logger.warn("WsHub", "Dropped malformed JSON frame from remote peer.");
      return;
    }

    if (msg.type === "FILE_SYNC_EVENT") {
      const applied = await this.syncEngine.applyRemoteChange(msg);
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
      msg.type === "CHAT_MESSAGE"
    ) {
      this.broadcastToUi(msg);
      return;
    }

    if (msg.type === "PING") {
      this.sendToPeer({ type: "PONG", timestamp: Date.now() });
    }
  }

  private handleLocalFileChange(payload: FileSyncPayload): void {
    const message: EngineMessage = {
      type: "FILE_SYNC_EVENT",
      ...payload,
      direction: "outbound",
    };

    this.sendToPeer(message);
    // Notify local UI (without sending heavy base64 payload to UI feed)
    this.broadcastToUi({
      ...message,
      contentBase64: undefined,
    });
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
