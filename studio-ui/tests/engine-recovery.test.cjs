const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const ts = require("typescript");

const source = fs.readFileSync(path.join(__dirname, "../src/hooks/engineRecovery.ts"), "utf8");
const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } });
const compiled = {};
new Function("exports", outputText)(compiled);
const { EngineRecovery } = compiled;

test("engine recovery restores only the confirmed folder and explicitly selected poll interval", () => {
  const recovery = new EngineRecovery();
  assert.deepEqual(recovery.onHello(null, 10000), {
    restoreFolder: null, pollInterval: 10000, syncPollInterval: false,
  });
  recovery.confirmWatch("C:\\work\\studio");
  recovery.setPollInterval(20000);
  assert.deepEqual(recovery.onHello(null, 10000), {
    restoreFolder: "C:\\work\\studio", pollInterval: 20000, syncPollInterval: true,
  });
  assert.deepEqual(recovery.onHello("C:\\work\\studio", 20000), {
    restoreFolder: null, pollInterval: 20000, syncPollInterval: false,
  });
  recovery.confirmWatch(null);
  assert.equal(recovery.onHello(null, 20000).restoreFolder, null);
});

test("fast reconnects back off and reset after engine hello", () => {
  const recovery = new EngineRecovery();
  assert.deepEqual(Array.from({ length: 6 }, () => recovery.nextFastRetry()), [150, 350, 750, 1500, undefined, undefined]);
  recovery.onHello(null);
  assert.equal(recovery.nextFastRetry(), 150);
});
