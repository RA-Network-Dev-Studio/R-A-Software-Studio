const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const http = require("node:http");
const { test } = require("node:test");
const { monitorEngine } = require("../dist-electron/engineMonitor.js");

function childProcess() {
  const child = new EventEmitter();
  child.stdout = new EventEmitter();
  return child;
}

test("restarts a process that never becomes ready and stops monitoring on shutdown", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "setInterval"] });
  const first = childProcess();
  const reasons = [];
  monitorEngine(first, 8765, () => assert.fail("reported ready"), (reason) => reasons.push(reason));
  t.mock.timers.tick(12000);
  assert.deepEqual(reasons, ["startup timed out"]);
  assert.equal(first.stdout.listenerCount("data"), 0);

  const stopped = childProcess();
  const stop = monitorEngine(stopped, 8765, () => assert.fail("reported ready"), (reason) => reasons.push(reason));
  stop();
  t.mock.timers.tick(12000);
  assert.deepEqual(reasons, ["startup timed out"]);
});

test("split readiness markers arm health checks and two consecutive misses restart the engine", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout", "setInterval"] });
  const child = childProcess();
  let ready = false;
  const reasons = [];
  const responses = [];
  const get = t.mock.method(http, "get", (_options, onResponse) => {
    const monitored = new EventEmitter();
    monitored.setTimeout = () => monitored;
    responses.push((statusCode) => {
      if (statusCode) onResponse({ statusCode, resume() {} });
      else monitored.emit("error", new Error("engine unavailable"));
    });
    return monitored;
  });
  monitorEngine(child, 8765, () => { ready = true; }, (reason) => reasons.push(reason));

  child.stdout.emit("data", Buffer.from("RA_STUDIO_ENGINE_"));
  assert.equal(ready, false);
  child.stdout.emit("data", Buffer.from("READY\n"));
  assert.equal(ready, true);

  for (const status of [0, 200, 0, 0]) {
    t.mock.timers.tick(15000);
    responses.shift()(status);
    if (get.mock.callCount() < 4) assert.deepEqual(reasons, []);
  }
  assert.deepEqual(reasons, ["health endpoint stopped responding"]);
  t.mock.timers.tick(15000);
  assert.equal(get.mock.callCount(), 4);
});
