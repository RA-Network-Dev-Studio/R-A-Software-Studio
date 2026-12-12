const assert = require("node:assert/strict");
const { EventEmitter, once } = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const WebSocket = require("ws");
const { WsHub } = require("../dist/services/wsHub.js");

test("offline outbox survives a restart and replays only to its original workspace and peer", { timeout: 8000 }, async (t) => {
  const temp = await fs.realpath(os.tmpdir());
  const profile = await fs.mkdtemp(path.join(temp, "ra-outbox-"));
  const workspace = path.join(profile, "project-a");
  const otherWorkspace = path.join(profile, "project-b");
  t.mock.method(os, "homedir", () => profile);
  const oldToken = process.env.ENGINE_LOCAL_TOKEN;
  process.env.ENGINE_LOCAL_TOKEN = "outbox-fixture";
  const servers = [];
  const clients = [];
  t.after(async () => {
    for (const { socket } of clients) socket.terminate();
    for (const hub of servers) await hub.stop();
    if (oldToken === undefined) delete process.env.ENGINE_LOCAL_TOKEN;
    else process.env.ENGINE_LOCAL_TOKEN = oldToken;
    const resolved = await fs.realpath(profile);
    assert.equal(path.dirname(resolved), temp);
    assert.match(path.basename(resolved), /^ra-outbox-/);
    await fs.rm(resolved, { recursive: true, force: true });
  });

  let selectedPeer = "peer-a";
  const discoverPeer = () => ({ id: selectedPeer, hostName: selectedPeer, dnsName: selectedPeer,
    tailscaleIp: "127.0.0.1", online: true, active: true, os: "test" });

  async function createHub() {
    const discovery = Object.assign(new EventEmitter(), {
      discover: async () => ({ self: null, peers: [discoverPeer()] }),
      getCachedPeers: () => [discoverPeer()],
      getSelf: () => null,
      getPollIntervalMs: () => 10000,
      startBackgroundMonitoring() {},
      stopBackgroundMonitoring() {},
    });
    let folder = null;
    const sync = Object.assign(new EventEmitter(), {
      startWatching(value) { folder = value; },
      getWatchedFolder() { return folder; },
      acknowledgeLocalChange() {},
    });
    const hub = new WsHub(discovery, sync, {}, 0);
    servers.push(hub);
    await hub.start();
    return { hub, sync };
  }

  async function connect(hub, role) {
    const socket = new WebSocket("ws://127.0.0.1:" + hub.getBoundPort() + "/?role=" + role);
    const messages = [];
    const channel = new EventEmitter();
    socket.on("message", (raw) => {
      const payload = JSON.parse(raw.toString());
      messages.push(payload);
      channel.emit(payload.type, payload);
    });
    const ready = new Promise(resolve => channel.once(role === "ui" ? "ENGINE_HELLO" : "PONG", resolve));
    const client = { socket, messages, channel };
    clients.push(client);
    await once(socket, "open");
    if (role === "ui") send(client, "UI_AUTH", { token: "outbox-fixture" });
    else send(client, "PING");
    await ready;
    return client;
  }

  function send({ socket }, type, fields = {}) {
    socket.send(JSON.stringify({ type, timestamp: Date.now(), ...fields }));
  }

  async function watch(ui, folderPath) {
    const confirmation = once(ui.channel, "WATCH_STATUS");
    send(ui, "WATCH_FOLDER", { folderPath });
    assert.equal((await confirmation)[0].folderPath, folderPath);
  }

  async function disconnect(ui, peer) {
    const status = once(ui.channel, "PEER_STATUS");
    peer.socket.close();
    assert.equal((await status)[0].status, "disconnected");
  }

  const first = await createHub();
  const ui = await connect(first.hub, "ui");
  await watch(ui, workspace);
  const firstPeer = await connect(first.hub, "peer");
  await disconnect(ui, firstPeer);
  first.sync.emit("localChange", {
    action: "change", relativePath: "only-in-project-a.txt", contentBase64: "Zml4dHVyZQ==",
    originHost: "fixture", timestamp: Date.now(),
  });
  await first.hub.persistOutbox();
  ui.socket.terminate();
  await first.hub.stop();
  servers.pop();

  const second = await createHub();
  const newUi = await connect(second.hub, "ui");
  selectedPeer = "peer-b";
  await watch(newUi, workspace);
  const wrongPeer = await connect(second.hub, "peer");
  await second.hub.replayOutbox(second.hub.peerSocket);
  const firstBarrier = once(wrongPeer.channel, "PONG");
  send(wrongPeer, "PING");
  await firstBarrier;
  assert.equal(wrongPeer.messages.some(message => message.type === "FILE_SYNC_EVENT"), false);
  await disconnect(newUi, wrongPeer);

  selectedPeer = "peer-a";
  await watch(newUi, otherWorkspace);
  const wrongWorkspace = await connect(second.hub, "peer");
  await second.hub.replayOutbox(second.hub.peerSocket);
  const secondBarrier = once(wrongWorkspace.channel, "PONG");
  send(wrongWorkspace, "PING");
  await secondBarrier;
  assert.equal(wrongWorkspace.messages.some(message => message.type === "FILE_SYNC_EVENT"), false);

  const replay = once(wrongWorkspace.channel, "FILE_SYNC_EVENT");
  await watch(newUi, workspace);
  const [event] = await replay;
  assert.equal(event.relativePath, "only-in-project-a.txt");
  assert.ok(event.syncId);
});
