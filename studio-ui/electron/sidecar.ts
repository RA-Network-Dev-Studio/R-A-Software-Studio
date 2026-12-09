import { ChildProcess, spawn } from "child_process";
import { app } from "electron";
import fs from "fs";
import path from "path";

export class EngineSidecar {
  private child: ChildProcess | null = null;
  private isStopping = false;

  public start(appRootDir: string): void {
    if (this.child) return;

    let command: string;
    let args: string[];
    let cwd: string;

    // 1. Packaged Windows production mode: launch bundled standalone binary from extraResources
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
      // 2. Development mode: launch sibling /engine workspace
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
        command = isWin ? "npx.cmd" : "npx";
        args = ["tsx", sourceEntry];
        console.log(`[Sidecar] Launching TypeScript engine in dev mode: ${sourceEntry}`);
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

  public stop(): Promise<void> {
    return new Promise((resolve) => {
      if (!this.child || this.child.killed) {
        this.child = null;
        return resolve();
      }

      this.isStopping = true;
      const proc = this.child;
      this.child = null;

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
      }, 2000);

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
}
