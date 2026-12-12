const { EventEmitter } = require("node:events");
const net = require("node:net");
const os = require("node:os");

if (!process.env.FIXTURE_OUTBOX_ROOT) throw new Error("An isolated fixture profile is required");
os.homedir = () => process.env.FIXTURE_OUTBOX_ROOT;
const { SnapshotService } = require("../../engine/dist/services/snapshotService.js");
const { SyncEngine } = require("../../engine/dist/services/syncEngine.js");
const { WsHub } = require("../../engine/dist/services/wsHub.js");

// Run the production relay on loopback with a deterministic discovery result.
const listen = net.Server.prototype.listen;
net.Server.prototype.listen = function (...args) {
  if (args[1] === "0.0.0.0") args[1] = "127.0.0.1";
  return listen.apply(this, args);
};

const self = { id: process.env.FIXTURE_NAME, hostName: process.env.FIXTURE_NAME, dnsName: process.env.FIXTURE_NAME,
  tailscaleIp: "100.64.0.1", os: "Windows", online: true, active: true };
const peer = { ...self, id: "relay", hostName: "relay", dnsName: "relay", tailscaleIp: "127.0.0.1" };

class DiscoveryFixture extends EventEmitter {
  discover() { return Promise.resolve({ self, peers: [peer] }); }
  startBackgroundMonitoring() {}
  stopBackgroundMonitoring() {}
  getSelf() { return self; }
  getCachedPeers() { return [peer]; }
  getPollIntervalMs() { return this.pollInterval ?? 10000; }
  setPollInterval(interval) { this.pollInterval = interval; }
}
const hub = new WsHub(new DiscoveryFixture(), new SyncEngine(), new SnapshotService(), Number(process.env.FIXTURE_PORT));
hub.start().then(() => {
  process.stdout.write("RA_STUDIO_ENGINE_READY\n");
  process.send(hub.getBoundPort());
}).catch(error => {
  console.error(error);
  process.exit(1);
});
