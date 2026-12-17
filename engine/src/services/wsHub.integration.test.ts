import { afterEach, describe, it } from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "events";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import WebSocket from "ws";
import { WsHub } from "./wsHub";
import { SyncEngine } from "./syncEngine";
import { SnapshotService } from "./snapshotService";
import { TailscaleDiscovery } from "./tailscaleDiscovery";
import { PeerInfo } from "../types/protocol";
import { hashBuffer } from "../utils/hash";

class FakeDiscovery extends EventEmitter {
  constructor(private readonly peers: PeerInfo[] = []) { super(); }
  async discover() { return { self: null, peers: this.peers }; }
  startBackgroundMonitoring() {}
  stopBackgroundMonitoring() {}
  getSelf() { return null; }
  getCachedPeers() { return this.peers; }
  getPollIntervalMs() { return 10000; }
  setPollInterval() {}
}

describe("WsHub local UI authentication integration", () => {
  let hub: WsHub | null = null;
  let syncEngine: SyncEngine | null = null;
  let syncRoot: string | null = null;
  const previousToken = process.env.ENGINE_LOCAL_TOKEN;

  afterEach(async () => {
    if (hub) await hub.stop();
    if (syncEngine) await syncEngine.stopWatching();
    if (syncRoot) await fsp.rm(syncRoot, { recursive: true, force: true });
    hub = null;
    syncEngine = null;
    syncRoot = null;
    if (previousToken === undefined) delete process.env.ENGINE_LOCAL_TOKEN;
    else process.env.ENGINE_LOCAL_TOKEN = previousToken;
  });

  async function startHub(peers: PeerInfo[] = []): Promise<string> {
    process.env.ENGINE_LOCAL_TOKEN = "integration-test-token";
    hub = new WsHub(
      new FakeDiscovery(peers) as unknown as TailscaleDiscovery,
      (syncEngine = new SyncEngine()),
      new SnapshotService(),
      0
    );
    await hub.start();
    return "ws://127.0.0.1:" + hub.getBoundPort() + "?role=ui";
  }

  it("authenticates the first frame before sending ENGINE_HELLO", async () => {
    const url = await startHub();
    const socket = new WebSocket(url);
    await new Promise<void>((resolve, reject) => {
      socket.once("open", resolve);
      socket.once("error", reject);
    });

    const hello = new Promise<string>((resolve, reject) => {
      socket.once("message", (data) => resolve(data.toString()));
      socket.once("error", reject);
    });
    socket.send(JSON.stringify({ type: "UI_AUTH", token: "integration-test-token" }));
    const message = JSON.parse(await hello);
    assert.equal(message.type, "ENGINE_HELLO");
    const closed = new Promise<void>((resolve) => socket.once("close", () => resolve()));
    socket.close();
    await closed;
  });

  it("accepts a known Tailscale peer and applies its file event", async () => {
    const peer: PeerInfo = {
      id: "integration-peer",
      hostName: "integration-peer",
      dnsName: "integration-peer",
      tailscaleIp: "127.0.0.1",
      os: "test",
      online: true,
      active: true,
    };
    const url = await startHub([peer]);
    const port = Number(new URL(url).port);
    const peerSocket = new WebSocket("ws://127.0.0.1:" + port + "?role=peer&ip=127.0.0.1");
    await new Promise<void>((resolve, reject) => {
      peerSocket.once("open", resolve);
      peerSocket.once("error", reject);
    });

    const folder = await fsp.mkdtemp(path.join(os.tmpdir(), "ra-peer-test-"));
    syncRoot = folder;
    await syncEngine!.startWatching(folder);
    const bytes = Buffer.from("peer-sync-content", "utf8");
    peerSocket.send(JSON.stringify({
      type: "FILE_SYNC_EVENT",
      action: "add",
      relativePath: "peer.txt",
      contentBase64: bytes.toString("base64"),
      hash: hashBuffer(bytes),
      originHost: "integration-peer",
      direction: "outbound",
      timestamp: Date.now(),
    }));

    const target = path.join(folder, "peer.txt");
    const deadline = Date.now() + 3000;
    while (Date.now() < deadline) {
      try {
        assert.equal(await fsp.readFile(target, "utf8"), "peer-sync-content");
        const closed = new Promise<void>((resolve) => peerSocket.once("close", () => resolve()));
        peerSocket.terminate();
        await closed;
        return;
      } catch {
        await new Promise((resolve) => setTimeout(resolve, 25));
      }
    }
    throw new Error("peer file event was not applied before timeout");
  });

  it("rejects malformed command payloads after UI authentication", async () => {
    const url = await startHub();
    const socket = new WebSocket(url);
    await new Promise<void>((resolve, reject) => {
      socket.once("open", resolve);
      socket.once("error", reject);
    });

    const hello = new Promise<void>((resolve, reject) => {
      socket.once("message", (data) => {
        try {
          assert.equal(JSON.parse(data.toString()).type, "ENGINE_HELLO");
          resolve();
        } catch (error) {
          reject(error);
        }
      });
      socket.once("error", reject);
    });
    socket.send(JSON.stringify({ type: "UI_AUTH", token: "integration-test-token" }));
    await hello;

    const errorMessage = new Promise<string>((resolve, reject) => {
      socket.once("message", (data) => resolve(data.toString()));
      socket.once("error", reject);
    });
    socket.send(JSON.stringify({ type: "WATCH_FOLDER", timestamp: Date.now() }));
    const response = JSON.parse(await errorMessage);
    assert.equal(response.type, "ENGINE_ERROR");
    assert.match(response.message, /Invalid or rate-limited message/);

    const invalidSignal = new Promise<string>((resolve, reject) => {
      socket.once("message", (data) => resolve(data.toString()));
      socket.once("error", reject);
    });
    socket.send(JSON.stringify({
      type: "WEBRTC_SIGNAL",
      signalType: "offer",
      mediaKind: "voice",
      sdp: { type: "offer", sdp: { nested: "not SDP text" } },
      timestamp: Date.now(),
    }));
    const signalResponse = JSON.parse(await invalidSignal);
    assert.equal(signalResponse.type, "ENGINE_ERROR");

    const closed = new Promise<void>((resolve) => socket.once("close", () => resolve()));
    socket.close();
    await closed;
  });

  it("rejects an invalid first-frame token without authenticating the client", async () => {
    const url = await startHub();
    const socket = new WebSocket(url);
    await new Promise<void>((resolve, reject) => {
      socket.once("open", resolve);
      socket.once("error", reject);
    });

    const closeCode = new Promise<number>((resolve) => {
      socket.once("close", (code) => resolve(code));
    });
    socket.send(JSON.stringify({ type: "UI_AUTH", token: "wrong-token" }));
    assert.equal(await closeCode, 1008);
  });
  it("rejects an oversized first-frame UI authentication payload", async () => {
    const url = await startHub();
    const socket = new WebSocket(url);
    await new Promise<void>((resolve, reject) => {
      socket.once("open", resolve);
      socket.once("error", reject);
    });

    const closeCode = new Promise<number>((resolve) => {
      socket.once("close", (code) => resolve(code));
    });
    socket.send(JSON.stringify({ type: "UI_AUTH", token: "x".repeat(2048) }));
    assert.equal(await closeCode, 1008);
  });

});
