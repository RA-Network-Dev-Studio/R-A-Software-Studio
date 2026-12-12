import chokidar, { FSWatcher } from "chokidar";
import { EventEmitter } from "events";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import crypto from "crypto";
import { FileSyncAction, FileSyncPayload } from "../types/protocol";
import { hashBuffer, hashFile } from "../utils/hash";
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
  private watchGeneration = 0;

  // Sync Loop Prevention state
  private readonly knownFileHashes = new Map<string, string>();
  private readonly syncedFileHashes = new Map<string, string>();
  private readonly suppressedPaths = new Map<string, number>();
  private readonly pathQueues = new Map<string, Promise<void>>();

  private async withPathLocks<T>(keys: string[], operation: () => Promise<T>): Promise<T> {
    const acquire = async (index: number): Promise<T> => {
      if (index >= keys.length) return operation();
      const key = keys[index];
      const previous = this.pathQueues.get(key) ?? Promise.resolve();
      let release!: () => void;
      const current = new Promise<void>((resolve) => { release = resolve; });
      this.pathQueues.set(key, current);
      await previous.catch(() => undefined);
      try {
        return await acquire(index + 1);
      } finally {
        release();
        if (this.pathQueues.get(key) === current) this.pathQueues.delete(key);
      }
    };
    return acquire(0);
  }

  private pathLockKeys(relativePath: string): string[] {
    const segments = relativePath.split(String.fromCharCode(92)).join("/").split("/");
    return segments.map((_segment, index) => segments.slice(0, index + 1).join("/"));
  }

  public setHostName(name: string): void {
    if (name.trim()) {
      this.hostName = name.trim();
    }
  }

  public getWatchedFolder(): string | null {
    return this.watchedFolder;
  }

  public acknowledgeLocalChange(payload: FileSyncPayload): void {
    if (!this.watchedFolder) return;
    if (payload.hash && this.knownFileHashes.get(payload.relativePath) === payload.hash) {
      this.syncedFileHashes.set(payload.relativePath, payload.hash);
    } else if (payload.action === "unlink" && !this.knownFileHashes.has(payload.relativePath)) {
      this.syncedFileHashes.delete(payload.relativePath);
    }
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
      followSymlinks: false,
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
    this.watchGeneration += 1;
    if (this.watcher) {
      await this.watcher.close();
      this.watcher = null;
      logger.info("SyncEngine", `Stopped watching: ${this.watchedFolder}`);
    }
    this.watchedFolder = null;
    this.knownFileHashes.clear();
    this.syncedFileHashes.clear();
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

  private async resolveSafeTarget(relativePath: string): Promise<string | null> {
    if (!this.watchedFolder || typeof relativePath !== "string" || relativePath.length > 1024) {
      return null;
    }

    // The wire protocol uses POSIX relative paths. Reject absolute paths, drive
    // prefixes, NULs, empty segments, and traversal rather than trying to repair them.
    if (
      relativePath.includes("\0") ||
      path.isAbsolute(relativePath) ||
      /^[a-zA-Z]:/.test(relativePath) ||
      relativePath.startsWith("\\\\") ||
      relativePath.startsWith("//")
    ) {
      logger.warn("SyncEngine", `Blocked absolute or malformed remote path: ${relativePath}`);
      return null;
    }

    const segments = relativePath.replace(/\\/g, "/").split("/");
    if (segments.length === 0 || segments.some((part) => !part || part === "." || part === "..")) {
      logger.warn("SyncEngine", `Blocked traversal path: ${relativePath}`);
      return null;
    }

    try {
      const root = await fsp.realpath(this.watchedFolder);
      let cursor = root;
      for (const segment of segments) {
        cursor = path.join(cursor, segment);
        try {
          const stat = await fsp.lstat(cursor);
          if (stat.isSymbolicLink()) {
            logger.warn("SyncEngine", `Blocked symlink target: ${relativePath}`);
            return null;
          }
        } catch (err) {
          if ((err as NodeJS.ErrnoException).code !== "ENOENT") throw err;
        }
      }

      const resolvedTarget = path.resolve(root, ...segments);
      const rootWithSep = root.endsWith(path.sep) ? root : `${root}${path.sep}`;
      if (!resolvedTarget.startsWith(rootWithSep)) {
        logger.warn("SyncEngine", `Blocked unsafe path traversal attempt: ${relativePath}`);
        return null;
      }
      return resolvedTarget;
    } catch (err) {
      logger.warn("SyncEngine", "Unable to resolve watched root safely", err);
      return null;
    }
  }

  private async handleLocalEvent(action: FileSyncAction, absolutePath: string): Promise<void> {
    if (!this.watchedFolder) return;
    const relativePath = toPosixRelative(this.watchedFolder, absolutePath);
    if (!relativePath || relativePath.startsWith("..")) return;
    return this.withPathLocks(this.pathLockKeys(relativePath), () => this.handleLocalEventLocked(action, absolutePath));
  }

  private async handleLocalEventLocked(action: FileSyncAction, absolutePath: string): Promise<void> {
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
        const stat = await fsp.lstat(absolutePath);
        if (stat.isSymbolicLink() || !stat.isFile()) {
          logger.warn("SyncEngine", `Skipped symbolic link or non-regular file: ${relativePath}`);
          return;
        }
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
    if (!payload || typeof payload.relativePath !== "string") return false;
    const generation = this.watchGeneration;
    return this.withPathLocks(this.pathLockKeys(payload.relativePath), () => {
      if (generation !== this.watchGeneration) return Promise.resolve(false);
      return this.applyRemoteChangeLocked(payload, generation);
    });
  }

  private async applyRemoteChangeLocked(payload: FileSyncPayload, generation: number): Promise<boolean> {
    if (
      !payload ||
      typeof payload !== "object" ||
      typeof payload.relativePath !== "string" ||
      !["add", "change", "unlink", "addDir", "unlinkDir"].includes(payload.action)
    ) {
      logger.warn("SyncEngine", "Rejected malformed remote file event.");
      return false;
    }

    if (!this.watchedFolder) {
      logger.warn("SyncEngine", "Received remote file event but no folder is currently watched.");
      return false;
    }

    if (isIgnoredPath(payload.relativePath)) {
      return false;
    }

    const targetPath = await this.resolveSafeTarget(payload.relativePath);
    if (generation !== this.watchGeneration || !targetPath) {
      return false;
    }

    try {
      if (payload.action === "add" || payload.action === "change") {
        if (typeof payload.contentBase64 !== "string" || payload.contentBase64.length > 20 * 1024 * 1024) {
          logger.warn("SyncEngine", "Rejected missing or oversized remote file payload.");
          return false;
        }
        if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(payload.contentBase64)) {
          logger.warn("SyncEngine", `Rejected malformed base64 payload: ${payload.relativePath}`);
          return false;
        }
        const buffer = Buffer.from(payload.contentBase64, "base64");
        if (buffer.length > MAX_SYNC_FILE_BYTES || buffer.toString("base64") !== payload.contentBase64) {
          logger.warn("SyncEngine", `Rejected invalid or oversized decoded file: ${payload.relativePath}`);
          return false;
        }
        const actualHash = hashBuffer(buffer);
        if (typeof payload.hash !== "string" || !/^[a-f0-9]{64}$/i.test(payload.hash) || payload.hash.toLowerCase() !== actualHash) {
          logger.warn("SyncEngine", `Rejected file with invalid content hash: ${payload.relativePath}`);
          return false;
        }
        const incomingHash = actualHash;

        const stat = await fsp.lstat(targetPath).catch((error: NodeJS.ErrnoException) => {
          if (error.code === "ENOENT") return null;
          throw error;
        });
        if (stat && (!stat.isFile() || stat.size > MAX_SYNC_FILE_BYTES)) return false;
        const currentHash = stat ? await hashFile(targetPath) : null;
        if (generation !== this.watchGeneration) return false;
        const sharedHash = this.syncedFileHashes.get(payload.relativePath) ?? null;

        if (currentHash === incomingHash) {
          this.syncedFileHashes.set(payload.relativePath, incomingHash);
          this.knownFileHashes.set(payload.relativePath, incomingHash);
          return true;
        }

        // A previous remote write is a shared version. A differing disk version may be an offline local edit.
        if (currentHash !== sharedHash) {
          this.emit("syncConflict", {
            relativePath: payload.relativePath,
            localHash: currentHash ?? "",
            remoteHash: incomingHash,
            originHost: payload.originHost,
            detectedAt: Date.now(),
          });
          logger.warn("SyncEngine", `Conflict detected; preserved local file: ${payload.relativePath}`);
          return false;
        }

        this.markSuppressed(payload.relativePath);

        await fsp.mkdir(path.dirname(targetPath), { recursive: true });
        if (generation !== this.watchGeneration) return false;
        const safeTargetAfterCreate = await this.resolveSafeTarget(payload.relativePath);
        if (generation !== this.watchGeneration || !safeTargetAfterCreate || safeTargetAfterCreate !== targetPath) return false;
        const parentRealPath = await fsp.realpath(path.dirname(targetPath));
        const rootRealPath = await fsp.realpath(this.watchedFolder);
        const rootPrefix = rootRealPath.endsWith(path.sep) ? rootRealPath : `${rootRealPath}${path.sep}`;
        if (parentRealPath !== rootRealPath && !parentRealPath.startsWith(rootPrefix)) return false;
        const tempPath = `${targetPath}.${process.pid}.${crypto.randomBytes(8).toString("hex")}.tmp`;
        try {
          await fsp.writeFile(tempPath, buffer, { flag: "wx", mode: 0o600 });
          const finalCheck = await this.resolveSafeTarget(payload.relativePath);
          if (generation !== this.watchGeneration || !finalCheck || finalCheck !== targetPath) return false;
          await fsp.rename(tempPath, targetPath);
        } finally {
          await fsp.rm(tempPath, { force: true }).catch(() => undefined);
        }
        this.knownFileHashes.set(payload.relativePath, incomingHash);
        this.syncedFileHashes.set(payload.relativePath, incomingHash);
        logger.info("SyncEngine", `Applied remote ${payload.action}: ${payload.relativePath}`);
        return true;
      }

      if (payload.action === "unlink") {
        this.knownFileHashes.delete(payload.relativePath);
        this.syncedFileHashes.delete(payload.relativePath);
        this.markSuppressed(payload.relativePath);
        if (generation !== this.watchGeneration) return false;
        await fsp.rm(targetPath, { force: true });
        logger.info("SyncEngine", `Applied remote unlink: ${payload.relativePath}`);
        return true;
      }

      if (payload.action === "addDir") {
        this.markSuppressed(payload.relativePath);
        if (generation !== this.watchGeneration) return false;
        await fsp.mkdir(targetPath, { recursive: true });
        return true;
      }

      if (payload.action === "unlinkDir") {
        this.markSuppressed(payload.relativePath);
        if (generation !== this.watchGeneration) return false;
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
