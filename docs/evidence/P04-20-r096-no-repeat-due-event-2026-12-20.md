# P04-20 — R-096 no-repeat due-event receipt

## Scope

Baseline public `main`: `dbe8c5bc604c268648744bcea7eb097ee9a33725` (the preceding exact-SHA Windows/Ubuntu run was green). This increment connects the existing source-verified opening-arrival cross-check to the existing durable scheduled-effect boundary. It does not add a game clock, Start path, or alternate schedule store.

## Behavior

- The adapter accepts only a freshly verified hotseat contract, the replayed session state saved under that exact contract, the matching content bundle, and one exact schedule event derived by the existing source verifier.
- Before recording anything, it checks the event's R-096 ruling, owner, unit, fixed opening requirement and location against the source contract and persisted session policy/record. An unrecorded or conflicting opening placement is refused.
- The adapter constructs a zero-delta scheduled effect at the source-declared turn/stage and sends it through the existing `apply_scheduled_effect` transaction. The ordinary due-position and entity checks still apply. The stable event ID is the durable request ID, so a repeat after replay returns the existing duplicate receipt.
- The compiled integration test dynamically reads the pinned Graziani Land-only scenario. It records the actual fixed opening requirement through the compiled hotseat command, reopens that setup save in a separate process, and loads/replays it under the verified contract. It then reconstructs an isolated test due-state at the exact source-declared event position, with the already-present unit and a synthetic resource sentinel. The no-op receipt leaves both values unchanged, persists once, and returns `Duplicate` on repeat after schedule-state replay. Forged event ID, early clock, unrecorded placement, unbound policy and mismatched bundle reject without publishing a due-stage generation; the existing compiled test also verifies wrong side/value and mode/source mismatches leave the setup save unchanged.

## Verification

- Final focused compiled integration: `cargo test --manifest-path runtime/Cargo.toml --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle --locked --offline -j 1 -- --exact` — **1 passed** (169.47 seconds).
- Full runtime all-targets suite: `cargo test --manifest-path runtime/Cargo.toml --all-targets --locked --offline -j 1` — **32 passed**. This was before a later test-only tightening of rejection-message assertions; the final focused test above passed after that tightening.
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check`, `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings`, and `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed.
- Repository checks passed: `python scripts/traceability.py validate` (145 links / 1,736 cases), `python scripts/spi_trace_audit.py --check` (39 references / 0 unclassified), `python scripts/rights_inventory.py validate` (28 components), `python scripts/cna_backlog.py verify-source`, `python scripts/cna_backlog.py validate`, `python scripts/content_bundle.py --check`, and `python scripts/source_quarantine.py --check`.
- The targeted governance pytest command was not runnable because this environment has no `pytest` module; no Python packages were installed. The direct repository validators listed above passed.
- Exact-SHA Windows/Ubuntu CI for the resulting commit remains to be run.

## Limits

The due-stage state exists only in an isolated acceptance test. No game clock was advanced and no event was applied to the actual incomplete scenario save. The actual setup remains partial and Start-ineligible; GT65 was not reached. This is not complete P04-20/#56 acceptance or a playability claim. The previous availability projection remains `not_applied` in the actual opening-session view.
