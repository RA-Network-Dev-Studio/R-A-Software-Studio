const assert = require("node:assert/strict");
const { EventEmitter, once } = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const WebSocket = require("ws");
const { SnapshotService } = require("../dist/services/snapshotService.js");
const { SyncEngine } = require("../dist/services/syncEngine.js");
const { WsHub } = require("../dist/services/wsHub.js");

test("local engine readiness does not wait for Tailscale discovery", { timeout: 5000 }, async (t) => {
  let publishPeers;
  const firstScan = new Promise((resolve) => { publishPeers = resolve; });
  const peer = {
    id: "local-test",
    hostName: "local-test",
    dnsName: "local-test",
    tailscaleIp: "127.0.0.1",
    os: "test",
    online: true,
    active: true,
  };
  const discovery = new EventEmitter();
  let result = { self: null, peers: [] };
  Object.assign(discovery, {
    discover: () => firstScan,
    startBackgroundMonitoring: () => {},
    stopBackgroundMonitoring: () => {},
    getSelf: () => result.self,
    getCachedPeers: () => result.peers,
    getPollIntervalMs: () => 10000,
  });

  const profile = await fs.mkdtemp(path.join(os.tmpdir(), "ra-startup-"));
  t.mock.method(os, "homedir", () => profile);
  const previousToken = process.env.ENGINE_LOCAL_TOKEN;
  process.env.ENGINE_LOCAL_TOKEN = "startup-fixture";
  const hub = new WsHub(discovery, new SyncEngine(), new SnapshotService(), 0);
  const sockets = [];
  let shutdown;
  const stop = () => (shutdown ??= hub.stop());
  t.after(async () => {
    publishPeers(result);
    for (const socket of sockets) socket.terminate();
    await stop();
    await fs.rmdir(profile);
    if (previousToken === undefined) delete process.env.ENGINE_LOCAL_TOKEN;
    else process.env.ENGINE_LOCAL_TOKEN = previousToken;
  });

  // The discovery promise stays blocked until the local UI gets a hello.
  await hub.start();
  const port = hub.httpServer.address().port;
  const ui = new WebSocket("ws://127.0.0.1:" + port + "/?role=ui");
  sockets.push(ui);
  const hello = once(ui, "message");
  ui.once("open", () => ui.send(JSON.stringify({ type: "UI_AUTH", token: "startup-fixture" })));
  assert.equal(JSON.parse((await hello)[0].toString()).type, "ENGINE_HELLO");

  const remote = new WebSocket("ws://127.0.0.1:" + port + "/?role=peer&ip=127.0.0.1");
  sockets.push(remote);
  await once(remote, "open");
  assert.equal(hub.connectedPeer, null, "early peer must wait for the initial discovery result");

  const peerStatus = new Promise((resolve) => {
    ui.on("message", (raw) => {
      const message = JSON.parse(raw.toString());
      if (message.type === "PEER_STATUS") resolve(message);
    });
  });
  result = { self: null, peers: [peer] };
  publishPeers(result);
  assert.equal((await peerStatus).status, "connected");
  await stop();
});
