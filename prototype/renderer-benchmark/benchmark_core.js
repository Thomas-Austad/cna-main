(function (root, factory) {
  const api = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = api;
  }
  root.CnaBenchmarkCore = api;
})(typeof globalThis === "undefined" ? this : globalThis, function () {
  "use strict";

  const CONFIG = Object.freeze({
    version: "cna-renderer-benchmark-1",
    columns: 40,
    rows: 28,
    radius: 16,
    warmupMs: 10000,
    sampleMs: 20000,
  });

  function hexCenter(column, row, radius) {
    const stepY = Math.sqrt(3) * radius;
    return {
      x: column * 1.5 * radius,
      y: row * stepY + (column % 2) * stepY * 0.5,
    };
  }

  function cameraAt(seconds) {
    return {
      x: Math.sin(seconds * 0.65) * 48,
      y: Math.cos(seconds * 0.43) * 32,
      scale: 0.9 + Math.sin(seconds * 0.35) * 0.1,
    };
  }

  function nearestRank(values, fraction) {
    const ordered = [...values].sort((a, b) => a - b);
    const index = Math.max(0, Math.ceil(ordered.length * fraction) - 1);
    return ordered[index];
  }

  function summarize(frameTimesMs) {
    if (frameTimesMs.length === 0) {
      throw new Error("At least one frame-time sample is required");
    }
    const total = frameTimesMs.reduce((sum, value) => sum + value, 0);
    const meanMs = total / frameTimesMs.length;
    const p50Ms = nearestRank(frameTimesMs, 0.5);
    const p95Ms = nearestRank(frameTimesMs, 0.95);
    const p99Ms = nearestRank(frameTimesMs, 0.99);
    const maxMs = Math.max(...frameTimesMs);
    const over16_7ms = frameTimesMs.filter((value) => value > 16.7).length;
    return {
      samples: frameTimesMs.length,
      meanMs,
      p50Ms,
      p95Ms,
      p99Ms,
      maxMs,
      averageFps: 1000 / meanMs,
      p99LowFps: 1000 / p99Ms,
      framesOver16_7ms: over16_7ms,
      percentOver16_7ms: (100 * over16_7ms) / frameTimesMs.length,
    };
  }

  return Object.freeze({ CONFIG, hexCenter, cameraAt, summarize });
});
