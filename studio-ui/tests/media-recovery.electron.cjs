const { app, BrowserWindow, ipcMain } = require("electron");
const { build } = require("esbuild");
const { fork } = require("node:child_process");
const { EventEmitter, once } = require("node:events");
const net = require("node:net");
const fs = require("node:fs/promises");
const fsSync = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { EngineSidecar } = require("../dist-electron/sidecar.js");
const WebSocket = require("../../engine/node_modules/ws");

const storageRoot = fsSync.realpathSync(os.tmpdir());
const fixtureDir = fsSync.mkdtempSync(path.join(storageRoot, "studio-media-recovery-"));
app.setPath("userData", fixtureDir);
app.commandLine.appendSwitch("use-fake-device-for-media-stream");
app.commandLine.appendSwitch("use-fake-ui-for-media-stream");

const token = "local-media-recovery-test";
const engines = new Set();
let bridge = [];

function spawnEngine(name, port) {
  const outboxRoot = path.join(fixtureDir, name);
  fsSync.mkdirSync(outboxRoot, { recursive: true });
  const child = fork(path.join(__dirname, "engine-relay-fixture.cjs"), [], {
    execPath: process.execPath,
    env: { ...process.env, ELECTRON_RUN_AS_NODE: "1", FIXTURE_NAME: name, FIXTURE_PORT: String(port), FIXTURE_OUTBOX_ROOT: outboxRoot, ENGINE_LOCAL_TOKEN: token },
    windowsHide: true,
    stdio: ["ignore", "pipe", "inherit", "ipc"],
  });
  engines.add(child);
  child.once("exit", () => engines.delete(child));
  return child;
}

async function waitForEngine(child) {
  const listeningPort = await Promise.race([
    once(child, "message").then(([value]) => value),
    once(child, "exit").then(([code]) => { throw new Error("Engine fixture exited before ready: " + code); }),
  ]);
  return { child, port: listeningPort };
}

async function reservePort() {
  const server = net.createServer();
  const listening = once(server, "listening");
  server.listen(0, "127.0.0.1");
  await listening;
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
  return port;
}

async function stopEngine({ child }) {
  if (!engines.has(child)) return;
  const stopped = once(child, "exit");
  child.kill();
  await stopped;
}

function closeBridge() {
  for (const socket of bridge) socket.terminate();
  bridge = [];
}

async function connectBridge(first, second) {
  const url = ({ port }) => "ws://127.0.0.1:" + port + "/?role=peer&ip=127.0.0.1";
  bridge = [new WebSocket(url(first)), new WebSocket(url(second))];
  const [a, b] = bridge;
  a.on("message", data => { if (b.readyState === WebSocket.OPEN) b.send(data.toString()); });
  b.on("message", data => { if (a.readyState === WebSocket.OPEN) a.send(data.toString()); });
  await Promise.all([once(a, "open"), once(b, "open")]);
}

app.whenReady().then(async () => {
  let exitCode = 0;
  const supervisor = new EngineSidecar();
  const timeout = setTimeout(() => {
    console.error("Combined media and recovery test timed out");
    closeBridge();
    for (const child of engines) child.kill();
    app.exit(1);
  }, 75000);
  try {
    const fixturePage = path.join(fixtureDir, "fixture.html");
    const preload = path.join(fixtureDir, "fixture-preload.cjs");
    const watchFolder = path.join(fixtureDir, "watched");
    await fs.mkdir(watchFolder);
    await fs.writeFile(fixturePage, "<!doctype html><meta charset=utf-8><body></body>");
    await fs.writeFile(preload, 'const { contextBridge, ipcRenderer } = require("electron");\n' +
      'contextBridge.exposeInMainWorld("testEngineRestart", () => ipcRenderer.invoke("fixture:restart-engine"));\n');
    const firstPort = await reservePort();
    process.env.ENGINE_PORT = String(firstPort);
    const lifecycle = new EventEmitter();
    const firstReady = once(lifecycle, "ready");
    supervisor.superviseEngine(() => {
      const child = spawnEngine("media-a", firstPort);
      void waitForEngine(child).then(engine => lifecycle.emit("ready", engine)).catch(error => lifecycle.emit("error", error));
      return child;
    });
    let [first] = await firstReady;
    const second = await waitForEngine(spawnEngine("media-b", 0));
    await connectBridge(first, second);

    const window = new BrowserWindow({
      show: false,
      webPreferences: { preload, sandbox: true, contextIsolation: true, backgroundThrottling: false, partition: "media-recovery-test" },
    });
    window.webContents.on("console-message", (_event, level, message) => { if (level >= 2) console.error(message); });
    let restarting = false;
    ipcMain.handle("fixture:restart-engine", async (event) => {
      if (event.sender !== window.webContents || restarting) throw new Error("Unexpected restart request");
      restarting = true;
      const nextReady = once(lifecycle, "ready");
      await stopEngine(first);
      closeBridge();
      [first] = await nextReady;
      await connectBridge(first, second);
    });

    const { outputFiles } = await build({
      entryPoints: [path.join(__dirname, "media-recovery-renderer.tsx")],
      bundle: true,
      write: false,
      platform: "browser",
      format: "iife",
      globalName: "mediaRecoveryTest",
    });
    await window.loadFile(fixturePage);
    const args = JSON.stringify({ ports: [first.port, second.port], watchFolder, token });
    await window.webContents.executeJavaScript(outputFiles[0].text + "\n;mediaRecoveryTest.verifyMediaRecovery(" + args + ");", true);
    console.log("Real engine relay and restart passed: camera and screen video, cleanup, restored watch settings, and a fresh call.");
  } catch (error) {
    console.error(error);
    exitCode = 1;
  } finally {
    clearTimeout(timeout);
    closeBridge();
    await supervisor.stop();
    await Promise.allSettled(Array.from(engines, child => stopEngine({ child })));
    app.exit(exitCode);
  }
});
