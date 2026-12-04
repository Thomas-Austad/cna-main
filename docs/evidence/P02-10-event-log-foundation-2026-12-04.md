# P02-10 — generic event-log foundation checkpoint

This is a partial engineering checkpoint for issue [#27](https://github.com/Thomas-Austad/cna-main/issues/27), not issue completion or a G2 pass. It is source-independent: the code uses no game rules, source-derived game values, map content, or third-party game text. The tests use only a synthetic counter state.

## Implemented boundary

- A generic in-memory event store assigns monotonic event sequence numbers and transaction versions. Caller order is preserved.
- Request IDs are idempotent when the repeated request contains the same events; reuse with different events is rejected. Stale expected versions are rejected.
- Transactions reduce into a cloned candidate state. Reducer or invariant failure leaves the committed state, version, event sequence, and log unchanged.
- Canonical JSON state is hashed with SHA-256. Saved JSON has a strict schema version and records the initial state, current state, ordered transactions, sequence/version counters, and per-transaction hashes.
- Load replays the entire log from the saved initial state, checks event order and transaction versions, and rejects state/hash mismatch, unknown fields, sequence gaps, missing migrations, and unsupported future schemas.
- A deterministic, one-step-at-a-time migration registry is included and covered with a synthetic schema-0-to-1 fixture.

The store takes a caller-provided reducer and invariant callback and serializes to/from in-memory JSON strings. It does not write files, provide process-crash durability, connect to the phase or clock state, or define any game command semantics. In particular, it does not complete P02-10 save/replay integration for #22 or #24.

## Verification

Baseline: `45b28f302e1df84a905ac2d09ee67a7f0e3a7408`.

Commands run from `engine/` with the isolated Rust 1.100.1 toolchain:

- `cargo fmt --all -- --check` — passed.
- `cargo test --locked` — passed: 2 unit tests, 8 clock tests, and 9 event-log tests; doctests passed with no cases.
- `cargo clippy --locked --all-targets -- -D warnings` — passed.
- `python -m pytest scripts/test_table_manifest.py -q -p no:cacheprovider` — 4 passed in the existing Python test environment.
- `python -m ruff check --isolated scripts/test_table_manifest.py` — passed.
- `python -m ruff format --isolated --check scripts/test_table_manifest.py` — passed.

The `sha2` dependency is pinned in `engine/Cargo.toml` and `engine/Cargo.lock`. Exact package notices for its full locked dependency closure are retained under `engine/licenses/` and listed in `engine/licenses/THIRD_PARTY.md`; the dependency is recorded in `docs/planning/Rights_Inventory.csv`. This is technical provenance, not legal clearance.

## Still pending

- Integrate the generic store with authoritative game state, phase/clock transitions, command validation, and the headless runner.
- Verify save/load/replay with actual engine state and cross-platform exact-SHA CI before closing #27 or #22.
- Keep #24 open; its source-derived phase patch remains a separate local change pending file-level public-use review.
- Keep parent issues #14, #16, and #17 and the human P00-05 title/rights/distribution review open.
