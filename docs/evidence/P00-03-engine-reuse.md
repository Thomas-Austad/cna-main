# P00-03: cna-engine reuse audit

- Issue: https://github.com/Thomas-Austad/cna-main/issues/3
- Audit date: 2026-11-26
- Candidate: [`basmith7/cna-engine`](https://github.com/basmith7/cna-engine), immutable audited revision `e6f2de4428b294604a456695cd4c7d6ed56231e1`.
- Candidate status: public and archived; default branch `main` at the audited revision.

## Evidence reviewed

The candidate is referenced by the pinned source guidance in `vendor/cna/AGENTS.md`: the engine reads this repository as a `vendor/cna` submodule, and ruling option numbers/defaults must stay aligned. The candidate's own `AGENTS.md`, workspace manifest, lockfile, license, ruleset implementation, game state, scenario tests, missing-rule inventory, CI workflow, and GitHub issue search were inspected at the immutable revision above.

| Question | Observed evidence | Result |
|---|---|---|
| License | Candidate `LICENSE` contains the MIT grant and notice requirement; workspace `Cargo.toml` declares `license = "MIT"`. | Code is MIT-licensed in the inspected repository. Preserve its notice if any code is later reused. This is not a project-wide rights approval; the rules/data submodule has separate terms. |
| Dependency pinning | `Cargo.lock` is present (Git blob `0b13d5533584efa4a5bb6e5a8096f92f18bffa84`, 76,637 bytes). Workspace uses resolver 3, Rust edition 2024, and eight crates: `cna-data`, `cna-rules`, `cna-probe`, `cna-game`, `cna-play`, `cna-web`, `cna-embed`, `cna-server`. | Dependency versions are locked. Cargo was not available locally, so no offline resolution/build was run. |
| Rules source pin | `.gitmodules` points to `https://github.com/basmith7/cna.git`; the audited candidate tree records gitlink `d4fa30aaba400ea3a199aa20569b94c628dbb413`. On 2026-12-04 the GitHub commit endpoint again returned `422 No commit found` for that SHA. P00-02 has since verified the project archive at SHA-256 `f0a25bd6f2f5228184ecfe3571e914daeae97a33708199a9bc57722c6a6c931e`, importing upstream commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. | The project source snapshot is now reproducible, but it does not restore the candidate's different `d4fa...` gitlink. Do not claim the candidate was tested against or is compatible with the current `c876...` source tree. |
| Architecture and behavior | Source is split into data, rules, probe, game, CLI/play, WASM/web, embed, and server crates. In `crates/cna-game/src/state.rs`, `apply` is documented as the sole state mutation path; an order is validated before mutation/logging, and rejected orders leave state unchanged. State includes typed pending decisions and seeded game RNG. `crates/cna-game/src/scenarios.rs` has a test that sets up every source scenario and plays its first turn. | This is a substantive deterministic Land rules engine, not only a viewer. The scenario test is a setup/first-turn smoke test, not proof of full scenario completion or full-system fidelity. |
| Supported rules | The candidate README identifies itself as a Land Game rules core. `NOT_SIMULATED.md` explicitly leaves many rulings without a switch, including Air Game, Logistics Game, and abstract Air/Logistics procedures. The code has partial supply, air-lift, fleet, construction, and breakdown modules; these do not establish complete original Air and Logistics modules. | Does not meet the full Land + Air + Logistics target as-is. Further conformance and implementation work would be substantial. |
| Issues | GitHub issue search (`repo:basmith7/cna-engine is:issue`) found one issue, #86 Dependency Dashboard, closed; no open issues were returned. The repository is archived. | No active upstream issue queue is available for continued development. |

## Ruling switch cross-check

The candidate `crates/cna-rules/src/ruleset.rs` exposes six switches. Its option values and defaults were compared with the `## Decision` option numbers in the current extracted `vendor/cna/rulings/` files. All six defaults match. The candidate also contains a test that compares every default to the pinned source Decision; the candidate's exact-revision Actions run passed that test as part of `cargo test`.

| Ruling | Candidate options | Candidate default | Current source Decision | Match |
|---|---|---:|---:|---|
| R-001 | 1, 2 | 1 | 1 | yes |
| R-009 | 1, 2 | 1 | 1 | yes |
| R-011 | 1, 2 | 1 | 1 | yes |
| R-012 | 1, 2, 3 | 2 | 2 | yes |
| R-015 | 1, 2, 3 | 2 | 2 | yes |
| R-018 | 1, 2, 3 | 2 | 2 | yes |

This comparison covers the six switches the candidate implements; it does not imply that its remaining rulings or mechanics are implemented.

## Build and test evidence

The 2026-12-04 local environment still has no `cargo` or `rustc`; project workflow requires an approved toolchain setup task before attempting a candidate build, so no global toolchain was installed. Therefore `cargo test --offline` and a local legal-turn run remain unmeasured. Candidate Actions run [42709113911](https://github.com/basmith7/cna-engine/actions/runs/42709113911) completed successfully on the exact audited commit. Its `test`, `server`, and `web` jobs passed, including formatting, Clippy, Rust tests, probe checks, WASM checks, server database tests, and browser/multiplayer Playwright tests. This is evidence about the candidate revision only, not this repository's CI or compatibility with the now-verified `c876...` source tree.

## Assessment for the next decision

Do not adopt this archived repository as the complete game engine or merge code. The MIT code license is compatible in principle with notice retention, but the candidate is Land-only and its rules submodule pin remains unresolvable and differs from the verified project source commit. Local compilation is also unavailable without a later approved Rust toolchain. The P00-03 recommendation is therefore to move away from this candidate and use the already documented clean-room Rust core as the fallback candidate; P00-07 still owns final stack and version selection. No source files, rules, or defaults were changed by this audit.

## Current blockers and next actions

- The project archive and current source tree are now verified by P00-02, but the candidate's separate `d4fa...` submodule commit still returns GitHub API 422. Reconsider candidate reuse only if that exact pin is recovered and compared with the project snapshot.
- Candidate-local `cargo test --offline` and legal-turn execution remain unmeasured because no project-approved Rust toolchain is installed; obtain one in a later approved toolchain setup task before any future candidate evaluation.
- This audit records the candidate rejection and clean-room fallback for P00-07. Do not begin engine implementation or treat the fallback as the final stack selection until P00-07 and the remaining human gates are satisfied.
