(function () {
  "use strict";

  const core = window.CnaBenchmarkCore;
  const canvas = document.getElementById("map");
  const context = canvas.getContext("2d", { alpha: false });
  const status = document.getElementById("status");
  const results = document.getElementById("results");
  const startButton = document.getElementById("start");
  const cancelButton = document.getElementById("cancel");
  const downloadButton = document.getElementById("download");
  const environment = document.getElementById("environment");
  const colors = ["#d8d2b8", "#c6c9ad", "#aab99e", "#bdc5b2"];

  let cssWidth = 0;
  let cssHeight = 0;
  let running = false;
  let animationId = 0;
  let lastReport = null;
  let activeRun = null;

  function resizeCanvas() {
    const rect = canvas.getBoundingClientRect();
    const pixelRatio = window.devicePixelRatio || 1;
    cssWidth = Math.max(1, rect.width);
    cssHeight = Math.max(1, rect.height);
    canvas.width = Math.round(cssWidth * pixelRatio);
    canvas.height = Math.round(cssHeight * pixelRatio);
    draw(activeRun ? performance.now() - activeRun.startedAt : 0);
    environment.textContent =
      `Viewport ${Math.round(cssWidth)} × ${Math.round(cssHeight)} CSS px; ` +
      `devicePixelRatio ${pixelRatio}.`;
  }

  function draw(elapsedMs) {
    const config = core.CONFIG;
    const camera = core.cameraAt(elapsedMs / 1000);
    const pixelRatio = window.devicePixelRatio || 1;
    const mapWidth = (config.columns - 1) * 1.5 * config.radius + 2 * config.radius;
    const mapHeight = (config.rows + 0.5) * Math.sqrt(3) * config.radius;
    const offsetX = cssWidth / 2 - (mapWidth * camera.scale) / 2 + camera.x;
    const offsetY = cssHeight / 2 - (mapHeight * camera.scale) / 2 + camera.y;

    context.setTransform(1, 0, 0, 1, 0, 0);
    context.fillStyle = "#e7e6d8";
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.setTransform(
      pixelRatio * camera.scale,
      0,
      0,
      pixelRatio * camera.scale,
      pixelRatio * offsetX,
      pixelRatio * offsetY,
    );
    context.fillStyle = "#3f493e";
    context.strokeStyle = "#68705f";
    context.lineWidth = 0.8;

    for (let column = 0; column < config.columns; column += 1) {
      for (let row = 0; row < config.rows; row += 1) {
        const center = core.hexCenter(column, row, config.radius);
        const color = (column * 17 + row * 31 + (row ^ column)) % colors.length;
        context.beginPath();
        for (let vertex = 0; vertex < 6; vertex += 1) {
          const angle = ((60 * vertex - 30) * Math.PI) / 180;
          const x = center.x + config.radius * Math.cos(angle);
          const y = center.y + config.radius * Math.sin(angle);
          if (vertex === 0) context.moveTo(x, y);
          else context.lineTo(x, y);
        }
        context.closePath();
        context.fillStyle = colors[color];
        context.fill();
        context.stroke();
      }
    }
  }

  function finishRun(startedAt, startedAtIso, frameTimes, complete) {
    running = false;
    startButton.disabled = false;
    cancelButton.disabled = true;
    if (frameTimes.length === 0) {
      status.textContent = "Run cancelled before any samples were collected.";
      return;
    }
    lastReport = {
      benchmark: core.CONFIG.version,
      complete,
      startedAt: startedAtIso,
      durationMs: Math.round(performance.now() - startedAt),
      browser: navigator.userAgent,
      platform: navigator.platform || "not reported",
      viewportCssPx: {
        width: Math.round(cssWidth),
        height: Math.round(cssHeight),
      },
      canvasPixels: { width: canvas.width, height: canvas.height },
      devicePixelRatio: window.devicePixelRatio || 1,
      workload: {
        columns: core.CONFIG.columns,
        rows: core.CONFIG.rows,
        hexCount: core.CONFIG.columns * core.CONFIG.rows,
        radius: core.CONFIG.radius,
        warmupMs: core.CONFIG.warmupMs,
        sampleMs: core.CONFIG.sampleMs,
        cameraPath: "sin/cos fixed-period path in benchmark_core.js",
      },
      frameTimes: core.summarize(frameTimes),
      note: "Measurements describe this browser and machine only; they are not automatically uploaded.",
    };
    results.textContent = JSON.stringify(lastReport, null, 2);
    downloadButton.disabled = false;
    status.textContent = complete
      ? "Complete run finished. Download its local JSON result."
      : "Run cancelled; this partial result is not a complete benchmark.";
  }

  function startRun() {
    if (running) return;
    running = true;
    startButton.disabled = true;
    cancelButton.disabled = false;
    downloadButton.disabled = true;
    results.textContent = "Running fixed workload…";
    status.textContent = "Warmup: 10 seconds. Sampling: 20 seconds.";
    const startedAt = performance.now();
    const startedAtIso = new Date().toISOString();
    const sampleStartsAt = startedAt + core.CONFIG.warmupMs;
    const endsAt = sampleStartsAt + core.CONFIG.sampleMs;
    activeRun = { startedAt, startedAtIso, frameTimes: [] };
    let previousFrame = null;

    function frame(now) {
      draw(now - startedAt);
      if (previousFrame !== null && previousFrame >= sampleStartsAt) {
        activeRun.frameTimes.push(now - previousFrame);
      }
      previousFrame = now;
      if (now >= endsAt) {
        const completed = activeRun;
        activeRun = null;
        finishRun(
          completed.startedAt,
          completed.startedAtIso,
          completed.frameTimes,
          true,
        );
      }
      else animationId = window.requestAnimationFrame(frame);
    }

    animationId = window.requestAnimationFrame(frame);
  }

  function cancelRun() {
    if (!running) return;
    window.cancelAnimationFrame(animationId);
    const cancelled = activeRun;
    activeRun = null;
    finishRun(
      cancelled.startedAt,
      cancelled.startedAtIso,
      cancelled.frameTimes,
      false,
    );
  }

  function downloadReport() {
    if (!lastReport) return;
    const blob = new Blob([JSON.stringify(lastReport, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `${core.CONFIG.version}-result.json`;
    link.click();
    URL.revokeObjectURL(url);
  }

  startButton.addEventListener("click", startRun);
  cancelButton.addEventListener("click", cancelRun);
  downloadButton.addEventListener("click", downloadReport);
  window.addEventListener("resize", resizeCanvas);
  resizeCanvas();
})();
