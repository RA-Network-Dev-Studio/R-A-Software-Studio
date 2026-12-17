import fsp from "fs/promises";
import path from "path";

export function safeArchiveEntryPath(entryName: string, isDirectory: boolean): string {
  if (typeof entryName !== "string" || entryName.length === 0 || entryName.includes("\0")) {
    throw new Error("Blocked invalid archive entry name.");
  }
  const slashes = entryName.replace(/\\/g, "/");
  const normalized = isDirectory && slashes.endsWith("/") ? slashes.slice(0, -1) : slashes;
  const segments = normalized.split("/");
  const invalidSegment = segments.some((part) =>
    !part || part === "." || part === ".." || part.includes(":") ||
    /[<>:"|?*\u0000-\u001f]/.test(part) || part.endsWith(".") || part.endsWith(" ") ||
    /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?$/i.test(part)
  );
  if (!normalized || normalized.startsWith("/") || /^[a-zA-Z]:/.test(normalized) || invalidSegment) {
    throw new Error(`Blocked unsafe archive entry: ${entryName}`);
  }
  return segments.join(path.sep);
}

export function assertUniqueArchivePath(seen: Set<string>, normalizedPath: string): void {
  const key = normalizedPath.toLowerCase();
  if (seen.has(key)) throw new Error(`Duplicate archive destination: ${normalizedPath}`);
  seen.add(key);
}

export async function assertNoReparsePath(root: string, target: string): Promise<void> {
  const relative = path.relative(root, target);
  if (relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("Archive path escaped the installation directory.");
  }
  let cursor = root;
  for (const segment of relative ? relative.split(path.sep) : []) {
    cursor = path.join(cursor, segment);
    try {
      if ((await fsp.lstat(cursor)).isSymbolicLink()) {
        throw new Error(`Refusing to write through a reparse point: ${cursor}`);
      }
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") break;
      throw error;
    }
  }
}
