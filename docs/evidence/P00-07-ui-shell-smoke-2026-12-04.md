# P00-07 private UI shell smoke — 2026-12-04

## Build

- Project: private `Thomas-Austad/cna-main`; source baseline before this work: `e5cc5d3b8c6f97c43a613478b1cfbecdd3cfb241`.
- Runtime: official Node.js 26.14.0 Linux x64 archive; SHA-256 `9d71dc178e15eb59247e7acfc863b1ad501d0c8feffbec81ff775d43cfb0e8f1` matched the official `SHASUMS256.txt`. Bundled npm was 11.21.3.
- Commands from `client/`: `npm ci --ignore-scripts --no-audit --no-fund` and `npm run build`.
- Result: TypeScript 7.0.2 typecheck passed; Vite 8.4.1 production build passed (17 modules transformed; generated JS 223.39 kB uncompressed). Build output remains ignored at `client/dist/`.

## Browser smoke

- Entry point: `npm run dev -- --host 127.0.0.1`; Vite served `http://127.0.0.1:5173/`.
- Cloud browser: Chrome via the workspace CDP browser; title `CNA · Private game shell`.
- Accessibility tree showed the private-build banner, “Offline by default,” no selected scenario, “No source map assets,” and an accessible procedural neutral hex-grid canvas. The screenshot visibly showed the 18 × 10 procedural hex field and responsive two-column shell. The rules engine and scenario controls are explicitly unconnected/disabled.
- The source contains no `fetch`, `XMLHttpRequest`, `WebSocket`, external font import, or third-party media asset. The app only draws neutral generated geometry with the browser Canvas API. The dev server is loopback-only; build-tool traffic is not a game runtime network feature.

This establishes a local UI/rendering smoke in the cloud environment only. It does not establish game behavior, Windows rendering, target-PC performance, supported hardware, memory acceptance, or external rights clearance. No command or benchmark ran on the owner's PC; the selected PC remains a design reference only.
