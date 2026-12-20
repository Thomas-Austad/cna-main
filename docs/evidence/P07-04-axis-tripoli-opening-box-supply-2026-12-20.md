# P07-04 — Axis Tripoli opening box supply

## Scope and source basis

Baseline public `main` was `025a1f0f80b8b0cbdcd0a8b9565e6685f2421b0d`.
This slice adds exactly one source-declared starting-stock group to the existing
Graziani's Offensive Land-only setup contract. In the pinned
`vendor/cna/data/scenarios/grazianis-offensive.json`,
`/abstractions/air_and_logistics/replaces/axis/supply/4` has the exact row
`placement: {box: tripoli}`, `kind: supply-unit`, `count: 8`, `ammo: 5`, and
`fuel: 60`. It is a fixed opening stock row, not an arrival, convoy, transport,
or player allocation.

The restated Land-only rule in
`vendor/cna/rules/95-abstract-logistics-and-air.md` §32.11 says Tripoli–Tunisia
boxes hold any number of supply counters. This is distinct from §32.11's
five-counter major-city and three-counter other-hex limits, and from supply-dump
capacity rules. `vendor/cna/data/schema/scenario.schema.json` declares `tripoli`
as a valid `placement.box` value. The resolver and runtime represent the destination as
`location_kind: holding-box`, `location_id: tripoli`, and off-map terrain; it is
not a map cell. Only this exact scenario, mode, Axis row and box are supported.
The Tripolitania box and all other box/ranged/dummy/arrival rows remain outside
this adapter.

## Implementation and compatibility

The starting-supply sub-schema advances to v4. It emits eight distinct
owner-qualified inventory identities with their exact 5-ammo/60-fuel payload,
source-row pointer, group ordinal, and scenario/place/map bundle digests. Python
recomputes the result from the pinned source and the Rust runtime validates the
tagged holding-box form, complete eight-member group, side, selected scenario
and mode, and source binding. Map-cell coverage omits this box, while ordinary
hex stock retains its normal limits.

For an existing v3 contract, an explicit compatibility projection reconstructs
the prior named-city/CW stock contract without adding the new Tripoli group.
Existing older supply schemas also retain their former serialized `location`
shape. Reopening old saves does not silently create opening stock.

## Verification

- `cargo test --locked --manifest-path runtime/Cargo.toml --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle -- --exact` — passed after the final client/parser changes; one compiled integration test. It verifies the actual real-source setup, 20 unique initial stock identities (14 Axis, six Commonwealth), exact Tripoli group, separate-process reopen, tagged owner view, box not counted as a map cell, tampered wrong-box/city, duplicate and wrong-owner snapshots rejected without rewriting bytes, and a legacy v3 contract reopening without Tripoli stock.
- `cargo test --locked --manifest-path runtime/Cargo.toml` — 35 passed, including all 12 compiled source-bound session tests. The full suite passed before the final tightening that preserves the pre-existing five-counter bound for grouped on-map stocks; the focused compiled integration above was rerun after that change.
- `python -m pytest -q scripts/test_setup_contract.py scripts/test_table_manifest.py` — 36 passed. Ruff lint and format checks passed for the changed Python files.
- Rust `cargo fmt --all -- --check`, Clippy with warnings denied, and `cna-headless --self-test` passed. Client `npm run test:views` passed (16 tests), and `npm run build` passed using the locally available Node 24.22.3/npm 11.19.1. The repository-pinned Node/npm version is the CI check.
- `python scripts/traceability.py validate`, `python scripts/spi_trace_audit.py --check`, `python scripts/rights_inventory.py validate`, and `python scripts/cna_backlog.py verify-source` passed. Exact-SHA hosted Windows/Ubuntu CI results are recorded after publication and log inspection.

This adds one typed opening stock group. It does not resolve all opening stock,
setup choices, full setup, Start, or a playable turn.
