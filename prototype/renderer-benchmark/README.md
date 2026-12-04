# Renderer benchmark prototype

This isolated prototype draws a fixed 40 × 28 procedural hex grid using the browser's built-in Canvas 2D API. It has no package manager, external runtime, source map, logo, font file, or network request. It is a renderer experiment, not game behavior.

## Current verification status

The entry point has been exercised only in the cloud through a loopback HTTP server. A real Chromium Canvas render and complete JSON export succeeded there; the cloud-only result is documented in `docs/evidence/P00-07-preflight-2026-12-04.md`. The owner has said no scripts will run on the selected PC at this time, so this document does not request a local run or results. Direct `file://` launch was not verified because the cloud browser policy allows only `http://` and `https://` URLs; this does not establish whether another browser permits it.

## Compare runs

The target-PC benchmark remains pending. If the owner later authorizes it, the comparison will need three complete trials under one recorded browser version, display resolution/scaling, power mode, and background workload. Record hardware/OS separately; the page does not guess those values. An incomplete/cancelled report is not a full benchmark. Cloud results are not target-PC results.

The JSON captures browser/platform strings, viewport and canvas pixel dimensions, device-pixel ratio, workload version/settings, duration, and frame-time summary. The camera path and cell layout are deterministic; observed frame timing is machine-dependent. Results from a cloud or CI environment are not target-PC results.

## Smoke check

The repository's Node smoke check covers deterministic workload geometry and summary calculations. It does not claim target-PC performance.
