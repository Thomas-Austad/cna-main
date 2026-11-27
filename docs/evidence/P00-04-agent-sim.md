# P00-04: CNA Agent Sim reuse audit

- Issue: https://github.com/Thomas-Austad/cna-main/issues/4
- Audit date: 2026-11-26
- Candidate: `glassparency.bsky.social/cna-agent-sim`
- Audited `main` revision: `bf69631125792b8944afac67e6a1ce66897ac37e`
- Temporary read-only clone: `%TEMP%/cna-agent-sim-audit-20261126`; no candidate files were added to this repository.

## Evidence reviewed

The complete shallow clone was checked out at the audited revision with a clean worktree. The tracked tree contains no `LICENSE`, `COPYING`, or `NOTICE` file. `package.json`, `package-lock.json`, `flake.lock`, `rules/` catalogs and source lock, the deterministic engine, the Scenario 60.22 turn harness and tests, the current checkpoint, and the test guide were inspected. No candidate commands or tests were executed because no code license or permission to run/reuse it was found.

| Question | Observed evidence | Result |
|---|---|---|
| License and authority | No license or copying notice exists in the tracked tree at `bf696...`; the root package is marked `private: true`. | Treat code reuse and execution as unauthorized unless the rights holder supplies an explicit compatible license/permission. No code or assets were copied; no demo was run. |
| Dependencies | Root package uses TypeScript workspaces and requires Node `>=24`. `package-lock.json` is lockfile version 3 with 225 package entries (217 external packages); locked TypeScript is 5.9.3 and `@types/node` is 24.13.3. `flake.lock` pins Nixpkgs revision `0e251e24a4f24e036a084b6b4b2d2491af4167f4`; the documented development environment provides Node 24 and PostgreSQL 17. | Dependencies are pinned, but install/build/test commands were not run. The stack differs from the repository's proposed Rust simulation core and local SQLite/Tauri packaging. |
| Data provenance | `rules/source-lock.json` contains 14 source artifacts with byte lengths and SHA-256 digests. The source-fetch workflow checks bytes against these locks and stores scans/OCR under ignored `.local/` paths. Rule catalogs separately record source references, coverage and adjudications. | This is deliberate provenance handling, but its committed source catalog is PDF-centered. No evidence shows it consumes this project's exact machine-readable `vendor/cna` JSON and restated-rule snapshot; reconcile the rule/data baseline before any conformance claim. |
| Architecture and determinism | TypeScript packages separate the engine, game, rules, persistence, runtime, local play server, and React UI. `packages/engine/src/random.ts` implements a seeded PRNG and records die outcomes. Event code supports canonical fingerprints, replay, reversal, versioned commands and visibility projections. `packages/game/src/test/turn.test.ts` checks same-seed equality and exact replay/reversal for its seeded harness. | The deterministic command/event kernel is relevant design evidence. This is source inspection only; its tests were not run here. |
| Historical scenario tests | The `turn.test.ts` harness iterates every first-turn sequence leaf, but `turn.ts` submits `workflow.complete-node` and emits `workflow.node-completed` for each leaf except weather. Those events advance the cursor and do not implement the leaf's rule. The test checks the workflow finishes, has references, and replays/reverses; it does not establish that every first-turn rule resolved. | The first-turn harness is an orchestration fixture with explicit no-op nodes, not a playable historical turn. |
| Scenario progress and limits | The current checkpoint records a 449-order journal completing 4 of 18 actual Operations Stages and a cold resume that matches the saved journal. The six-turn historical gate remains unfinished. The README says canonical map/OA data, equipment combat, remaining Land phases, and remaining logistics/Air/naval systems are incomplete. | More real historical work exists than a synthetic-only demo, but the complete six-turn scenario and full rule set are not complete. The checkpoint/journal were inspected, not independently replayed. |
| User interface | The README describes a two-player local hot-seat training game and a separate `/historical` development UI. The actual historical browser journal is not the six-turn acceptance run. | The documented UI is not a full-fidelity playable release. No complete private multiplayer flow is demonstrated; role projections remain an architectural requirement to verify. |

## Source paths inspected at the audited revision

- [README](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/README.md)
- [Package manifest](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/package.json), [lockfile](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/package-lock.json), and [Nix lockfile](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/flake.lock)
- [Source digest lock](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/rules/source-lock.json)
- [Scenario turn harness](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/packages/game/src/turn.ts) and [its tests](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/packages/game/src/test/turn.test.ts)
- [Seeded randomness](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/packages/engine/src/random.ts)
- [Current checkpoint](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/informatiion/CURRENT-CHECKPOINT.md) and [test guide](https://tangled.org/glassparency.bsky.social/cna-agent-sim/blob/bf69631125792b8944afac67e6a1ce66897ac37e/informatiion/TEST-GUIDE.md)

## Decision input

Do not reuse or execute CNA Agent Sim code without an explicit compatible license or rights-holder permission. Its TypeScript rules, source catalog, and deterministic-event design can inform requirements, but even that use must avoid copying protected text/assets and must be independently source-checked. The project has a useful provenance scheme; it does not yet implement the required source snapshot and complete game.

The overall conditional reuse and fallback recommendation is recorded in [Engine Reuse ADR](../planning/Engine_Reuse_ADR.md). The candidate was not locally tested, and its documented scenario checkpoint was not reproduced here.

## Repository verification follow-up (2026-11-27)

P00-06 added the repository's pinned Windows/Linux CI workflow and documented exact-SHA verification for the solo direct-to-main process. The workflow passed on implementation commit `9de61f714a96cf7f06ddccf89f08de21956aeaae` (run [45946111443](https://github.com/Thomas-Austad/cna-main/actions/runs/45946111443)) and the subsequent evidence commit `a7065eb25720c17439e4d743561c7aae07027fc8` (run [45956151024](https://github.com/Thomas-Austad/cna-main/actions/runs/45956151024)); both Windows and Ubuntu jobs succeeded.

Those jobs validate repository traceability, rights inventory, issue drafts, lint, formatting, and configured source-independent tests. They do not execute CNA Agent Sim. Its absent tracked license remains the reason the candidate was not run or reused. The exact SHA and CI result for this P00-04 evidence follow-up will be recorded in the issue's completion comment after the workflow finishes.

Local checks for this follow-up passed: `python scripts/traceability.py validate` (145 task/issue links; 1,736 source cases), `python scripts/rights_inventory.py validate` (24 components), `python scripts/cna_backlog.py validate` (145 drafts), and `python -m pytest scripts/` (30 passed). The full local suite includes tests that read the extracted, untracked `vendor/cna` directory; that result does not verify its provenance against the missing source archive. Clean-checkout CI therefore continues to run only the source-independent tests.
