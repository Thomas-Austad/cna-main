# Engine reuse decision (P00-03 / P00-04)

## Status

**Provisional recommendation; exact stack selection remains P00-07.** This decision records the evidence-based reuse direction and fallback so work can continue without beginning a competing engine prematurely. It does not approve distribution, resolve rights questions, or authorize changes to the source snapshot.

## Context

The product requires deterministic, source-traceable Land, Air, and Logistics rules; all nine scenarios and four module combinations; offline hotseat; private multiplayer; and rules-constrained AI. Root `AGENTS.md` proposes a pure Rust simulation engine, typed JSON import, React/TypeScript UI, Canvas/WebGL rendering, SQLite storage, and later Tauri packaging. P00-03 audited the MIT-licensed `basmith7/cna-engine`; P00-04 audited `glassparency.bsky.social/cna-agent-sim`.

## Decision

1. **Do not adopt either candidate as a complete drop-in game.** Both are incomplete against the product target.
2. **Keep `basmith7/cna-engine` as the conditional reuse candidate for the rules core.** Its MIT code license, Rust simulation architecture, deterministic command/state handling, and passing upstream CI fit the proposed core. Extend/fork only if P00-02 restores and verifies its exact `vendor/cna` source pin, a local toolchain can run its tests, and a source-mapped gap plan shows that Air, Logistics, module combinations, and scenarios can be implemented without changing rule fidelity. Do not merge or copy code before those gates.
3. **Reject `cna-agent-sim` as a code-reuse candidate for now.** Its tracked tree has no license or copying notice, so there is no evidenced permission to run or incorporate it. Its 4/18 Operations Stage journal, no-op workflow leaves, and incomplete rules also do not satisfy historical scenario acceptance. Keep its design and provenance approach as read-only research references only.
4. **Fallback if the cna-engine source pin cannot be recovered:** use the project-proposed clean-room Rust pure simulation core and typed import from the hash-verified source JSON/restated rules. P00-07 must select exact versions and supporting UI/storage/package choices before engine implementation begins. Do not start a second engine before that gate.

## Evidence and conditions

- `docs/evidence/P00-03-engine-reuse.md` records the candidate's MIT notice, Cargo lock, Rust workspace, actual state/order boundary, six ruling-switch matches, exact-revision upstream CI, incomplete Air/Logistics coverage, and unresolvable `vendor/cna` gitlink.
- `docs/evidence/P00-04-agent-sim.md` records the second candidate's immutable revision, no-license finding, Node/NPM/Nix locks, 14 source SHA-256 entries, deterministic event/replay architecture, first-turn no-op harness, and documented 4/18 historical progress.
- The two candidate repositories do not establish compatibility with the absent locally expected source archives. `P00-02` remains required before pinning or implementing from candidate data.
- `P00-05` must complete the source and asset rights inventory. Public distribution remains blocked pending human rights and naming review.
- `P00-06` added project CI and documented exact-SHA verification for the solo direct-to-main closure gate. Branch protection/security settings remain unchanged; direct-to-main work continues only while the verified repository permits it. See `docs/evidence/P00-06-ci-traceability.md` for the verified Windows/Linux runs.

## Consequences

- No engine source code was copied or imported by P00-03/P00-04.
- The next eligible work is P00-05 rights inventory; P00-02 remains blocked on the exact archive files.
- P00-07 is still responsible for final stack and target-hardware selection. A future change to this conditional recommendation requires a new evidence-backed ADR revision and must not alter rule defaults silently.
