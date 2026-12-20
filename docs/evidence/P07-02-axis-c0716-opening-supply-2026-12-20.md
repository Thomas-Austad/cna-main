# P07-02 — Axis El Qaqa opening supply

## Scope and source basis

This #86 slice starts from public `main` `245db09b045c9b8f0c0f2fe85f16b67f9c06025e` and covers one directly authored Graziani's Offensive Land-only opening stock row. The pinned scenario file `vendor/cna/data/scenarios/grazianis-offensive.json` has the exact source row at
`/abstractions/air_and_logistics/replaces/axis/supply/7`:

```json
{"placement":{"hexes":["C0716"]},"kind":"supply-unit","count":1,"ammo":20,"fuel":6}
```

`vendor/cna/data/map/places.json` maps `el-qaqa` to C0716 and classifies it as an oasis. `vendor/cna/data/map/hexes.json` identifies C0716 as a Map C clear hex with oasis settlement. Restated Land-only §32.11 sets a limit of three supply units in any non-major-city hex; the pinned place is an oasis, not a major city. The resolver totals other directly fixed supply-unit rows at C0716 before admitting this row and returns no record if that fixed total plus this unit would exceed three. C0716's resolved opening stock is one unit, so the normal cap is respected without a forced-setup exception.

Dummy groups remain unplaced and unresolved; this change does not decide whether a future dummy choice counts against the regular-supply cap. Ranged dumps, other optional stock, spending, and full setup completeness are also outside this slice.

## Implementation and compatibility

The source-bound initial-supply schema advances to v5. For the verified Graziani's Offensive Land-only contract, the producer emits one typed Axis regular-supply record with a stable ID, direct hex and named-place identity, exact load, normal supply limit, source-row pointer, and scenario/map/place digest bindings. The compiled validator accepts v5 and retains the earlier v4 holding-box schema. Python compatibility verification reconstructs the previous v4 contract exactly; reopening that version preserves its prior 20 stock records and does not add C0716.

## Verification

- `pytest -q scripts/test_setup_contract.py` — **32 passed** after the final compatibility change.
- `ruff check scripts/setup_contract.py scripts/test_setup_contract.py` and `ruff format --check scripts/setup_contract.py scripts/test_setup_contract.py` — passed.
- `cargo fmt --manifest-path engine/Cargo.toml -- --check` and `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check` — passed.
- `cargo test --manifest-path engine/Cargo.toml --locked --offline` — passed (engine tests).
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle -- --exact` — **1 passed** on the final C0716 code. It initializes the pinned scenario, checks 21 distinct initial stock records (15 Axis and six Commonwealth), verifies C0716's exact typed values and provenance, performs separate-process reopen, rejects a changed C0716 location without changing saved bytes, and reopens a v4 save without adding C0716.
- Rust engine/runtime Clippy with `--locked --offline --all-targets -- -D warnings`, plus `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed.
- `python scripts/cna_backlog.py verify-source`, `python scripts/cna_backlog.py validate`, `python scripts/traceability.py validate`, `python scripts/spi_trace_audit.py --check`, `python scripts/rights_inventory.py validate`, and `git diff --check` — passed. Traceability reported 145 task/issue links and 1,736 cases; the SPI audit reported 39 references and 0 unclassified cases; the rights inventory reported 28 components. The SPI golden update changes only the normalized trace-register digest.
- The full runtime suite was run before the final Python compatibility-dispatch fix. Its 11 other integration tests passed, and the v4 compatibility case failed because the verifier did not recognize the v4 schema projection. That dispatch was fixed and the compiled C0716/v4 integration above passed afterward; the full runtime suite was not rerun after the fix.
- Exact-SHA Windows/Ubuntu hosted CI is pending. The source-neutral code/evidence commit and both platform job logs must be checked before reporting CI completion.

This adds one fixed opening stock counter. It does not resolve the dummy groups or all starting supply, establish complete setup or Start eligibility, or claim a playable turn.
