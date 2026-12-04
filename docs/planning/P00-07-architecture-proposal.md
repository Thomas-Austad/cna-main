# P00-07 architecture proposal

- Issue: https://github.com/Thomas-Austad/cna-main/issues/7
- Status: private engineering proposal; final stack/version and performance-acceptance decisions remain open. The owner has selected the Windows target PC and supplied a hardware inventory; no target measurements have been made.
- Decision basis: approved scope and reuse evidence in `Product_Scope_Matrix.md` and `Engine_Reuse_ADR.md`; owner timing decision in `../evidence/P00-05-owner-gate-decision.md`.

## Proposed shape

Use a deterministic Rust simulation core behind a local TypeScript/React UI. Start map rendering with browser Canvas 2D; only consider WebGL if measurements on the owner-selected target PC show that Canvas 2D misses an agreed budget. Keep JSON import typed and source-ID preserving. Keep persistence local with SQLite behind an application service boundary. Defer a Tauri desktop wrapper until packaging work and user hardware needs justify it.

The pure rules core must not read the clock, access the filesystem or network, or depend on UI types. The UI sends explicit commands and renders validated state/projections. Default operation binds no network listener. Any later private-LAN service must be an explicit opt-in and use the same command validation and seat-filtered projections.

## Current preparation

`prototype/renderer-benchmark/` is a standalone, dependency-free HTML Canvas 2D hex-grid prototype. It draws procedural neutral hexes only: no source map, logo, original art, font file, third-party package, or generated reference-site output is used. Its fixed camera path and workload settings are recorded in the downloaded JSON result so repeated runs can be compared.

The prototype is not the game UI, has no rule logic or save/network behavior, and does not finalize Canvas 2D as the production renderer. It is a runnable skeleton for the renderer experiment only.

## Unresolved decisions

| Decision | Proposed direction | Status |
|---|---|---|
| Simulation core | Pure Rust, separate from UI/network/filesystem/time | Proposal; exact toolchain version not selected |
| UI | TypeScript and React | Proposal; exact versions and package lock not selected |
| Hex rendering | Canvas 2D first; compare against an alternative only if target measurements justify it | Prototype prepared; no target measurement |
| Persistence | SQLite behind a local service boundary | Proposal; schema and library version not selected |
| Desktop shell | Defer Tauri until packaging requirements are measured | Proposal; version not selected |
| Network posture | Offline/local-only default; no listener by default | Proposed baseline, consistent with approved scope |
| Target PC | Owner-selected Acer Nitro N70-130; Ryzen 9 7900 (12 cores), RTX 4070 SUPER (~12 GB VRAM per NVIDIA utility), 32 GB RAM, Windows 11 Home x64 | Inventory recorded 2026-12-04; no benchmark results |
| Display test profile | Existing active display mode is 2560 × 1440 at approximately 240 Hz | Candidate repeatability setting only; display scaling and acceptance remain pending |
| Minimum memory and performance budget | Agree after application workload and owner review | Pending; no target-PC or cloud result sets acceptance |

The upstream source-site lock pins VitePress 1.6.4, which applies only to that site's toolchain and is not a game-stack recommendation. The cloud executor's Node 24.22.3 is not a project or target-PC version pin. No exact Rust, TypeScript, React, SQLite or Tauri version is justified by the available evidence. This workspace has no Rust/Cargo toolchain; it was not installed. Do not treat the cloud/container environment or this browser harness as the user's target PC.

## Cloud-only preflight (2026-12-04)

The renderer entry point was opened from a loopback HTTP server in Chromium. The visible Canvas contained the procedural grid, and a complete 30-second run produced a downloadable JSON report. The run's cloud-only details and limitations are recorded in [`../evidence/P00-07-preflight-2026-12-04.md`](../evidence/P00-07-preflight-2026-12-04.md). These results prove the browser path and report export work in this cloud environment; they are not target-PC measurements or acceptance evidence.

The owner selected the Windows PC above but declined connecting it and stated that no scripts will run on it at this time. No local benchmark, HTML/script execution, or result is requested. A future discussion candidate is a 60 Hz frame-time screen (p95 ≤ 16.7 ms and p99 ≤ 33.3 ms) at the reported 2560 × 1440 display mode; this is not accepted, does not define a memory budget, and must not be treated as an issue-gate change. Memory acceptance remains open.

## Required completion work

1. Confirm the recorded target inventory details that remain unknown, including display scaling and power mode, only if a future owner-approved measurement is planned.
2. Obtain explicit owner approval for any target-PC execution, and agree supported resolutions plus memory/frame-time acceptance before using results as evidence.
3. Pin exact Rust, Node, TypeScript, UI, SQLite and packaging versions in a reproducible project manifest after the architecture proposal is reviewed.
4. Run the fixed renderer workload at least three times on the selected PC, retain the exported JSON, and summarize median/p95 frame time without presenting cloud results as target-PC evidence.
5. Keep P00-07 open until the owner-required decisions and target-PC acceptance are actually complete. P00-05 human rights/title and distribution review remains a separate mandatory pre-release gate.
