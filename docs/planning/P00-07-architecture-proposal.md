# P00-07 private architecture baseline

- Issue: https://github.com/Thomas-Austad/cna-main/issues/7
- Status: the technical private baseline and runnable UI shell are selected. P00-07 remains open only for deferred target-hardware performance and memory-budget evidence; those measurements are not prerequisites to private engineering.
- Decision basis: approved scope and reuse records in `Product_Scope_Matrix.md` and `Engine_Reuse_ADR.md`; private rights and provenance evidence in `../evidence/P00-05-rights-inventory.md`; owner deferral in [`../evidence/P00-07-owner-benchmark-deferral.md`](../evidence/P00-07-owner-benchmark-deferral.md).

## Architecture

Use a deterministic Rust simulation core behind a local TypeScript/React UI. Render the map with Canvas 2D. Keep JSON import typed and source-ID preserving. Store campaign state locally with SQLite behind an application service boundary. Defer a Tauri desktop wrapper until packaging work. The pure rules core must not read the clock, access the filesystem or network, or depend on UI types. The UI sends explicit commands and renders validated projections. The default application has no network listener or remote asset requests; any later private-LAN service must be an explicit opt-in and use the same command validation and seat-filtered projections.

The UI shell is under `client/`. It is project-authored, uses a procedural neutral hex grid, local system fonts and browser-provided APIs, and contains no source map, counters, logo, external fonts, disputed WOFF2 files or generated reference-site output. The shell visibly labels the scenario and rules engine as unconnected. It is a launchable interface baseline, not a rules implementation or complete game.

## Selected versions

Versions were checked against official release records or package metadata on 2026-12-04. Reconfirm maintenance and compatibility when their implementation phase begins.

| Component | Selected version | Evidence and use |
|---|---:|---|
| Rust toolchain | 1.100.1 | [`rust-toolchain.toml`](../../rust-toolchain.toml); stable release record: https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/. Core implementation begins in G2; Rust was not installed in this cloud environment. |
| Node.js and npm | 26.14.0 / 11.21.3 | [`client/.node-version`](../../client/.node-version) and `client/package.json`; Node release: https://nodejs.org/en/blog/release/v26.14.0. The exact Linux x64 archive checksum was verified during the cloud build. |
| React and React DOM | 19.3.1 | Exact registry versions in `client/package.json` and lockfile; both package metadata records state MIT. |
| TypeScript | 7.0.2 | Exact registry version in `client/package.json` and lockfile; package metadata states Apache-2.0. |
| Vite | 8.4.1 | Exact registry version in `client/package.json` and lockfile; package metadata states MIT. |
| `@vitejs/plugin-react` | 6.3.1 | Exact registry version in `client/package.json` and lockfile; package metadata states MIT. |
| React type packages | 19.3.0 | `@types/react` and `@types/react-dom`, exact lock; package metadata states MIT. |
| SQLite | 3.53.3 | Engine baseline for the future local persistence adapter; official release record: https://sqlite.org/releaselog/3_53_3.html. It is not yet bundled or linked by the shell. |
| Tauri | 2.13.0 | Future desktop packaging baseline; official release record: https://github.com/tauri-apps/tauri/releases/tag/tauri-v2.13.0. Packaging remains deferred to P12 and this pin must be rechecked then. |

The UI dependency lock records 71 package entries and SPDX license metadata for each entry. This is dependency provenance, not legal clearance. Keep the lock and relevant upstream notices; before any external package, review its exact dependency inventory and notices under the mandatory human P00-05 release gate.

## Display and performance status

The shell has a responsive layout and was built for a 1280 × 720 desktop design viewport, scaling up to the owner-provided 2560 × 1440 display as a design reference. The layout breakpoint and cloud smoke checks do not certify target hardware or a minimum system requirement. The owner identified an Acer Nitro N70-130 with Ryzen 9 7900, RTX 4070 SUPER, 32 GB RAM, Windows 11 Home x64 and an active 2560 × 1440 / approximately 240 Hz display mode; this is hardware inventory only.

The owner's 2026-12-04 decision defers target-PC renderer measurements and performance-budget measurement from private implementation. No target-PC run, memory budget or performance acceptance is recorded. The deferred measured baseline belongs to P11-10/G11. Cloud timings remain cloud-only and are not used as a target pass. Do not request or run scripts on the owner's PC.

## Verification

- `client/.node-version` pins Node 26.14.0; `client/package-lock.json` pins the UI toolchain and transitive dependencies.
- `cd client && npm ci --ignore-scripts --no-audit --no-fund && npm run build` succeeded in the cloud with Node 26.14.0 / npm 11.21.3.
- The app dev server binds to `127.0.0.1`; no network endpoint, runtime fetch, XMLHttpRequest, WebSocket, or external font is declared in the app source.
- Browser smoke verification is recorded after the actual app is opened in the cloud browser. It does not establish target-PC performance or rights clearance.

P00-05 (#5) remains open for human external rights/title and distribution review. That pre-release review does not block private engineering after applicable technical private-readiness checks. Do not ship the disputed fonts or generated VitePress site output with the game.
