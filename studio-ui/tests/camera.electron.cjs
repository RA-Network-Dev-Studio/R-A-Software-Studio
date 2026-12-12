const { app, BrowserWindow } = require("electron");
const { build } = require("esbuild");
const path = require("node:path");
const fs = require("node:fs/promises");
const os = require("node:os");

app.commandLine.appendSwitch("use-fake-device-for-media-stream");
app.commandLine.appendSwitch("use-fake-ui-for-media-stream");

app.whenReady().then(async () => {
  const window = new BrowserWindow({
    show: false,
    webPreferences: { backgroundThrottling: false, partition: "camera-test" },
  });
  window.webContents.on("console-message", (_event, level, message) => {
    if (level >= 2) console.error(message);
  });
  const fixtureDir = await fs.mkdtemp(path.join(os.tmpdir(), "studio-camera-"));
  const fixturePage = path.join(fixtureDir, "index.html");
  const timeout = setTimeout(() => {
    console.error("Camera smoke test timed out");
    app.exit(1);
  }, 60000);
  let exitCode = 0;
  try {
    const { outputFiles } = await build({
      entryPoints: [path.join(__dirname, "camera-renderer.tsx")],
      bundle: true,
      write: false,
      platform: "browser",
      format: "iife",
      globalName: "cameraTest",
    });
    await fs.writeFile(fixturePage, "<!doctype html><meta charset=utf-8><body></body>");
    await window.loadFile(fixturePage);
    await window.webContents.executeJavaScript(outputFiles[0].text + "\n;cameraTest.testCameraCall();", true);
    console.log("Camera smoke test passed: compatible call, two-way frames, and track cleanup.");
  } catch (error) {
    console.error(error);
    exitCode = 1;
  } finally {
    clearTimeout(timeout);
    await fs.unlink(fixturePage).catch(() => {});
    await fs.rmdir(fixtureDir).catch(() => {});
    app.exit(exitCode);
  }
});
