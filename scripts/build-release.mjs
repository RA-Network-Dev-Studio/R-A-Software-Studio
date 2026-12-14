import archiver from "archiver";
import { spawnSync } from "child_process";
import fs from "fs";
import path from "path";
import { fileURLToPath } from "url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, "..");

const GO_CORE_DIR = path.join(ROOT_DIR, "go-core");
const ENGINE_DIR = path.join(ROOT_DIR, "engine");
const STUDIO_UI_DIR = path.join(ROOT_DIR, "studio-ui");
const INSTALLER_DIR = path.join(ROOT_DIR, "installer");
const { version } = JSON.parse(fs.readFileSync(path.join(ROOT_DIR, "package.json"), "utf-8"));
const RELEASE_DIR = path.join(ROOT_DIR, "release", `v${version}`);
const SETUP_NAME = `RA-Studio-${version}-setup.exe`;
const PORTABLE_NAME = `RA-Studio-${version}-installer.exe`;
const OPTIONS_NAME = `RA-Studio-${version}-options.exe`;

const NPM_CMD = process.platform === "win32" ? "npm.cmd" : "npm";
const NPX_CMD = process.platform === "win32" ? "npx.cmd" : "npx";
const GO_CMD = process.platform === "win32" ? "go.exe" : "go";

function runStep(title, cmd, args, cwd, optional = false) {
  console.log(`\n============================================================`);
  console.log(`[Release] ${title}`);
  console.log(`> ${cmd} ${args.join(" ")}  (cwd: ${path.relative(ROOT_DIR, cwd) || "."})`);
  console.log(`============================================================\n`);

  const result = spawnSync(cmd, args, {
    cwd,
    stdio: "inherit",
    shell: process.platform === "win32" && cmd.endsWith(".cmd"),
  });

  if (result.status !== 0) {
    if (optional) {
      console.warn(`[Release] Optional step skipped or failed: ${title}`);
      return false;
    }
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
      const mb = (archive.pointer() / (1024 * 1024)).toFixed(2);
      console.log(`[Release] Created payload.zip (${mb} MB) at ${outZipPath}`);
      resolve();
    });
    output.on("error", reject);
    archive.on("error", reject);

    archive.pipe(output);
    archive.directory(sourceDir, false);
    archive.finalize().catch(reject);
  });
}

async function main() {
  fs.mkdirSync(RELEASE_DIR, { recursive: true });
  fs.mkdirSync(path.join(GO_CORE_DIR, "bin"), { recursive: true });

  // 1. Compile /go-core performance sidecar (ra-core.exe)
  const goCheck = spawnSync(GO_CMD, ["version"], {
    cwd: GO_CORE_DIR,
    stdio: "pipe",
    shell: false,
  });
  if (goCheck.status === 0) {
    runStep(
      "1/6 Building Go Core Sidecar (ra-core.exe)",
      GO_CMD,
      ["build", "-mod=readonly", "-ldflags=-s -w -H=windowsgui", "-o", "bin/ra-core.exe", "."],
      GO_CORE_DIR
    );
  } else {
    console.warn(
      "[Release] Go toolchain not detected in PATH — skipping ra-core.exe compilation. Install Go 1.22+ to bundle the Go sidecar."
    );
  }

  // 2. Compile /engine and package standalone ra-studio-engine.exe
  runStep("2/6 Building standalone /engine binary (ra-studio-engine.exe)", NPM_CMD, ["run", "build:exe"], ENGINE_DIR);

  const engineExe = path.join(ENGINE_DIR, "bin", "ra-studio-engine.exe");
  if (!fs.existsSync(engineExe)) {
    throw new Error(`Expected engine binary at ${engineExe}, but it was not generated.`);
  }

  // 3. Compile /studio-ui (React + Vite + Electron Main)
  runStep("3/6 Building /studio-ui frontend & Electron main", NPM_CMD, ["run", "build"], STUDIO_UI_DIR);

  // 4. Build Native Windows NSIS Setup + win-unpacked directory
  const setupConfig = path.join(INSTALLER_DIR, "electron-builder.setup.yml");
  runStep(
    "4/6 Packaging Native Windows NSIS installer",
    NPX_CMD,
    ["electron-builder", "--win", "nsis", "--config", setupConfig, "--publish", "never"],
    STUDIO_UI_DIR
  );

  const setupSource = path.join(STUDIO_UI_DIR, "dist-release", SETUP_NAME);
  const setupDest = path.join(RELEASE_DIR, SETUP_NAME);
  if (!fs.existsSync(setupSource)) {
    throw new Error(`Expected NSIS setup at ${setupSource}`);
  }
  fs.copyFileSync(setupSource, setupDest);
  console.log(`[Release] Copied -> ${setupDest}`);

  // 5. Zip win-unpacked/ into installer/resources/payload.zip
  const unpackedDir = path.join(STUDIO_UI_DIR, "dist-release", "win-unpacked");
  const payloadZipPath = path.join(INSTALLER_DIR, "resources", "payload.zip");
  if (!fs.existsSync(unpackedDir)) {
    throw new Error(`Expected win-unpacked directory at ${unpackedDir}`);
  }
  console.log(`\n[Release] 5/6 Archiving unpacked Studio + Engine + Go Core into payload.zip...`);
  await zipDirectory(unpackedDir, payloadZipPath);

  // 6. Build Custom Animated Installer
  runStep("6a/6 Compiling Custom Installer UI (/installer)", NPM_CMD, ["run", "build"], INSTALLER_DIR);

  const installerConfig = path.join(INSTALLER_DIR, "electron-builder.installer.yml");
  runStep(
    "6b/6 Packaging Custom Animated Portable Installer (RA-Studio-Alpha-1.0.0-installer.exe)",
    NPX_CMD,
    ["electron-builder", "--win", "portable", "--config", installerConfig, "--publish", "never"],
    INSTALLER_DIR
  );

  const customSource = path.join(INSTALLER_DIR, "dist-release", PORTABLE_NAME);
  const customDest = path.join(RELEASE_DIR, PORTABLE_NAME);
  if (!fs.existsSync(customSource)) {
    throw new Error(`Expected custom installer at ${customSource}`);
  }
  fs.copyFileSync(customSource, customDest);

  // 7. Build the standalone maintenance Options application.
  const optionsConfig = path.join(INSTALLER_DIR, "electron-builder.options.yml");
  runStep(
    "7/7 Packaging standalone Options maintenance utility",
    NPX_CMD,
    ["electron-builder", "--win", "portable", "--config", optionsConfig, "--publish", "never"],
    INSTALLER_DIR
  );
  const optionsSource = path.join(INSTALLER_DIR, "dist-options", OPTIONS_NAME);
  const optionsDest = path.join(RELEASE_DIR, OPTIONS_NAME);
  if (!fs.existsSync(optionsSource)) {
    throw new Error(`Expected Options utility at ${optionsSource}`);
  }
  fs.copyFileSync(optionsSource, optionsDest);

  console.log(`\n============================================================`);
  console.log(`[Release] THREE WINDOWS ARTIFACTS COMPLETE (${version})`);
  console.log(`  1. Native NSIS Setup:     ${setupDest}`);
  console.log(`  2. Custom Studio Setup:   ${customDest}`);
  console.log(`  3. Options Utility:       ${optionsDest}`);
  console.log(`============================================================\n`);
}

main().catch((err) => {
  console.error("[Release] Fatal error:", err);
  process.exit(1);
});
