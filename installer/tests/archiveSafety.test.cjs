const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const {
  safeArchiveEntryPath,
  assertUniqueArchivePath,
  assertNoReparsePath,
} = require("../dist-electron/archiveSafety.js");

async function main() {
  assert.equal(
    safeArchiveEntryPath("folder/בדיקה.txt", false),
    path.join("folder", "בדיקה.txt")
  );
  assert.equal(safeArchiveEntryPath("folder/", true), "folder");

  for (const unsafe of [
    "../outside.txt",
    "folder/../../outside.txt",
    "/absolute.txt",
    "C:/Windows/win.ini",
    "folder\\..\\outside.txt",
    "folder/file:stream",
    "CON.txt",
    "folder/trailing. ",
    "bad\0name",
  ]) {
    assert.throws(() => safeArchiveEntryPath(unsafe, false), undefined, unsafe);
  }

  const seen = new Set();
  assertUniqueArchivePath(seen, "bin/RA-Studio.exe");
  assert.throws(() => assertUniqueArchivePath(seen, "BIN/ra-studio.exe"));

  const root = await fs.mkdtemp(path.join(os.tmpdir(), "ra-archive-safety-"));
  const outside = await fs.mkdtemp(path.join(os.tmpdir(), "ra-archive-outside-"));
  try {
    const link = path.join(root, "junction");
    try {
      await fs.symlink(outside, link, "junction");
    } catch {
      process.stdout.write("Archive symlink test skipped: Windows symlink privilege unavailable.\n");
      return;
    }
    await assert.rejects(assertNoReparsePath(root, path.join(link, "payload.bin")));
  } finally {
    await fs.rm(root, { recursive: true, force: true });
    await fs.rm(outside, { recursive: true, force: true });
  }
}

main().then(() => {
  process.stdout.write("Installer archive safety tests passed.\n");
}).catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
