# P07-01/#86 — Commonwealth together-supply placement choice — 2026-12-20

## Scope

Public baseline: `49add8ff9939367e23c63a200e0fccefdfc152de` (`main`, matched
`origin/main` before editing). This partial increment supports one explicitly
authored Commonwealth regular-supply placement row for Graziani's Offensive,
Land-only. It is cross-referenced to P07-03/#88 because the selection uses the
existing side-scoped setup handoff. Issues #86 and #88 remain open; no issue
was changed.

## Source interpretation

- The verified scenario contract locates the row at
  `/abstractions/air_and_logistics/replaces/cw/supply/2`. It is a three-counter
  regular-supply group and preserves the source's per-counter load and
  `together` requirement. The next row and dummy supply are separate.
- SPI §59.2 permits an owner choice only within the applicable stacking limit.
  §32.11 allows five supply counters in a major city hex and three in other
  hexes. R-189 applies §59.65's forced overfill allowance only to source-forced
  setups; this row is a player choice and receives no overfill.
- The pinned map/place bundle supplies actual cells and settlement classes.
  `vendor/cna/data/README.md` states that columns increase eastward. Thus a
  qualifying option must be on sheet D and have a column strictly below the
  column in D3714. A location is offered only when the group plus already
  fixed supply occupancy fits the capacity for that cell.
- No additional terrain rule or general board legality is inferred here.

## Implementation and verification

The producer derives the candidate list from the source row and verified
scenario, map, place and bundle bytes. The runtime rechecks the typed contract,
map membership, settlement and capacity before adding the location to the
existing setup requirement policy. A player records one offered value through
`source-hotseat-record`; replay and the side-scoped view expose it only to the
Commonwealth owner. This stores the choice against the complete source group;
it does not instantiate a playable board or alter the separate fixed supply
stock.

- `scripts/test_setup_contract.py::test_hotseat_player_supply_group_options_are_source_complete_and_atomic`
  independently reconstructs the candidate set from the row, fixed supply
  occupancy and map. It also reseals an edit that adds D3714 and confirms the
  verifier rejects it. Odd/even row boundary cases confirm the result matches
  the map's staggered numbering convention.
- `scripts/test_setup_contract.py::test_hotseat_player_supply_group_options_exclude_fixed_capacity_conflicts`
  uses an invented fixture to verify a destination is excluded when fixed
  occupancy plus the group exceeds the supply cap.
- `runtime/tests/source_bound_session.rs::compiled_hotseat_records_and_reopens_the_commonwealth_together_supply_choice`
  runs the compiled producer and setup commands. It checks an offered Map D
  location, rejects wrong-side, wrong-sheet, equal-boundary, east-of-boundary,
  repeated and stale commands without changing saved bytes, reopens in a fresh
  process, checks owner-only visibility, confirms fixed stock is unchanged,
  and confirms Start remains rejected.
- `runtime/tests/source_bound_session.rs::compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle`
  verifies the new requirement through the existing two-side contract, view,
  replay and redaction path.
- `client/test/hotseatSideView.test.mjs` covers the pending reason and accepts
  the actual large candidate-list size; removing the required pending reason
  is rejected.

Local results: locked offline runtime suite **35 passed**; source-contract
pytest **31 passed**; CI-selected repository pytest **96 passed**; client view
tests **15 passed**. Ruff and Rust formatting, Clippy with warnings denied,
headless self-test, source verification, traceability, frozen SPI audit, rights
inventory, content-bundle checks and `git diff --check` passed. The first
complete runtime run found one neighboring fixed-group test whose expected
requirement count omitted the new choice. Its count was corrected, its focused
test passed, and the complete runtime suite then passed.

## Limits

This is a CLI-recorded choice, not a browser selection control or rendered
board. Candidate derivation accounts for fixed supply already occupying a
cell, but this slice does not enforce cumulative capacity between this choice
and another future discretionary group. The command records the choice; it
does not yet create active supply units on a playable board. Other setup rows,
full terrain/stacking legality, complete setup coverage, Start and turn entry
remain blocked or unverified. Exact-SHA Windows/Ubuntu CI is pending for the
implementation commit and must be checked before claiming completion. The
local Node/npm versions are below the versions pinned by `client/package.json`,
so the production client build was not run locally; its parser tests passed.
