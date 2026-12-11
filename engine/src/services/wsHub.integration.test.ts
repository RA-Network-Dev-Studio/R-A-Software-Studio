import { afterEach, describe, it } from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "events";
import WebSocket from "ws";
import { WsHub } from "./wsHub";
import { SyncEngine } from "./syncEngine";
import { SnapshotService } from "./snapshotService";
import { TailscaleDiscovery } from "./tailscaleDiscovery";

class FakeDiscovery extends EventEmitter {
  async discover() { return { self: null, peers: [] }; }
  startBackgroundMonitoring() {}
  stopBackgroundMonitoring() {}
  getSelf() { return null; }
  getCachedPeers() { return []; }
  getPollIntervalMs() { return 10000; }
  setPollInterval() {}
}

describe("WsHub local UI authentication integration", () => {
  let hub: WsHub | null = null;
  const previousToken = process.env.ENGINE_LOCAL_TOKEN;

  afterEach(async () => {
    if (hub) await hub.stop();
    hub = null;
    if (previousToken === undefined) delete process.env.ENGINE_LOCAL_TOKEN;
    else process.env.ENGINE_LOCAL_TOKEN = previousToken;
  });

  async function startHub(): Promise<string> {
    process.env.ENGINE_LOCAL_TOKEN = "integration-test-token";
    hub = new WsHub(
      new FakeDiscovery() as unknown as TailscaleDiscovery,
      new SyncEngine(),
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
});
