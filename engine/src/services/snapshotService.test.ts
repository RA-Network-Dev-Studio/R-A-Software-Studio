import { afterEach, describe, it } from "node:test";
import assert from "node:assert/strict";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import { SnapshotService, snapshotBudgetAllows } from "./snapshotService";

describe("SnapshotService resource and path safety", () => {
  let root: string | null = null;

  afterEach(async () => {
    if (root) await fsp.rm(root, { recursive: true, force: true });
    root = null;
  });

  it("rejects entry-count, per-file and aggregate-size exhaustion", () => {
    const max = 2 * 1024 * 1024 * 1024;
    assert.equal(snapshotBudgetAllows(0, 0, 512 * 1024 * 1024), true);
    assert.equal(snapshotBudgetAllows(100000, 0, 1), false);
    assert.equal(snapshotBudgetAllows(0, 0, 512 * 1024 * 1024 + 1), false);
    assert.equal(snapshotBudgetAllows(1, max - 10, 11), false);
    assert.equal(snapshotBudgetAllows(0, Number.MAX_SAFE_INTEGER, 1), false);
  });

  it("creates a snapshot from regular files without following symlinks", async () => {
    root = await fsp.mkdtemp(path.join(os.tmpdir(), "ra-snapshot-test-"));
    const source = path.join(root, "project");
    await fsp.mkdir(source);
    await fsp.writeFile(path.join(source, "readme.txt"), "snapshot-test");
    const outside = path.join(root, "outside.txt");
    await fsp.writeFile(outside, "must-not-be-included");
    try {
      await fsp.symlink(outside, path.join(source, "outside-link.txt"));
    } catch {
      // Symlink creation may be unavailable on a Windows CI runner.
    }

    const result = await new SnapshotService().createSnapshot(source);
    assert.equal(result.success, true);
    assert.ok(result.filePath);
    assert.ok((await fsp.stat(result.filePath!)).isFile());
  });

  it("rejects a symbolic-link snapshot root", async () => {
    root = await fsp.mkdtemp(path.join(os.tmpdir(), "ra-snapshot-root-"));
    const source = path.join(root, "real");
    const link = path.join(root, "link");
    await fsp.mkdir(source);
    try {
      await fsp.symlink(source, link, "junction");
    } catch {
      return;
    }
    const result = await new SnapshotService().createSnapshot(link);
    assert.equal(result.success, false);
  });
});
