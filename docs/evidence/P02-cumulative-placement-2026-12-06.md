# Cumulative placement guard — 2026-12-06

## Scope

This source-neutral runtime increment adds an event-sourced cumulative placement guard. The pre-change formation validator checked a single rooted snapshot and its caller-supplied tally; it did not accumulate contributions from separate placement events into a shared destination limit. Inventory-transfer capacity checks use a different balance model and do not establish unique placement identity.

The new API accepts opaque unit, side, destination, and shared-scope IDs. Callers provide each positive contribution and the scope limit. Replay verifies globally unique unit placement, scope consistency, checked cumulative arithmetic, and the shared limit. The module derives no game rule, legal destination, contribution, or limit.

## Independent expected-value case

The compiled synthetic entrypoint records two distinct placements in one scope with contributions 2 and 3 under a caller-supplied limit of 6. Reopening the save must reproduce both records and total 5. A third contribution of 2 and a second placement for an already recorded unit are each rejected before publication; the in-memory state, save bytes, and generation count remain unchanged.

## Verification

Baseline public `main`: `383c4a97952fd60d86d1cb4a02fa2958ada29da8`.

Using the repository-pinned Rust 1.100.1 toolchain and the existing offline crate cache:

- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check` — passed.
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline` — passed: 16 library tests, 1 compiled headless entrypoint test, 3 save migration tests, and 1 schedule integration test.
- `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed; the executable exercised the file-backed cumulative placement and rejection cases.
- `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.
- `cargo fmt --manifest-path engine/Cargo.toml --all -- --check`, `cargo test --manifest-path engine/Cargo.toml --locked --offline`, and `cargo clippy --manifest-path engine/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed; 34 engine tests.

A separate, disposable private worktree rebound the already-validated private placement path to this shared reducer. Its existing compiled acceptance regression passed, including cumulative rejection and save preservation. No private source files, identifiers, fixture values, or outputs are included here.

No source data, scenario-specific identifiers, assets, or third-party content were added. This generic fixture does not verify scenario placement rules or game setup acceptance. The feature commit `3951b03f65aebf6ce0485b683219d13afa2783dc` was pushed directly to `main`; its first exact-SHA Actions run [47645373890](https://github.com/Thomas-Austad/cna-main/actions/runs/47645373890) was in progress when checked. No CI pass is claimed.
