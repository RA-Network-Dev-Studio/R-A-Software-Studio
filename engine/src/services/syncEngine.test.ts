import { afterEach, describe, it } from "node:test";
import assert from "node:assert/strict";
import fsp from "fs/promises";
import os from "os";
import path from "path";
import { SyncEngine } from "./syncEngine";
import { hashBuffer } from "../utils/hash";
import { FileSyncPayload } from "../types/protocol";

describe("SyncEngine remote write safety", () => {
  let root: string | null = null;
  let engine: SyncEngine | null = null;

  afterEach(async () => {
    if (engine) await engine.stopWatching();
    if (root) await fsp.rm(root, { recursive: true, force: true });
    engine = null;
    root = null;
  });

  async function setup() {
    root = await fsp.mkdtemp(path.join(os.tmpdir(), "ra-sync-test-"));
    engine = new SyncEngine();
    await engine.startWatching(root);
    return { root, engine };
  }

  function change(relativePath: string, text: string): FileSyncPayload {
    const data = Buffer.from(text, "utf8");
    return {
      action: "change",
      relativePath,
      contentBase64: data.toString("base64"),
      hash: hashBuffer(data),
      originHost: "test-peer",
      direction: "inbound",
      timestamp: Date.now(),
    };
  }

  it("serializes concurrent updates to one path and preserves arrival order", async () => {
    const { root: folder, engine: sync } = await setup();
    const first = sync.applyRemoteChange(change("shared.txt", "first"));
    const second = sync.applyRemoteChange(change("shared.txt", "second"));
    const [firstResult, secondResult] = await Promise.all([first, second]);

    assert.equal(firstResult, true);
    assert.equal(secondResult, true);
    assert.equal(await fsp.readFile(path.join(folder, "shared.txt"), "utf8"), "second");
  });

  it("preserves a local edit that differs from the last shared version", async () => {
    const { root: folder, engine: sync } = await setup();
    assert.equal(await sync.applyRemoteChange(change("shared.txt", "shared baseline")), true);
    await fsp.writeFile(path.join(folder, "shared.txt"), "local edit");
    const conflicts: string[] = [];
    sync.on("syncConflict", ({ relativePath }) => conflicts.push(relativePath));

    assert.equal(await sync.applyRemoteChange(change("shared.txt", "remote edit")), false);
    assert.deepEqual(conflicts, ["shared.txt"]);
    assert.equal(await fsp.readFile(path.join(folder, "shared.txt"), "utf8"), "local edit");
  });

  it("cancels queued writes after the watched root is stopped", async () => {
    const { root: folder, engine: sync } = await setup();
    const pending = sync.applyRemoteChange(change("stale.txt", "must-not-write"));
    await sync.stopWatching();

    assert.equal(await pending, false);
    await assert.rejects(fsp.access(path.join(folder, "stale.txt")));
  });

  it("rejects content whose SHA-256 does not match", async () => {
    const { root: folder, engine: sync } = await setup();
    const payload = change("tampered.txt", "trusted");
    payload.hash = "0".repeat(64);

    assert.equal(await sync.applyRemoteChange(payload), false);
    await assert.rejects(fsp.access(path.join(folder, "tampered.txt")));
  });

  it("rejects traversal paths without touching files outside the root", async () => {
    const { root: folder, engine: sync } = await setup();
    const outside = path.join(path.dirname(folder), "ra-sync-outside.txt");
    await fsp.rm(outside, { force: true });

    assert.equal(await sync.applyRemoteChange(change("../ra-sync-outside.txt", "blocked")), false);
    await assert.rejects(fsp.access(outside));
  });

  it("does not poison the known-hash cache when the target cannot be written", async () => {
    const { root: folder, engine: sync } = await setup();
    await fsp.mkdir(path.join(folder, "occupied"));
    const payload = change("occupied", "not-a-file");

    assert.equal(await sync.applyRemoteChange(payload), false);
    assert.equal(await fsp.stat(path.join(folder, "occupied")).then((s) => s.isDirectory()), true);
  });
});
