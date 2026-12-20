# P07-02 — Axis fixed named-city opening supply

## Scope and source basis

Baseline public `main` was `423868451d2d171073032f5044614ca95a6c1f5a`.
This slice covers only fully specified, source-fixed Axis supply rows in
Graziani's Offensive Land-only setup:

| Source place | Pinned map hex | Units | Ammo each | Fuel each |
| --- | --- | ---: | ---: | ---: |
| Tobruk | C4807 | 3 | 15 | 50 |
| Bardia | C4321 | 2 | 10 | 40 |
| Benghazi | A4827 | 1 | 10 | 10 |

The rows are under the pinned scenario's
`/abstractions/air_and_logistics/replaces/axis/supply` array and cite
`CNA1979:60.92`. `data/map/places.json` maps each place to its unique hex and
classifies each as `major-city`; `data/map/hexes.json` independently contains
those hex IDs with matching `major-city` terrain and settlement. Restated
`vendor/cna/rules/95-abstract-logistics-and-air.md` §32.11 sets the ordinary
major-city limit at five supply units. Counts three, two, and one are within
that limit, so the resolved records carry no forced setup exception.

Derna remains unresolved because its source row omits the ammunition field.
Tripoli remains a typed holding-box case outside this map-city adapter. The
ranged Axis dumps, dummy groups, and other source rows are not promoted or
counted as fixed stock by this change.

## Implementation and compatibility

The hotseat initial-supply sub-schema advances to v3. For this exact selected
scenario and Land-only mode, it derives one regular-supply inventory record per
source counter, with stable owner-qualified IDs and the exact source row
pointer. The records bind to the verified scenario, named-place and map ledger
digests. Existing capacity, replay, source-bound contract, and side-scoped view
validators remain in use. Coverage and Start eligibility remain false.

Schema-v2 v10 contracts remain accepted through an explicit legacy path. A
compiled regression initializes and reopens that contract with its former six
Commonwealth units and does not add any of the new Axis units. The older schema-v1
v10 compatibility case also remains exercised.

## Verification

- `cargo +1.100.1 test --manifest-path runtime/Cargo.toml --locked --offline --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle -- --exact` — passed; one compiled integration test. It checks both owner views, exact source/map-derived Axis values, unique inventory identities, a separate-process open, wrong-location/wrong-owner/duplicate snapshot rejection without rewriting bytes, schema-v2 legacy replay, and a blocked Start attempt.
- `cargo +1.100.1 clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.
- `cargo +1.100.1 fmt --manifest-path runtime/Cargo.toml --all -- --check` — passed.
- `/tmp/cna-ci-venv/bin/pytest -q scripts/test_setup_contract.py` — 32 passed.
- `/tmp/cna-ci-venv/bin/ruff check scripts/setup_contract.py scripts/test_setup_contract.py` and `ruff format --check` on both files — passed.
- `python3 scripts/cna_backlog.py verify-source` — 1,587 pinned source files verified.
- `python3 scripts/traceability.py validate`, `python3 scripts/spi_trace_audit.py --check`, and `python3 scripts/rights_inventory.py validate` — passed after refreshing only the SPI golden's normalized trace-register digest; its 1,736-case summary, source badges and omissions were unchanged.
- Hosted exact-SHA Windows/Ubuntu CI: to be recorded after publication and log inspection.

This slice does not resolve all starting supply, other setup choices, full
stack legality, or Start prerequisites, and does not claim a playable turn.
