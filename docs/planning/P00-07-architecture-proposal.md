# P00-07 architecture proposal

- Issue: https://github.com/Thomas-Austad/cna-main/issues/7
- Status: private engineering proposal; final stack/version and hardware decisions remain open.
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
| Target PC, display resolution, minimum memory, performance budget | Owner must select the PC and acceptable budget | Unconfirmed; no measurements or product claims |

The upstream site lockfile's TypeScript version applies to that source site's development dependencies and is not adopted as a game runtime version. This workspace has no Rust/Cargo toolchain; it was not installed. Do not treat the cloud/container environment or this browser harness as the user's target PC.

## Required completion work

1. Obtain the owner's target-PC selection and record CPU, GPU, memory, OS, display scaling and power mode from that machine.
2. Agree supported resolutions and memory/frame-time budgets for that hardware.
3. Pin exact Rust, Node, TypeScript, UI, SQLite and packaging versions in a reproducible project manifest after the architecture proposal is reviewed.
4. Run the fixed renderer workload at least three times on the selected PC, retain the exported JSON, and summarize median/p95 frame time without presenting cloud results as target-PC evidence.
5. Keep P00-07 open until the owner-required decisions and target-PC acceptance are actually complete. P00-05 human rights/title and distribution review remains a separate mandatory pre-release gate.
