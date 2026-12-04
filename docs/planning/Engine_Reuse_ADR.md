# Engine reuse decision (P00-03 / P00-04)

## Status

**Provisional recommendation; exact stack selection remains P00-07.** This decision records the evidence-based reuse direction and fallback so work can continue without beginning a competing engine prematurely. It does not approve distribution, resolve rights questions, or authorize changes to the source snapshot.

## Context

The product requires deterministic, source-traceable Land, Air, and Logistics rules; all nine scenarios and four module combinations; offline hotseat; private multiplayer; and rules-constrained AI. Root `AGENTS.md` proposes a pure Rust simulation engine, typed JSON import, React/TypeScript UI, Canvas/WebGL rendering, SQLite storage, and later Tauri packaging. P00-03 audited the MIT-licensed `basmith7/cna-engine`; P00-04 audited `glassparency.bsky.social/cna-agent-sim`.

## Decision

1. **Do not adopt either candidate as a complete drop-in game.** Both are incomplete against the product target.
2. **Do not use `basmith7/cna-engine` as the current reuse candidate.** Its audited `vendor/cna` gitlink `d4fa30aaba400ea3a199aa20569b94c628dbb413` still cannot be resolved, while P00-02 has restored a different verified source commit/tree. Its Land-only coverage also falls short of the product target, and no project-approved local Rust toolchain is available for an independent build. Reconsider only after its exact data pin is recovered and independently checked against the project's source snapshot.
3. **Reject `cna-agent-sim` as a code-reuse candidate for now.** Its tracked tree has no license or copying notice, so there is no evidenced permission to run or incorporate it. Its 4/18 Operations Stage journal, no-op workflow leaves, and incomplete rules also do not satisfy historical scenario acceptance. Keep its design and provenance approach as read-only research references only.
4. **Current fallback candidate:** use a clean-room Rust pure simulation core and typed import from the now hash-verified source JSON/restated rules. P00-07 must still select exact versions and supporting UI/storage/package choices before engine implementation begins. This records the fallback direction; it is not a final stack lock-in or authorization to start implementation early.

## Evidence and conditions

- `docs/evidence/P00-03-engine-reuse.md` records the candidate's MIT notice, Cargo lock, Rust workspace, actual state/order boundary, six ruling-switch matches, exact-revision upstream CI, incomplete Air/Logistics coverage, and unresolvable `vendor/cna` gitlink.
- `docs/evidence/P00-04-agent-sim.md` records the second candidate's immutable revision, no-license finding, Node/NPM/Nix locks, 14 source SHA-256 entries, deterministic event/replay architecture, first-turn no-op harness, and documented 4/18 historical progress.
- P00-02 now verifies and imports source commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. This does not recover the candidate's distinct `d4fa30aaba400ea3a199aa20569b94c628dbb413` gitlink; GitHub still returns 422 for that commit. Neither candidate establishes compatibility with the verified project snapshot.
- P00-05's technical component inventory is updated from the verified archive. The owner has moved human rights/title and distribution review to a mandatory pre-release gate, so the unresolved 14-WOFF2 subset identity remains excluded from game packages and does not by itself block bounded private engineering.
- `P00-06` added project CI and documented exact-SHA verification for the solo direct-to-main closure gate. Branch protection/security settings remain unchanged; direct-to-main work continues only while the verified repository permits it. See `docs/evidence/P00-06-ci-traceability.md` for the verified Windows/Linux runs.

## Consequences

- No engine source code was copied or imported by P00-03/P00-04.
- P00-02 is complete. P00-05 remains open for external rights/title and distribution review. P00-07 private preparation may proceed when its closed P00-03/P00-04 prerequisites and the recorded P00-05 private-readiness evidence are verified; this does not pass G0 or satisfy the pre-release human gate.
- P00-07 is still responsible for final stack and target-hardware selection. A future change to this conditional recommendation requires a new evidence-backed ADR revision and must not alter rule defaults silently.
