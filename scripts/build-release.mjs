import archiver from "archiver";
import { spawnSync } from "child_process";
import fs from "fs";
import path from "path";
import { fileURLToPath } from "url";

const __filename = fileURLToPath(import.meta.url);
const ROOT_DIR = path.resolve(path.dirname(__filename), "..");
const GO_CORE_DIR = path.join(ROOT_DIR, "go-core");
const ENGINE_DIR = path.join(ROOT_DIR, "engine");
const STUDIO_UI_DIR = path.join(ROOT_DIR, "studio-ui");
const INSTALLER_DIR = path.join(ROOT_DIR, "installer");
const RESOURCES_DIR = path.join(INSTALLER_DIR, "resources");
const { version } = JSON.parse(fs.readFileSync(path.join(ROOT_DIR, "package.json"), "utf-8"));
const RELEASE_DIR = path.join(ROOT_DIR, "release", `v${version}`);
const SETUP_NAME = `RA-Studio-${version}-setup.exe`;
const PORTABLE_NAME = `RA-Studio-${version}-installer.exe`;
const OPTIONS_NAME = `RA-Studio-${version}-options.exe`;
const NPM_CMD = process.platform === "win32" ? "npm.cmd" : "npm";
const NPX_CMD = process.platform === "win32" ? "npx.cmd" : "npx";
const GO_CMD = process.platform === "win32" ? "go.exe" : "go";

function runStep(title, cmd, args, cwd, optional = false) {
  console.log(`\\n============================================================`);
  console.log(`[Release] ${title}`);
  console.log(`> ${cmd} ${args.join(" ")}  (cwd: ${path.relative(ROOT_DIR, cwd) || "."})`);
  console.log(`============================================================\\n`);
  const result = spawnSync(cmd, args, {
    cwd, stdio: "inherit",
    shell: process.platform === "win32" && cmd.endsWith(".cmd"),
  });
  if (result.status !== 0) {
    if (optional) { console.warn(`[Release] Optional step skipped: ${title}`); return false; }
    console.error(`[Release] FAILED at step: ${title} (exit code ${result.status})`);
    process.exit(result.status || 1);
  }
  return true;
}

function zipDirectory(sourceDir, outZipPath) {
  return new Promise((resolve, reject) => {
    fs.mkdirSync(path.dirname(outZipPath), { recursive: true });
    const output = fs.createWriteStream(outZipPath);
    const archive = archiver("zip", { zlib: { level: 6 } });
    output.on("close", () => {
      console.log(`[Release] Created payload.zip (${(archive.pointer() / (1024 * 1024)).toFixed(2)} MB)`);
      resolve();
    });
    output.on("error", reject);
    archive.on("error", reject);
    archive.pipe(output);
    archive.directory(sourceDir, false);
    archive.finalize().catch(reject);
  });
}

function copyArtifact(source, destination, label) {
  if (!fs.existsSync(source)) throw new Error(`Expected ${label} at ${source}`);
  fs.copyFileSync(source, destination);
  console.log(`[Release] Copied ${label} -> ${destination}`);
}

async function main() {
  fs.mkdirSync(RELEASE_DIR, { recursive: true });
  fs.mkdirSync(path.join(GO_CORE_DIR, "bin"), { recursive: true });
  fs.mkdirSync(RESOURCES_DIR, { recursive: true });

  const goCheck = spawnSync(GO_CMD, ["version"], { cwd: GO_CORE_DIR, stdio: "pipe", shell: false });
  if (goCheck.status === 0) {
    runStep("1/7 Building Go Core Sidecar", GO_CMD,
      ["build", "-mod=readonly", "-ldflags=-s -w -H=windowsgui", "-o", "bin/ra-core.exe", "."], GO_CORE_DIR);
  } else {
    console.warn("[Release] Go toolchain not detected in PATH — skipping ra-core.exe compilation.");
  }

  runStep("2/7 Building standalone Engine", NPM_CMD, ["run", "build:exe"], ENGINE_DIR);
  if (!fs.existsSync(path.join(ENGINE_DIR, "bin", "ra-studio-engine.exe"))) {
    throw new Error("Engine executable was not generated.");
  }

  runStep("3/7 Building Studio UI", NPM_CMD, ["run", "build"], STUDIO_UI_DIR);
  const unpackedDir = path.join(STUDIO_UI_DIR, "dist-release", "win-unpacked");
  const payloadZipPath = path.join(RESOURCES_DIR, "payload.zip");
  const optionsConfig = path.join(INSTALLER_DIR, "electron-builder.options.yml");
  const setupConfig = path.join(INSTALLER_DIR, "electron-builder.setup.yml");
  const optionsResource = path.join(RESOURCES_DIR, "RA-Studio-Options.exe");
  // electron-builder validates extraResources during the directory-only pass.
  // A temporary placeholder is replaced by the real signed-off build immediately below.
  fs.writeFileSync(optionsResource, Buffer.from("RA-STUDIO-OPTIONS-PENDING"));
  runStep("4/8 Preparing unpacked Studio app", NPX_CMD,
    ["electron-builder", "--win", "--dir", "--config", setupConfig, "--publish", "never"], STUDIO_UI_DIR);
  if (!fs.existsSync(unpackedDir)) throw new Error(`Expected unpacked app at ${unpackedDir}`);

  // Build Options against the complete Studio payload, then embed the Options
  // executable into the Studio payload. This avoids a recursive self-embedding zip.
  await zipDirectory(unpackedDir, payloadZipPath);
  runStep("5/8 Packaging standalone Options utility", NPX_CMD,
    ["electron-builder", "--win", "portable", "--config", optionsConfig, "--publish", "never"], INSTALLER_DIR);
  const optionsSource = path.join(INSTALLER_DIR, "dist-options", OPTIONS_NAME);
  copyArtifact(optionsSource, optionsResource, "Options utility");
  copyArtifact(optionsSource, path.join(unpackedDir, "RA-Studio-Options.exe"), "Options utility into app payload");

  // The final payload now contains the Options app beside RA-Studio.exe.
  await zipDirectory(unpackedDir, payloadZipPath);

  // Native NSIS installer includes the utility as an extra resource.
  runStep("6/8 Packaging Native Windows Setup", NPX_CMD,
    ["electron-builder", "--win", "nsis", "--config", setupConfig, "--publish", "never"], STUDIO_UI_DIR);
  copyArtifact(path.join(STUDIO_UI_DIR, "dist-release", SETUP_NAME),
    path.join(RELEASE_DIR, SETUP_NAME), "Native setup");

  runStep("7/8 Building Custom Installer UI", NPM_CMD, ["run", "build"], INSTALLER_DIR);
  const installerConfig = path.join(INSTALLER_DIR, "electron-builder.installer.yml");
  runStep("8/8 Packaging Custom Animated Installer", NPX_CMD,
    ["electron-builder", "--win", "portable", "--config", installerConfig, "--publish", "never"], INSTALLER_DIR);
  copyArtifact(path.join(INSTALLER_DIR, "dist-release", PORTABLE_NAME),
    path.join(RELEASE_DIR, PORTABLE_NAME), "Custom installer");

  copyArtifact(optionsSource, path.join(RELEASE_DIR, OPTIONS_NAME), "Options release artifact");
  console.log(`\\n[Release] THREE WINDOWS ARTIFACTS COMPLETE (${version})`);
  console.log(`  Setup: ${path.join(RELEASE_DIR, SETUP_NAME)}`);
  console.log(`  Installer: ${path.join(RELEASE_DIR, PORTABLE_NAME)}`);
  console.log(`  Options: ${path.join(RELEASE_DIR, OPTIONS_NAME)}`);
}

main().catch((error) => { console.error("[Release] Fatal error:", error); process.exit(1); });
