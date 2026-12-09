import archiver from "archiver";
import { spawnSync } from "child_process";
import fs from "fs";
import path from "path";
import { fileURLToPath } from "url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, "..");

const ENGINE_DIR = path.join(ROOT_DIR, "engine");
const STUDIO_UI_DIR = path.join(ROOT_DIR, "studio-ui");
const INSTALLER_DIR = path.join(ROOT_DIR, "installer");
const RELEASE_DIR = path.join(ROOT_DIR, "release", "Alpha-1.0.0");

const NPM_CMD = process.platform === "win32" ? "npm.cmd" : "npm";
const NPX_CMD = process.platform === "win32" ? "npx.cmd" : "npx";

function runStep(title, cmd, args, cwd) {
  console.log(`\n============================================================`);
  console.log(`[Release] ${title}`);
  console.log(`> ${cmd} ${args.join(" ")}  (cwd: ${path.relative(ROOT_DIR, cwd) || "."})`);
  console.log(`============================================================\n`);

  const result = spawnSync(cmd, args, {
    cwd,
    stdio: "inherit",
    shell: process.platform === "win32",
  });

  if (result.status !== 0) {
    console.error(`[Release] FAILED at step: ${title} (exit code ${result.status})`);
    process.exit(result.status || 1);
  }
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

  // 1. Compile /engine and package standalone ra-studio-engine.exe
  runStep("1/5 Building standalone /engine binary (ra-studio-engine.exe)", NPM_CMD, ["run", "build:exe"], ENGINE_DIR);

  const engineExe = path.join(ENGINE_DIR, "bin", "ra-studio-engine.exe");
  if (!fs.existsSync(engineExe)) {
    throw new Error(`Expected engine binary at ${engineExe}, but it was not generated.`);
  }

  // 2. Compile /studio-ui (React + Vite + Electron Main)
  runStep("2/5 Building /studio-ui frontend & Electron main", NPM_CMD, ["run", "build"], STUDIO_UI_DIR);

  // 3. Build Native Windows NSIS Setup (RA-Studio-Alpha-1.0.0-setup.exe) + win-unpacked directory
  const setupConfig = path.join(INSTALLER_DIR, "electron-builder.setup.yml");
  runStep(
    "3/5 Packaging Native Windows NSIS installer (RA-Studio-Alpha-1.0.0-setup.exe)",
    NPX_CMD,
    ["electron-builder", "--win", "nsis", "--config", setupConfig],
    STUDIO_UI_DIR
  );

  // Copy setup.exe to /release/Alpha-1.0.0/
  const setupSource = path.join(STUDIO_UI_DIR, "dist-release", "RA-Studio-Alpha-1.0.0-setup.exe");
  const setupDest = path.join(RELEASE_DIR, "RA-Studio-Alpha-1.0.0-setup.exe");
  if (!fs.existsSync(setupSource)) {
    throw new Error(`Expected NSIS setup at ${setupSource}`);
  }
  fs.copyFileSync(setupSource, setupDest);
  console.log(`[Release] Copied -> ${setupDest}`);

  // 4. Zip win-unpacked/ into installer/resources/payload.zip
  const unpackedDir = path.join(STUDIO_UI_DIR, "dist-release", "win-unpacked");
  const payloadZipPath = path.join(INSTALLER_DIR, "resources", "payload.zip");
  if (!fs.existsSync(unpackedDir)) {
    throw new Error(`Expected win-unpacked directory at ${unpackedDir}`);
  }
  console.log(`\n[Release] 4/5 Archiving unpacked Studio + Engine into payload.zip...`);
  await zipDirectory(unpackedDir, payloadZipPath);

  // 5. Build Custom Animated Installer (RA-Studio-Alpha-1.0.0-installer.exe)
  runStep("5a/5 Compiling Custom Installer UI (/installer)", NPM_CMD, ["run", "build"], INSTALLER_DIR);

  const installerConfig = path.join(INSTALLER_DIR, "electron-builder.installer.yml");
  runStep(
    "5b/5 Packaging Custom Animated Portable Installer (RA-Studio-Alpha-1.0.0-installer.exe)",
    NPX_CMD,
    ["electron-builder", "--win", "portable", "--config", installerConfig],
    INSTALLER_DIR
  );

  const customSource = path.join(INSTALLER_DIR, "dist-release", "RA-Studio-Alpha-1.0.0-installer.exe");
  const customDest = path.join(RELEASE_DIR, "RA-Studio-Alpha-1.0.0-installer.exe");
  if (!fs.existsSync(customSource)) {
    throw new Error(`Expected custom installer at ${customSource}`);
  }
  fs.copyFileSync(customSource, customDest);

  console.log(`\n============================================================`);
  console.log(`[Release] DUAL WINDOWS BUILD COMPLETE (Alpha 1.0.0)`);
  console.log(`  1. Native NSIS Setup:     ${setupDest}`);
  console.log(`  2. Custom Studio Setup:   ${customDest}`);
  console.log(`============================================================\n`);
}

main().catch((err) => {
  console.error("[Release] Fatal error:", err);
  process.exit(1);
});
