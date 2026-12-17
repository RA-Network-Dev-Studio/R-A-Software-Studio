import archiver from "archiver";
import { randomUUID } from "crypto";
import fs from "fs";
import fsp from "fs/promises";
import path from "path";
import { pipeline } from "stream/promises";
import { logger } from "../utils/logger";

export const SNAPSHOT_DIR_NAME = ".studio-snapshots";

export const IGNORED_DIRECTORY_NAMES = new Set([
  ".git",
  "node_modules",
  "dist",
  ".next",
  SNAPSHOT_DIR_NAME,
]);

const MAX_SNAPSHOT_ENTRIES = 100000;
const MAX_SNAPSHOT_FILE_BYTES = 512 * 1024 * 1024;
const MAX_SNAPSHOT_TOTAL_BYTES = 2 * 1024 * 1024 * 1024;

export function snapshotBudgetAllows(entries: number, totalBytes: number, nextBytes: number): boolean {
  return Number.isSafeInteger(entries) && entries >= 0 && entries < MAX_SNAPSHOT_ENTRIES &&
    Number.isSafeInteger(totalBytes) && totalBytes >= 0 &&
    Number.isSafeInteger(nextBytes) && nextBytes >= 0 &&
    nextBytes <= MAX_SNAPSHOT_FILE_BYTES &&
    totalBytes + nextBytes <= MAX_SNAPSHOT_TOTAL_BYTES;
}

interface SnapshotEntry {
  sourcePath: string;
  archivePath: string;
  sizeBytes: number;
}

async function collectSnapshotEntries(root: string): Promise<SnapshotEntry[]> {
  const entries: SnapshotEntry[] = [];
  let totalBytes = 0;
  let visitedEntries = 0;

  const walk = async (directory: string, depth = 0): Promise<void> => {
    if (depth > 256) throw new Error("Snapshot directory nesting is too deep.");
    const children = await fsp.readdir(directory, { withFileTypes: true });
    for (const child of children) {
      const normalizedName = child.name.toLowerCase();
      if (IGNORED_DIRECTORY_NAMES.has(normalizedName) ||
          normalizedName === ".ds_store" || normalizedName === "thumbs.db") continue;
      visitedEntries += 1;
      if (visitedEntries > MAX_SNAPSHOT_ENTRIES) throw new Error("Snapshot contains too many entries.");
      const sourcePath = path.join(directory, child.name);
      const stat = await fsp.lstat(sourcePath);
      if (stat.isSymbolicLink()) continue;
      if (stat.isDirectory()) {
        await walk(sourcePath, depth + 1);
      } else if (stat.isFile()) {
        if (!snapshotBudgetAllows(entries.length, totalBytes, stat.size)) {
          throw new Error("Snapshot exceeds the file-count or uncompressed-size limit.");
        }
        totalBytes += stat.size;
        entries.push({
          sourcePath,
          archivePath: path.relative(root, sourcePath).split(path.sep).join("/"),
          sizeBytes: stat.size,
        });
      }
    }
  };

  await walk(root);
  return entries;
}



export interface SnapshotOutput {
  success: boolean;
  fileName?: string;
  filePath?: string;
  sizeBytes?: number;
  error?: string;
}

function buildTimestamp(): string {
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return (
    `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-` +
    `${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`
  );
}

export class SnapshotService {
  public async createSnapshot(sourceFolder: string): Promise<SnapshotOutput> {
    try {
      const root = path.resolve(sourceFolder);
      const stat = await fsp.lstat(root);
      if (!stat.isDirectory() || stat.isSymbolicLink()) {
        return { success: false, error: "Selected path is not a regular directory." };
      }
      const snapshotEntries = await collectSnapshotEntries(root);

      const snapshotsDir = path.join(root, SNAPSHOT_DIR_NAME);
      await fsp.mkdir(snapshotsDir, { recursive: true });
      if ((await fsp.lstat(snapshotsDir)).isSymbolicLink()) {
        throw new Error("Snapshot destination cannot be a symbolic link.");
      }

      const folderSlug = path
        .basename(sourceFolder)
        .replace(/[^a-zA-Z0-9_-]/g, "_")
        .slice(0, 32);
      const fileName = `${folderSlug || "repo"}-snapshot-${buildTimestamp()}-${randomUUID()}.zip`;
      const filePath = path.join(snapshotsDir, fileName);

      const stagingDir = await fsp.mkdtemp(path.join(snapshotsDir, ".pending-"));
      const stagingPath = path.join(stagingDir, fileName);
      let sizeBytes: number;
      try {
        const archive = archiver("zip", { zlib: { level: 6 } });
        const output = fs.createWriteStream(stagingPath, { flags: "wx" });
        const writing = pipeline(archive, output);
        try {
          archive.on("warning", (error) => archive.destroy(error));
          for (const entry of snapshotEntries) {
            const current = await fsp.lstat(entry.sourcePath);
            if (current.isSymbolicLink() || !current.isFile() || current.size !== entry.sizeBytes) {
              throw new Error(`Snapshot source changed during collection: ${entry.archivePath}`);
            }
            if (entry.sizeBytes === 0) {
              archive.append(Buffer.alloc(0), { name: entry.archivePath });
            } else {
              archive.append(
                fs.createReadStream(entry.sourcePath, { start: 0, end: entry.sizeBytes - 1 }),
                { name: entry.archivePath }
              );
            }
          }
          await Promise.all([writing, archive.finalize()]);
        } catch (error) {
          archive.destroy();
          output.destroy();
          await writing.catch(() => undefined);
          throw error;
        }
        await fsp.rename(stagingPath, filePath);
        sizeBytes = archive.pointer();
      } finally {
        await fsp.rm(stagingDir, { recursive: true, force: true }).catch((error: unknown) => {
          logger.warn("SnapshotService", "Could not clean up snapshot staging directory", error);
        });
      }

      logger.info("SnapshotService", `Created snapshot ${fileName} (${sizeBytes} bytes)`);

      return {
        success: true,
        fileName,
        filePath,
        sizeBytes,
      };
    } catch (err) {
      const error = err instanceof Error ? err.message : "Failed to create snapshot";
      logger.error("SnapshotService", error);
      return { success: false, error };
    }
  }
}
