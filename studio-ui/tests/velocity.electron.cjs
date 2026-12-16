const { app, BrowserWindow } = require("electron");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const os = require("node:os");
const { velocityDownloadUrl } = require("../dist-electron/velocityDownload");

async function verify() {
  for (const kind of ["Setup", "Installer"]) {
    assert.equal(velocityDownloadUrl(kind),
      "https://github.com/RA-Network-Dev-Studio/R-A-Software-Studio/releases/download/v1.0.0-beta/RA-Studio-Velocity-1.0.0-beta-" + kind + ".exe");
  }
  for (const invalid of [null, {}, "../Setup", "https://example.org", "setup"]) {
    assert.throws(() => velocityDownloadUrl(invalid));
  }
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), "velocity-banner-"));
  const win = new BrowserWindow({ show: false, webPreferences: { sandbox: true } });
  try {
    await require("esbuild").build({
      stdin: { loader: "tsx", resolveDir: process.cwd(), contents: `
        import React from "react";
        import { createRoot } from "react-dom/client";
        import { flushSync } from "react-dom";
        import { VelocityBanner } from "./src/components/legacy-electron-migration-banner/VelocityBanner";
        window.calls = [];
        window.velocityDownload = async kind => { window.calls.push(kind) };
        const root = createRoot(document.querySelector("main"));
        flushSync(() => root.render(<VelocityBanner language={location.hash.slice(1)} />));
      ` },
      bundle: true, loader: { ".png": "dataurl" }, outfile: path.join(dir, "app.js")
    });
    const page = path.join(dir, "index.html");
    await fs.writeFile(page, '<link rel="stylesheet" href="app.css"><main></main><script src="app.js"></script>');
    for (const lang of ["he", "en"]) {
      await win.loadFile(page, { hash: lang });
      const run = code => win.webContents.executeJavaScript(code);
      assert.equal(await run("document.querySelector('aside').dir"), lang === "he" ? "rtl" : "ltr");
      assert.equal(await run("document.querySelector('aside > button:last-of-type').click(); document.querySelector('dialog').open"), true);
      assert.deepEqual(await run("window.calls"), []);
      await run("document.querySelector('footer button').click()");
      await run("const s=document.querySelector('select');s.value='Setup';s.dispatchEvent(new Event('change',{bubbles:true}));void 0");
      await run("document.querySelector('footer button').click()");
      assert.deepEqual(await run("window.calls"), ["Installer","Setup"]);
      assert.equal(await run("document.querySelector('.vel-back').click(); document.querySelector('dialog').open"), false);
      await run("document.querySelector('.vel-x').click()");
      assert.equal(await run("document.querySelector('aside') === null"), true);
    }
  } finally {
    win.destroy();
    await fs.rm(dir, { recursive: true, force: true });
  }
}
app.whenReady().then(verify).then(() => app.exit(0), error => { console.error(error); app.exit(1) });
