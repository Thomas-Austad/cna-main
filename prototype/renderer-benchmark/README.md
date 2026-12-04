# Renderer benchmark prototype

This isolated prototype draws a fixed 40 × 28 procedural hex grid using the browser's built-in Canvas 2D API. It has no package manager, external runtime, source map, logo, font file, or network request. It is a renderer experiment, not game behavior.

## Run

Open `index.html` directly in a current Chromium- or Firefox-based browser. If a browser blocks local file scripts, from the repository root run:

```sh
python -m http.server 8000 --directory prototype/renderer-benchmark
```

Then open `http://localhost:8000`. Click **Start 30-second run**. The fixed workload warms up for 10 seconds and samples frames for 20 seconds. Download the JSON locally; it is never uploaded.

## Compare runs

For a target-PC comparison, run three complete trials on the owner-selected machine with the same browser version, display resolution/scaling, power mode, and background workload. Record machine CPU, GPU, memory and OS separately; the page does not guess those values. Compare median and p95 frame time, p99 low FPS, and the over-16.7-ms frame percentage. An incomplete/cancelled report is not a full benchmark.

The JSON captures browser/platform strings, viewport and canvas pixel dimensions, device-pixel ratio, workload version/settings, duration, and frame-time summary. The camera path and cell layout are deterministic; observed frame timing is machine-dependent. Results from a cloud or CI environment are not target-PC results.

## Smoke check

With Node.js available, run `node prototype/renderer-benchmark/smoke_test.cjs`. This checks deterministic workload geometry and summary calculations. It does not claim a browser rendering or target-PC performance test.
