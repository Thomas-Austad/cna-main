# P00-07 private architecture and renderer prototype

## Superseded status update — 2026-12-04

This report captured the initial scaffold before the exact stack was selected,
the local UI shell was built and smoke-tested in cloud Chrome, and Thomas
deferred target-PC benchmark and performance-budget measurements. The current
private baseline is recorded in [`P00-07-architecture-proposal.md`](../planning/P00-07-architecture-proposal.md),
[`P00-07-ui-shell-smoke-2026-12-04.md`](P00-07-ui-shell-smoke-2026-12-04.md),
and [`P00-07-owner-benchmark-deferral.md`](P00-07-owner-benchmark-deferral.md).
The selected stack and runnable private shell are verified; P00-07 remains
open to track the deferred target-hardware evidence. Target-PC performance,
memory, and supported-resolution acceptance remain unverified and do not
block private implementation. No PC access or local script run is requested.

- Issue: https://github.com/Thomas-Austad/cna-main/issues/7
- Prepared: 2026-12-04
- Owner decision: private engineering may continue after the documented readiness checks; no target PC was selected at the initial preparation checkpoint. Thomas later selected the PC in the dated [cloud preflight evidence](P00-07-preflight-2026-12-04.md). See [P00-05 owner gate evidence](P00-05-owner-gate-decision.md) for the separate private-work/release-review decision.
- Status: partial P00-07 preparation. The architecture is a proposal, the renderer harness is runnable, relevant target hardware is inventoried, and target measurements/runtime versions remain open.

## Architecture proposal

`docs/planning/P00-07-architecture-proposal.md` proposes a pure Rust deterministic core, TypeScript/React local UI, Canvas 2D first for maps, local SQLite persistence, and a deferred Tauri shell. This does not lock exact tool versions or authorize a full-engine implementation. The Node/Rust package manifests are not yet selected; the workspace has no Rust/Cargo toolchain, and none was installed.

The approved privacy baseline remains offline/local-only with no network listener by default. The isolated prototype imports no game source, map or font assets.

## Renderer harness

Entry point: `prototype/renderer-benchmark/index.html`.

- Fixed workload: 40 columns × 28 rows = 1,120 neutral procedural hexes, radius 16 CSS pixels.
- Deterministic camera path; 10-second warmup followed by 20 seconds of frame-time sampling.
- JSON records browser/platform, viewport and canvas pixel sizes, device-pixel ratio, workload version, sample count, mean/p50/p95/p99/max frame time, average/p99-low FPS, and the portion of frames over 16.7 ms.
- Results download locally. The page performs no network calls and includes no external dependencies, source maps, logo, font file, or generated VitePress output.
- The harness is an isolated renderer experiment, not game behavior or a production architecture decision.

Per-file SHA-256:

| File | SHA-256 |
|---|---|
| `prototype/renderer-benchmark/README.md` | `c73efbd5362110f32e933c4e83b85bf4b195a6297a77e7b5db3e5a4225504e5c` |
| `prototype/renderer-benchmark/benchmark.js` | `3924dca69c4fc9ff9adc73afa849209c0d9898b2507c8d8a9bf9ed996d62bf40` |
| `prototype/renderer-benchmark/benchmark_core.js` | `ef187857e988096c0cdc6326f52e6ac631ab3eaa34f5205f6619ce6243f3cf6a` |
| `prototype/renderer-benchmark/index.html` | `1e0df62e0998d32e13e52ce1dba57e477c2be28e004b87b34578ec31193f4e88` |
| `prototype/renderer-benchmark/smoke_test.cjs` | `c9584cc0bdb73450dba765fa3256d14be005bd111188d8edc37ddf6d5861fa47` |

## Verification

- `node --check prototype/renderer-benchmark/benchmark_core.js` — passed.
- `node --check prototype/renderer-benchmark/benchmark.js` — passed.
- `node --check prototype/renderer-benchmark/smoke_test.cjs` — passed.
- `node prototype/renderer-benchmark/smoke_test.cjs` — passed. The Node VM smoke test exercised page-script initialization, mock Canvas drawing, the complete 30-second fixed schedule, JSON summary/export, and cancellation behavior. It does not render pixels in a real browser.
- Started Python's local standard HTTP server and fetched `index.html`, `benchmark_core.js`, and `benchmark.js` from the documented prototype directory — all returned HTTP 200 with nonempty bodies. At that checkpoint this validated local serving and script paths, not graphical browser rendering.
- `python scripts/rights_inventory.py validate` — passed after adding the prototype provenance record; 25 components, seven tracked/proposed upstream map assets.

## Pending acceptance and limits

At the initial preparation checkpoint, no graphical browser run, target-PC run, memory measurement, product resolution budget, or frame-time performance claim had been made. The subsequent real-browser cloud run, owner-selected hardware inventory, and exact limitations are documented in [P00-07 cloud preflight](P00-07-preflight-2026-12-04.md). No local benchmark or script is requested now. Target-PC measurements, supported-resolution and memory/frame-time acceptance, and exact Rust, Node, TypeScript, UI, SQLite, and packaging versions remain pending. P00-07 remains open; G0 is not declared passed. P00-05 human rights/title and distribution review remains a separate pre-release requirement.
