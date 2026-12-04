# P01-07 scheduled-effect checkpoint

This is a partial, source-neutral runtime checkpoint for issue [#14](https://github.com/Thomas-Austad/cna-main/issues/14). It does not complete the issue or claim that any original game schedule has been applied.

## Eligibility and boundary

The rated-input guard currently has no production calculation caller: its only code references are engine unit tests and the private quarantine smoke. No authoritative game rating consumer was eligible to wire without changing content or guessing a rule.

The live P02 graph continues to gate game entities behind full P01 prerequisites: P02-01 through P02-04 require P01-01 through P01-10. Issues #14, #16, #17 and #18–#21 are still open. Therefore this checkpoint uses no source schedule, game entity definition, or game-rule value. It tests the reusable state-change boundary with a synthetic entity map.

## Implemented behavior

`runtime/src/schedule_application.rs` accepts a caller-supplied stable schedule ID, exact turn/operations-stage coordinate, synthetic entity ID and signed delta. It checks the scheduled position against the state clock, requires a known entity, applies the change transactionally, records the applied schedule ID, and derives a stable durable request ID from that schedule ID. The same request and payload replay as a duplicate without a second publication. Reusing the ID with different content, an unknown entity, an incorrect time, or integer overflow is rejected. Saves replay through the same reducer and invariant check.

The module reads no files and adds no dependency. The integration test uses only a synthetic entity and values. The independent fixture expects its value to change from 2 to 6 once; the duplicate delivery leaves it at 6. Rejected requests leave state, version, event sequence, serialized save, committed disk snapshot and replay unchanged.

## Verification

On the private development tree, `cargo fmt --all -- --check`, `cargo test --locked` (11 runtime tests), and `cargo clippy --locked --all-targets -- -D warnings` passed. The new test is `runtime/tests/schedule_application.rs::scheduled_effect_is_due_validated_exactly_once_and_replayable`.

From clean public baseline `012ef32da66e3a4ec01ded459c4fc5e679d2470d`, the candidate's local checks passed: runtime format, tests (8 total), clippy, the existing headless self-test, rights inventory validation, and traceability validation. The generic scheduler commit is `6b83d501571be883801de683d66f91ceff19a1fb`. Exact-SHA Windows and Ubuntu Actions passed on the resulting public head `71fb4cedc041f82f476db94612b561f4587fdc55` in [run 47400849601](https://github.com/Thomas-Austad/cna-main/actions/runs/47400849601). The issue remains open because this is a synthetic prerequisite slice.

## Acceptance still pending

This synthetic boundary does not parse the validated schedule catalog, execute source-derived arrivals/withdrawals/production, bind real entity IDs, or demonstrate exactly-once effects at original rule phases. Those behaviors and valid real entity references remain part of #14's original acceptance. No source conflict is resolved, no rule default is chosen, and no issue or gate is closed.
