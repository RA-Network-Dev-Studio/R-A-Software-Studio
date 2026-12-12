const assert = require("node:assert/strict");
const { execFile } = require("node:child_process");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { promisify } = require("node:util");
const AdmZip = require("adm-zip");

const run = promisify(execFile);

test("upgrade honors startup opt-out and uninstall preserves user files", { skip: process.platform !== "win32" }, async (t) => {
  const tempRoot = await fs.realpath(os.tmpdir());
  const directory = await fs.mkdtemp(path.join(tempRoot, "ra-installer-"));
  t.after(async () => {
    const resolved = await fs.realpath(directory);
    assert.equal(path.dirname(resolved), tempRoot);
    assert.match(path.basename(resolved), /^ra-installer-/);
    await fs.rm(resolved, { recursive: true, force: true });
  });

  const targetDir = path.join(directory, "Studio 100% d'été");
  const archive = new AdmZip();
  archive.addFile("RA-Studio.exe", Buffer.from("fixture executable"));
  archive.addFile("resources/engine/ra-studio-engine.exe", Buffer.from("fixture engine"));
  archive.addFile("resources/locales/équipe's locale.txt", Buffer.from("fixture locale"));
  archive.writeZip(path.join(directory, "payload.zip"));

  // Run the real installation logic with only Electron and registry/shortcut writes stubbed.
  const installerSource = await fs.readFile(path.join(__dirname, "../dist-electron/windowsInstaller.js"), "utf8");
  const powershellScripts = [];
  const dependencies = {
    electron: { app: { isPackaged: true } },
    child_process: {
      execFile: (_program, args, _options, done) => {
        powershellScripts.push(args.at(-1));
        done(null);
      },
    },
  };
  const exports = {};
  new Function("require", "exports", "process", installerSource)(
    (id) => dependencies[id] ?? require(id),
    exports,
    { platform: "win32", resourcesPath: directory, env: { APPDATA: directory } },
  );

  await fs.mkdir(targetDir);
  await fs.writeFile(path.join(targetDir, "project.txt"), "keep project");
  const result = await exports.runWindowsInstallation({
    targetDir,
    createDesktopShortcut: false,
    launchOnStartup: true,
  }, () => {});
  assert.equal(result.success, true, result.error);
  assert.ok(powershellScripts.some((script) => script.includes("Set-ItemProperty") && script.includes("-Name 'TailStudio'")));
  const upgrade = await exports.runWindowsInstallation({
    targetDir,
    createDesktopShortcut: false,
    launchOnStartup: false,
  }, () => {});
  assert.equal(upgrade.success, true, upgrade.error);
  const optOut = powershellScripts.find((script) => script.includes("Get-ItemPropertyValue") && script.includes("-Name 'TailStudio'"));
  assert.ok(optOut, "upgrade with startup disabled generates an opt-out command");

  const registryFixture = path.join(directory, "startup-fixture.ps1");
  const checkOptOut = async (currentValue) => {
    const escaped = currentValue.replaceAll("'", "''");
    await fs.writeFile(registryFixture, `\uFEFF
function Get-ItemPropertyValue { param($LiteralPath, $Name, $ErrorAction); return '${escaped}' }
function Remove-ItemProperty { param($LiteralPath, $Name); Write-Output $Name }
${optOut}
`);
    const { stdout } = await run("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", registryFixture],
      { cwd: directory, windowsHide: true, timeout: 15000 });
    return stdout.trim();
  };
  assert.equal(await checkOptOut(`"${upgrade.executablePath}"`), "TailStudio");
  assert.equal(await checkOptOut(`"${path.join(directory, "Other Studio", "RA-Studio.exe")}"`), "");

  await fs.writeFile(path.join(targetDir, "resources", "my-notes.txt"), "keep notes");

  const scriptPath = path.join(targetDir, "uninstall-ra-studio.ps1");
  const script = await fs.readFile(scriptPath, "utf8");
  const lines = script.split(/\r?\n/);
  // Omit the two registry operations from the isolated PowerShell run.
  const registryLines = lines.filter((line) => line.includes("HKCU:\\"));
  assert.equal(registryLines.length, 2);
  assert.match(registryLines[0], /-Name 'TailStudio'/);
  assert.match(registryLines[1], /Uninstall\\RA-Studio/);
  await fs.writeFile(scriptPath, lines.filter((line) => !registryLines.includes(line)).join("\r\n"));
  await run("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", scriptPath],
    { cwd: directory, windowsHide: true, timeout: 15000 });

  assert.equal(await fs.readFile(path.join(targetDir, "project.txt"), "utf8"), "keep project");
  assert.equal(await fs.readFile(path.join(targetDir, "resources", "my-notes.txt"), "utf8"), "keep notes");
  for (const name of ["RA-Studio.exe", "resources/engine", "resources/locales"]) {
    await assert.rejects(fs.stat(path.join(targetDir, name)), { code: "ENOENT" });
  }
});
