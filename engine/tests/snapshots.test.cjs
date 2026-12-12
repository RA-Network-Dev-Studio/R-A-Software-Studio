const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { SnapshotService, SNAPSHOT_DIR_NAME } = require("../dist/services/snapshotService.js");

test("concurrent backups produce separate completed ZIPs", async (t) => {
  const tempRoot = await fs.realpath(os.tmpdir());
  const directory = await fs.mkdtemp(path.join(tempRoot, "ra-snapshot-"));
  t.after(async () => {
    const resolved = await fs.realpath(directory);
    assert.equal(path.dirname(resolved), tempRoot);
    assert.match(path.basename(resolved), /^ra-snapshot-/);
    await fs.rm(resolved, { recursive: true, force: true });
  });

  await fs.writeFile(path.join(directory, "project.txt"), "snapshot fixture");
  const nested = path.join(directory, "packages", "studio");
  await fs.mkdir(nested, { recursive: true });
  await fs.writeFile(path.join(nested, "source.ts"), "export const saved = true;");
  for (const name of ["node_modules", "dist", ".next", ".studio-snapshots"]) {
    await fs.mkdir(path.join(nested, name));
    await fs.writeFile(path.join(nested, name, "excluded.txt"), "fixture");
  }
  await fs.writeFile(path.join(nested, ".git"), "gitdir: fixture");
  const snapshots = new SnapshotService();
  const results = await Promise.all(Array.from({ length: 4 }, () => snapshots.createSnapshot(directory)));
  const publishedFiles = await fs.readdir(path.join(directory, SNAPSHOT_DIR_NAME));

  assert.equal(new Set(results.map((result) => result.fileName)).size, 4);
  assert.deepEqual(publishedFiles.sort(), results.map((result) => result.fileName).sort());
  for (const result of results) {
    assert.equal(result.success, true, result.error);
    const data = await fs.readFile(result.filePath);
    assert.equal(data.length, result.sizeBytes);
    assert.ok(data.includes("packages/studio/source.ts"));
    assert.ok(!data.includes("excluded.txt"));
    assert.ok(!data.includes("packages/studio/.git"));
    assert.equal(data.readUInt32LE(0), 0x04034b50, "ZIP local file header");
    assert.equal(data.readUInt32LE(data.length - 22), 0x06054b50, "ZIP end of central directory");
  }
});
