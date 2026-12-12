import { ChildProcess, spawn } from "child_process";
import { app } from "electron";
import fs from "fs";
import path from "path";

export class EngineSidecar {
  private child: ChildProcess | null = null;
  private goCoreChild: ChildProcess | null = null;
  private isStopping = false;

  public start(appRootDir: string, engineLocalToken: string): void {
    this.startGoCore(appRootDir);
    this.startEngine(appRootDir, engineLocalToken);
  }

  private startGoCore(appRootDir: string): void {
    if (this.goCoreChild) return;

    const goExe = app.isPackaged
      ? path.join(process.resourcesPath, "go-core", "ra-core.exe")
      : path.resolve(appRootDir, "..", "go-core", "bin", "ra-core.exe");

    if (!fs.existsSync(goExe)) {
      console.log(`[Sidecar] Optional Go Core binary not found at ${goExe}. Running in Node Engine mode.`);
      return;
    }

    console.log(`[Sidecar] Launching Go Core performance sidecar: ${goExe}`);
    this.goCoreChild = spawn(goExe, [], {
      cwd: path.dirname(goExe),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
      env: {
        ...process.env,
        RA_CORE_PORT: process.env.RA_CORE_PORT || "8766",
      },
    });

    this.goCoreChild.stdout?.on("data", (chunk: Buffer) => {
      process.stdout.write(`[GoCore] ${chunk.toString()}`);
    });

    this.goCoreChild.stderr?.on("data", (chunk: Buffer) => {
      process.stderr.write(`[GoCore:err] ${chunk.toString()}`);
    });

    this.goCoreChild.on("exit", (code, signal) => {
      console.log(`[Sidecar] Go Core exited (code=${code}, signal=${signal})`);
      this.goCoreChild = null;
    });

    this.goCoreChild.on("error", (err) => {
      console.warn("[Sidecar] Failed to spawn Go Core:", err.message);
      this.goCoreChild = null;
    });
  }

  private startEngine(appRootDir: string, engineLocalToken: string): void {
    if (this.child) return;

    let command: string;
    let args: string[];
    let cwd: string;

    if (app.isPackaged) {
      const bundledExe = path.join(process.resourcesPath, "engine", "ra-studio-engine.exe");
      if (!fs.existsSync(bundledExe)) {
        console.warn(`[Sidecar] Bundled engine binary not found at ${bundledExe}.`);
        return;
      }
      command = bundledExe;
      args = [];
      cwd = path.dirname(bundledExe);
      console.log(`[Sidecar] Launching standalone engine binary: ${bundledExe}`);
    } else {
      const engineDir = path.resolve(appRootDir, "..", "engine");
      const builtEntry = path.join(engineDir, "dist", "index.js");
      const sourceEntry = path.join(engineDir, "src", "index.ts");

      if (!fs.existsSync(engineDir)) {
        console.warn(`[Sidecar] Engine directory not found at ${engineDir}. Skipping auto-spawn.`);
        return;
      }

      const isWin = process.platform === "win32";
      cwd = engineDir;

      if (fs.existsSync(builtEntry)) {
        command = "node";
        args = [builtEntry];
        console.log(`[Sidecar] Launching compiled engine: ${builtEntry}`);
      } else if (fs.existsSync(sourceEntry)) {
        // Launch the local tsx CLI through the current Node executable.
        // Spawning npx.cmd on Windows can flash a console window on every restart.
        const tsxCli = path.resolve(engineDir, "node_modules", "tsx", "dist", "cli.mjs");
        if (!fs.existsSync(tsxCli)) {
          console.warn(`[Sidecar] Local tsx runtime not found at ${tsxCli}. Run npm install in the engine folder.`);
          return;
        }
        command = process.execPath;
        args = [tsxCli, sourceEntry];
        console.log(`[Sidecar] Launching TypeScript engine without a shell: ${sourceEntry}`);
      } else {
        console.warn("[Sidecar] No engine entry file found.");
        return;
      }
    }

    this.isStopping = false;
    this.child = spawn(command, args, {
      cwd,
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
      env: {
        ...process.env,
        ENGINE_PORT: process.env.ENGINE_PORT || "8765",
        ENGINE_LOCAL_TOKEN: engineLocalToken,
        RA_CORE_PORT: process.env.RA_CORE_PORT || "8766",
      },
    });

    this.child.stdout?.on("data", (chunk: Buffer) => {
      process.stdout.write(`[Engine] ${chunk.toString()}`);
    });

    this.child.stderr?.on("data", (chunk: Buffer) => {
      process.stderr.write(`[Engine:err] ${chunk.toString()}`);
    });

    this.child.on("exit", (code, signal) => {
      console.log(`[Sidecar] Engine exited (code=${code}, signal=${signal})`);
      this.child = null;
      if (!this.isStopping && code !== 0) {
        console.warn("[Sidecar] Engine terminated unexpectedly.");
      }
    });

    this.child.on("error", (err) => {
      console.error("[Sidecar] Failed to spawn engine process:", err.message);
      this.child = null;
    });
  }

  private stopProcess(proc: ChildProcess | null): Promise<void> {
    return new Promise((resolve) => {
      if (!proc || proc.killed) {
        return resolve();
      }

      const killTimer = setTimeout(() => {
        try {
          if (process.platform === "win32" && proc.pid) {
            spawn("taskkill", ["/pid", String(proc.pid), "/T", "/F"], { windowsHide: true });
          } else {
            proc.kill("SIGKILL");
          }
        } catch {
          // Process already exited
        }
        resolve();
      }, 1800);

      proc.once("exit", () => {
        clearTimeout(killTimer);
        resolve();
      });

      try {
        proc.kill("SIGTERM");
      } catch {
        clearTimeout(killTimer);
        resolve();
      }
    });
  }

  public async stop(): Promise<void> {
    this.isStopping = true;
    const eng = this.child;
    const goProc = this.goCoreChild;
    this.child = null;
    this.goCoreChild = null;
    await Promise.all([this.stopProcess(eng), this.stopProcess(goProc)]);
  }
}
