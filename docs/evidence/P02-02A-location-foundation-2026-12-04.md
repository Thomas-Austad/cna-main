# P02-02A unit location foundation — 2026-12-04

- Parent: [#19 — P02-02](https://github.com/Thomas-Austad/cna-main/issues/19), remains open.
- Current source-neutral baseline before this stage: public `main` at `8fb92eb987d84cf4432ba1c4f0159d1de705543b`; exact-SHA Actions run [47422743297](https://github.com/Thomas-Austad/cna-main/actions/runs/47422743297) passed on Windows and Ubuntu.
- Stage prerequisites: closed P01-01 through P01-06 and P01-08, plus verified P01-07A, P01-09A and P01-10A artifacts. The stage relies on the verified catalog, typed quarantine and deterministic bundle boundaries, not on the unfinished runtime portions of #14, #16 or #17.
- Full P02-02 retains its original dependencies on P01-01 through P01-10. No dependency for P02-03 or later is changed.

## Bounded implementation

`engine/src/entities.rs` models a unit's position as a single tagged state: at a typed hex/holding-box/ship-base/air-base/pool node, in transit between two typed nodes, destroyed, withdrawn or captured by a typed side ID. The constructor rejects a transit edge whose endpoints are equal. Since `UnitState` contains exactly one `UnitLocation`, an entity cannot simultaneously be on-map and in-transit. Unknown or conflicting serialized location fields fail closed.

Synthetic serialization fixtures in `engine/tests/entities.rs` enumerate the expected tagged JSON independently, round-trip each node kind, test transit and terminal states, reject a conflicting map-plus-transit payload, and confirm duplicate runtime IDs leave the old unit in place.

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

This validates shape and stable identity only. It does not resolve a node against a source map, validate a scenario's entity references, encode a game movement rule or load Graziani's setup. The `cw`/`it`/`de` meanings and every unresolved source value remain untouched. This stage is not complete P02-02, does not unlock P02-03 onward, and makes no G2 or playable claim.
