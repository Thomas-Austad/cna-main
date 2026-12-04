"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const core = require("./benchmark_core.js");

assert.deepEqual(core.CONFIG, {
  version: "cna-renderer-benchmark-1",
  columns: 40,
  rows: 28,
  radius: 16,
  warmupMs: 10000,
  sampleMs: 20000,
});
assert.deepEqual(core.hexCenter(0, 0, 16), { x: 0, y: 0 });
assert.deepEqual(core.hexCenter(2, 3, 16), core.hexCenter(2, 3, 16));
assert.deepEqual(core.cameraAt(5), core.cameraAt(5));
assert.deepEqual(core.summarize([8, 12, 16, 20]), {
  samples: 4,
  meanMs: 14,
  p50Ms: 12,
  p95Ms: 20,
  p99Ms: 20,
  maxMs: 20,
  averageFps: 1000 / 14,
  p99LowFps: 50,
  framesOver16_7ms: 1,
  percentOver16_7ms: 25,
});
assert.throws(() => core.summarize([]), /At least one frame-time sample/);

const index = fs.readFileSync(path.join(__dirname, "index.html"), "utf8");
assert.match(index, /<script src="benchmark_core\.js"><\/script>/);
assert.match(index, /<script src="benchmark\.js"><\/script>/);

const calls = { draws: 0, downloads: 0 };
const context = {
  setTransform() {},
  fillRect() {},
  beginPath() {},
  moveTo() {},
  lineTo() {},
  closePath() {},
  fill() {
    calls.draws += 1;
  },
  stroke() {},
};

class MockElement {
  constructor(id) {
    this.id = id;
    this.disabled = false;
    this.textContent = "";
    this.listeners = {};
  }

  addEventListener(name, callback) {
    this.listeners[name] = callback;
  }

  click() {
    this.listeners.click?.();
  }
}

const elements = Object.fromEntries(
  ["map", "status", "results", "start", "cancel", "download", "environment"].map(
    (id) => [id, new MockElement(id)],
  ),
);
elements.map.getBoundingClientRect = () => ({ width: 800, height: 600 });
elements.map.getContext = () => context;

let now = 0;
let nextFrame = null;
let frameId = 0;
const windowMock = {
  CnaBenchmarkCore: core,
  devicePixelRatio: 1.25,
  addEventListener() {},
  requestAnimationFrame(callback) {
    nextFrame = callback;
    frameId += 1;
    return frameId;
  },
  cancelAnimationFrame() {
    nextFrame = null;
  },
};
const documentMock = {
  getElementById(id) {
    return elements[id];
  },
  createElement(tag) {
    assert.equal(tag, "a");
    return { click() { calls.downloads += 1; } };
  },
};
const sandbox = {
  window: windowMock,
  document: documentMock,
  navigator: { userAgent: "smoke-test", platform: "test" },
  performance: { now: () => now },
  Blob,
  URL: { createObjectURL: () => "blob:test", revokeObjectURL() {} },
};
vm.runInNewContext(
  fs.readFileSync(path.join(__dirname, "benchmark.js"), "utf8"),
  sandbox,
  { filename: "benchmark.js" },
);

assert.match(elements.environment.textContent, /800 × 600 CSS px/);
assert.equal(calls.draws, core.CONFIG.columns * core.CONFIG.rows);
elements.start.click();
for (let timestamp = 0; timestamp <= 30000; timestamp += 1000) {
  assert.equal(typeof nextFrame, "function");
  const callback = nextFrame;
  nextFrame = null;
  now = timestamp;
  callback(timestamp);
}
assert.equal(elements.start.disabled, false);
assert.equal(elements.download.disabled, false);
assert.match(elements.status.textContent, /Complete run/);
const completed = JSON.parse(elements.results.textContent);
assert.equal(completed.complete, true);
assert.equal(completed.workload.hexCount, 1120);
assert.equal(completed.frameTimes.samples, 20);
assert.equal(completed.frameTimes.meanMs, 1000);

elements.download.click();
assert.equal(calls.downloads, 1);

elements.start.click();
for (const timestamp of [30000, 40000, 41000]) {
  assert.equal(typeof nextFrame, "function");
  const callback = nextFrame;
  nextFrame = null;
  now = timestamp;
  callback(timestamp);
}
elements.cancel.click();
assert.match(elements.status.textContent, /partial result/);
assert.equal(JSON.parse(elements.results.textContent).complete, false);

console.log("Renderer benchmark UI smoke checks passed; browser performance was not measured.");
