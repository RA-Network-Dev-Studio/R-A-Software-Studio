"use strict";
var __importDefault = (this && this.__importDefault) || function (mod) {
    return (mod && mod.__esModule) ? mod : { "default": mod };
};
Object.defineProperty(exports, "__esModule", { value: true });
exports.EngineSidecar = void 0;
const child_process_1 = require("child_process");
const electron_1 = require("electron");
const fs_1 = __importDefault(require("fs"));
const path_1 = __importDefault(require("path"));
class EngineSidecar {
    child = null;
    isStopping = false;
    start(appRootDir) {
        if (this.child)
            return;
        let command;
        let args;
        let cwd;
        // 1. Packaged Windows production mode: launch bundled standalone binary from extraResources
        if (electron_1.app.isPackaged) {
            const bundledExe = path_1.default.join(process.resourcesPath, "engine", "ra-studio-engine.exe");
            if (!fs_1.default.existsSync(bundledExe)) {
                console.warn(`[Sidecar] Bundled engine binary not found at ${bundledExe}.`);
                return;
            }
            command = bundledExe;
            args = [];
            cwd = path_1.default.dirname(bundledExe);
            console.log(`[Sidecar] Launching standalone engine binary: ${bundledExe}`);
        }
        else {
            // 2. Development mode: launch sibling /engine workspace
            const engineDir = path_1.default.resolve(appRootDir, "..", "engine");
            const builtEntry = path_1.default.join(engineDir, "dist", "index.js");
            const sourceEntry = path_1.default.join(engineDir, "src", "index.ts");
            if (!fs_1.default.existsSync(engineDir)) {
                console.warn(`[Sidecar] Engine directory not found at ${engineDir}. Skipping auto-spawn.`);
                return;
            }
            const isWin = process.platform === "win32";
            cwd = engineDir;
            if (fs_1.default.existsSync(builtEntry)) {
                command = "node";
                args = [builtEntry];
                console.log(`[Sidecar] Launching compiled engine: ${builtEntry}`);
            }
            else if (fs_1.default.existsSync(sourceEntry)) {
                command = isWin ? "npx.cmd" : "npx";
                args = ["tsx", sourceEntry];
                console.log(`[Sidecar] Launching TypeScript engine in dev mode: ${sourceEntry}`);
            }
            else {
                console.warn("[Sidecar] No engine entry file found.");
                return;
            }
        }
        this.isStopping = false;
        this.child = (0, child_process_1.spawn)(command, args, {
            cwd,
            stdio: ["ignore", "pipe", "pipe"],
            windowsHide: true,
            env: {
                ...process.env,
                ENGINE_PORT: process.env.ENGINE_PORT || "8765",
            },
        });
        this.child.stdout?.on("data", (chunk) => {
            process.stdout.write(`[Engine] ${chunk.toString()}`);
        });
        this.child.stderr?.on("data", (chunk) => {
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
    stop() {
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
                        (0, child_process_1.spawn)("taskkill", ["/pid", String(proc.pid), "/T", "/F"], { windowsHide: true });
                    }
                    else {
                        proc.kill("SIGKILL");
                    }
                }
                catch {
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
            }
            catch {
                clearTimeout(killTimer);
                resolve();
            }
        });
    }
}
exports.EngineSidecar = EngineSidecar;
