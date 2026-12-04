# P02-01A typed unit identity foundation — 2026-12-04

- Parent: [#18 — P02-01](https://github.com/Thomas-Austad/cna-main/issues/18), remains open.
- Current source-neutral baseline before this stage: public `main` at `8fb92eb987d84cf4432ba1c4f0159d1de705543b`; exact-SHA Actions run [47422743297](https://github.com/Thomas-Austad/cna-main/actions/runs/47422743297) passed on Windows and Ubuntu.
- Stage prerequisites: closed P01-01 through P01-06 and P01-08, plus verified P01-07A, P01-09A and P01-10A artifacts. P01-07A is schedule catalog validation; P01-09A is a source conflict inventory and typed quarantine; P01-10A is deterministic bundle identity and update/migration CI. The stage does not require the still-open full #14, #16 or #17 acceptance.
- Full P02-01 remains dependent on all original P01-01 through P01-10 tasks. Its complete identifier domains, `cw`/`it`/`de` domain mapping, quantities, rounding and boundary rules are not unlocked or claimed by this stage. P02-03 and later tasks keep their original prerequisites.

## Bounded implementation

`engine/src/entities.rs` adds opaque, separately typed synthetic foundation IDs for unit definition, runtime unit, side, nation, hex and non-hex location node. Constructors and deserialization reject empty values, edge whitespace and control characters without rewriting identifiers. Side and nation remain different Rust types; this code does not map a country to a side or import source IDs. `UnitState` accepts only these validated IDs and one tagged location value. `UnitRegistry` rejects duplicate runtime IDs without replacing the existing unit.

The expected serialization is frozen as a literal JSON object in `engine/tests/entities.rs`; tests also exercise invalid construction/deserialization and duplicate insertion. All identifiers are synthetic and independent of the pinned game data.

## Verification

The locked Rust toolchain is `1.100.1`, using the existing isolated `/tmp/cna-rustup-home` and `/tmp/cna-cargo-home` environment.

- `cargo test --locked --test entities`: 7 passed, all synthetic.
- `cargo test --locked`: 32 passed across the engine; no source-derived entity fixture was used.
- `cargo fmt -- --check`: passed.
- `cargo clippy --locked --all-targets -- -D warnings`: passed.
- `python scripts/cna_backlog.py validate`: 145 issue drafts structurally valid; staged edges validated.
- `python -m pytest scripts/test_cna_backlog.py -q -p no:cacheprovider`: 11 passed.

Exact-SHA Windows/Ubuntu Actions evidence is added to the progress record after push.

## Limits

No scenario, unit table, game-source fixture, nationality mapping, balance, weapon/aircraft/phase/player ID, spatial graph membership, combat rule or save integration is implemented. This stage is not a complete P02-01 acceptance, does not unblock later engine tasks, and makes no G2 or playability claim.
