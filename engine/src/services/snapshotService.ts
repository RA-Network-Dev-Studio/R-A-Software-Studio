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

const SNAPSHOT_IGNORES = [
  ...Array.from(IGNORED_DIRECTORY_NAMES, (directory) => `**/${directory}/**`),
  "**/.git", // Git worktrees use a file rather than a directory.
  "**/.DS_Store",
  "**/Thumbs.db",
];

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
      const stat = await fsp.stat(sourceFolder);
      if (!stat.isDirectory()) {
        return { success: false, error: "Selected path is not a directory." };
      }

      const snapshotsDir = path.join(sourceFolder, SNAPSHOT_DIR_NAME);
      await fsp.mkdir(snapshotsDir, { recursive: true });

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
          archive.glob("**/*", {
            cwd: sourceFolder,
            dot: true,
            nocase: process.platform === "win32",
            ignore: SNAPSHOT_IGNORES,
          });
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
