import chokidar, { FSWatcher } from "chokidar";
import { EventEmitter } from "events";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import { FileSyncAction, FileSyncPayload } from "../types/protocol";
import { hashBuffer } from "../utils/hash";
import { logger } from "../utils/logger";
import { SNAPSHOT_DIR_NAME } from "./snapshotService";

const SUPPRESSION_TTL_MS = 2500;
const MAX_SYNC_FILE_BYTES = 15 * 1024 * 1024; // 15 MB per file guard

function toPosixRelative(rootDir: string, absolutePath: string): string {
  return path.relative(rootDir, absolutePath).split(path.sep).join("/");
}

function isIgnoredPath(filePath: string): boolean {
  const segments = filePath.split(/[\\/]/);
  return segments.some(
    (seg) =>
      seg === ".git" ||
      seg === "node_modules" ||
      seg === "dist" ||
      seg === ".next" ||
      seg === SNAPSHOT_DIR_NAME ||
      seg === ".DS_Store" ||
      seg === "Thumbs.db"
  );
}

export class SyncEngine extends EventEmitter {
  private watcher: FSWatcher | null = null;
  private watchedFolder: string | null = null;
  private hostName: string = os.hostname();

  // Sync Loop Prevention state
  private readonly knownFileHashes = new Map<string, string>();
  private readonly suppressedPaths = new Map<string, number>();

  public setHostName(name: string): void {
    if (name.trim()) {
      this.hostName = name.trim();
    }
  }

  public getWatchedFolder(): string | null {
    return this.watchedFolder;
  }

  public async startWatching(folderPath: string): Promise<void> {
    const resolved = path.resolve(folderPath);
    const stats = await fsp.stat(resolved);
    if (!stats.isDirectory()) {
      throw new Error(`Target path is not a directory: ${resolved}`);
    }

    await this.stopWatching();

    this.watchedFolder = resolved;
    this.knownFileHashes.clear();
    this.suppressedPaths.clear();

    this.watcher = chokidar.watch(resolved, {
      ignored: isIgnoredPath,
      persistent: true,
      ignoreInitial: true,
      awaitWriteFinish: {
        stabilityThreshold: 160,
        pollInterval: 50,
      },
    });

    this.watcher
      .on("add", (filePath) => void this.handleLocalEvent("add", filePath))
      .on("change", (filePath) => void this.handleLocalEvent("change", filePath))
      .on("unlink", (filePath) => void this.handleLocalEvent("unlink", filePath))
      .on("addDir", (dirPath) => void this.handleLocalEvent("addDir", dirPath))
      .on("unlinkDir", (dirPath) => void this.handleLocalEvent("unlinkDir", dirPath))
      .on("error", (err) => {
        logger.error("SyncEngine", "Watcher error", err);
      });

    logger.info("SyncEngine", `Watching repository folder: ${resolved}`);
  }

  public async stopWatching(): Promise<void> {
    if (this.watcher) {
      await this.watcher.close();
      this.watcher = null;
      logger.info("SyncEngine", `Stopped watching: ${this.watchedFolder}`);
    }
    this.watchedFolder = null;
    this.knownFileHashes.clear();
    this.suppressedPaths.clear();
  }

  private markSuppressed(relativePath: string): void {
    this.suppressedPaths.set(relativePath, Date.now() + SUPPRESSION_TTL_MS);
  }

  private isSuppressed(relativePath: string): boolean {
    const expiry = this.suppressedPaths.get(relativePath);
    if (!expiry) return false;
    if (Date.now() > expiry) {
      this.suppressedPaths.delete(relativePath);
      return false;
    }
    return true;
  }

  private resolveSafeTarget(relativePath: string): string | null {
    if (!this.watchedFolder) return null;
    const normalizedRel = relativePath.replace(/^\/+/, "");
    const resolvedTarget = path.resolve(this.watchedFolder, normalizedRel);
    const rootWithSep = this.watchedFolder.endsWith(path.sep)
      ? this.watchedFolder
      : `${this.watchedFolder}${path.sep}`;

    if (resolvedTarget !== this.watchedFolder && !resolvedTarget.startsWith(rootWithSep)) {
      logger.warn("SyncEngine", `Blocked unsafe path traversal attempt: ${relativePath}`);
      return null;
    }
    return resolvedTarget;
  }

  private async handleLocalEvent(action: FileSyncAction, absolutePath: string): Promise<void> {
    if (!this.watchedFolder) return;

    const relativePath = toPosixRelative(this.watchedFolder, absolutePath);
    if (!relativePath || relativePath.startsWith("..") || isIgnoredPath(relativePath)) {
      return;
    }

    // Layer 1 loop guard: temporary suppression window after remote write
    if (this.isSuppressed(relativePath)) {
      logger.debug("SyncEngine", `Suppressed echo event (${action}) for ${relativePath}`);
      return;
    }

    if (action === "add" || action === "change") {
      try {
        const stat = await fsp.stat(absolutePath);
        if (stat.size > MAX_SYNC_FILE_BYTES) {
          logger.warn(
            "SyncEngine",
            `Skipped oversized file (${stat.size} bytes): ${relativePath}`
          );
          return;
        }

        const buffer = await fsp.readFile(absolutePath);
        const nextHash = hashBuffer(buffer);
        const prevHash = this.knownFileHashes.get(relativePath);

        // Layer 2 loop guard: SHA-256 content hash comparison
        if (prevHash === nextHash) {
          logger.debug("SyncEngine", `Identical hash skipped for ${relativePath}`);
          return;
        }

        this.knownFileHashes.set(relativePath, nextHash);

        const payload: FileSyncPayload = {
          action,
          relativePath,
          contentBase64: buffer.toString("base64"),
          hash: nextHash,
          originHost: this.hostName,
          direction: "outbound",
          timestamp: Date.now(),
        };

        this.emit("localChange", payload);
      } catch (err) {
        logger.warn("SyncEngine", `Failed reading local file ${relativePath}`, err);
      }
      return;
    }

    if (action === "unlink") {
      this.knownFileHashes.delete(relativePath);
    }

    const payload: FileSyncPayload = {
      action,
      relativePath,
      originHost: this.hostName,
      direction: "outbound",
      timestamp: Date.now(),
    };
    this.emit("localChange", payload);
  }

  public async applyRemoteChange(payload: FileSyncPayload): Promise<boolean> {
    if (!this.watchedFolder) {
      logger.warn("SyncEngine", "Received remote file event but no folder is currently watched.");
      return false;
    }

    if (isIgnoredPath(payload.relativePath)) {
      return false;
    }

    const targetPath = this.resolveSafeTarget(payload.relativePath);
    if (!targetPath) {
      return false;
    }

    try {
      if (payload.action === "add" || payload.action === "change") {
        const buffer = Buffer.from(payload.contentBase64 ?? "", "base64");
        const incomingHash = payload.hash || hashBuffer(buffer);

        // Skip redundant disk write if file already matches incoming hash
        if (this.knownFileHashes.get(payload.relativePath) === incomingHash) {
          logger.debug("SyncEngine", `Remote hash already present for ${payload.relativePath}`);
          return false;
        }

        this.knownFileHashes.set(payload.relativePath, incomingHash);
        this.markSuppressed(payload.relativePath);

        await fsp.mkdir(path.dirname(targetPath), { recursive: true });
        await fsp.writeFile(targetPath, buffer);
        logger.info("SyncEngine", `Applied remote ${payload.action}: ${payload.relativePath}`);
        return true;
      }

      if (payload.action === "unlink") {
        this.knownFileHashes.delete(payload.relativePath);
        this.markSuppressed(payload.relativePath);
        await fsp.rm(targetPath, { force: true });
        logger.info("SyncEngine", `Applied remote unlink: ${payload.relativePath}`);
        return true;
      }

      if (payload.action === "addDir") {
        this.markSuppressed(payload.relativePath);
        await fsp.mkdir(targetPath, { recursive: true });
        return true;
      }

      if (payload.action === "unlinkDir") {
        this.markSuppressed(payload.relativePath);
        await fsp.rm(targetPath, { recursive: true, force: true });
        return true;
      }

      return false;
    } catch (err) {
      logger.error("SyncEngine", `Failed applying remote ${payload.action} on ${payload.relativePath}`, err);
      return false;
    }
  }
}
