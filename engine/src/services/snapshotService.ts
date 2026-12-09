import archiver from "archiver";
import fs from "fs";
import fsp from "fs/promises";
import path from "path";
import { logger } from "../utils/logger";

export const SNAPSHOT_DIR_NAME = ".studio-snapshots";

export const IGNORED_DIRECTORY_NAMES = new Set([
  ".git",
  "node_modules",
  "dist",
  ".next",
  SNAPSHOT_DIR_NAME,
]);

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
      const fileName = `${folderSlug || "repo"}-snapshot-${buildTimestamp()}.zip`;
      const filePath = path.join(snapshotsDir, fileName);

      const sizeBytes = await new Promise<number>((resolve, reject) => {
        const output = fs.createWriteStream(filePath);
        const archive = archiver("zip", { zlib: { level: 6 } });

        output.on("close", () => resolve(archive.pointer()));
        output.on("error", reject);
        archive.on("error", reject);

        archive.pipe(output);

        archive.glob("**/*", {
          cwd: sourceFolder,
          dot: true,
          ignore: [
            ".git/**",
            "node_modules/**",
            "dist/**",
            ".next/**",
            `${SNAPSHOT_DIR_NAME}/**`,
            "**/.DS_Store",
            "**/Thumbs.db",
          ],
        });

        archive.finalize().catch(reject);
      });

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
