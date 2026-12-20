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
existing setup requirement policy. `source-hotseat-record` now writes the
setup choice and a separate typed `session.player-supply-group-promoted` event
in one durable transaction. The promotion is checked against the verified
requirement owner, selected location, source pointer and scenario/map hashes,
count, and per-counter load. It creates three distinct regular-supply
inventory identities at the selected hex. The side-scoped view exposes these
only to the Commonwealth owner; fixed opening stock remains unchanged.

The new state field defaults to empty when reading older saves. Replaying an
older `session.setup-recorded` event alone does not promote the group, and
opening an old record-only save does not add inventory automatically. The
session remains partial and Start remains blocked.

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
  process, checks the three distinct counters at the chosen hex with 40 ammo
  and 30 fuel each in the owner's view, checks the opposing view does not show
  them, confirms fixed stock is unchanged, rejects a tampered promotion count
  without changing the save, and confirms Start remains rejected.
- `runtime/tests/source_bound_session.rs::compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle`
  verifies the new requirement through the existing two-side contract, view,
  replay and redaction path.
- `client/test/hotseatSideView.test.mjs` covers the pending reason and accepts
  the actual large candidate-list size; removing the required pending reason
  is rejected.

At the earlier choice-only increment, the locked offline runtime suite passed
**35 tests**, source-contract pytest passed **31**, the CI-selected repository
pytest passed **96**, and client view tests passed **15**. Ruff and Rust
formatting, Clippy with warnings denied, headless self-test, source
verification, traceability, frozen SPI audit, rights inventory, content-bundle
checks and `git diff --check` passed. Those results predate the follow-up below;
follow-up Rust checks are recorded there.

## Limits

This remains a CLI-recorded setup choice, not a browser selection control or
playable board. The three counters are typed initial inventory in the partial
setup projection; no supply spending, movement, turn entry or other runtime
logistics is introduced. Candidate derivation accounts for fixed supply
already occupying a cell. Other setup rows, any future discretionary-group
interaction, full terrain/stacking legality, complete setup coverage, Start
and turn entry remain blocked or unverified. Exact-SHA Windows/Ubuntu CI must
still pass before claiming the public delivery complete.

## Follow-up — active starting inventory from the recorded choice

Baseline: public `main` `527efd07531b48f1128d1608908d188901e120ea`, matching
`origin/main` before this follow-up.

`source-hotseat-record` now commits the source-verified choice and a separate
promotion event atomically. Replayed promotions are compared with the verified
contract and saved setup record. The side view derives three distinct
regular-supply counters from that durable promotion; their values remain
40 ammo and 30 fuel each at the selected hex. Existing fixed stock is not
rewritten. A serde-defaulted empty promotion map preserves older states, and
an old choice-only event is not promoted during open or replay.

The updated compiled test above also verifies the three counters after
fresh-process reopen, verifies that the opposing side does not receive their
IDs or location, reseals a snapshot with a forged count and confirms open
rejects it without changing save files, and checks duplicate/stale and early
Start rejection. Exact local commands and results:

- `cargo +1.100.1 test --manifest-path runtime/Cargo.toml --locked --offline --test source_bound_session compiled_hotseat_records_and_reopens_the_commonwealth_together_supply_choice -- --exact` — **1 passed**.
- `cargo +1.100.1 test --manifest-path runtime/Cargo.toml --locked --offline` — **35 passed** across runtime unit, compiled entry, migration, schedule, session and source-bound integration tests; doc tests had none.
- `cargo +1.100.1 fmt --manifest-path runtime/Cargo.toml -- --check` — passed.
- `cargo +1.100.1 clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings` — passed.

Hosted Windows/Ubuntu CI is still required for the final pushed commit. The
session remains partial; other setup, full legality and Start remain blocked.

## Follow-up — local player choice and compiled command handoff

Baseline: public `main` `b0a355c235b1498f89bd3650a2485f09fec4930a`.

The compiled owner-side view is now version 10 and carries only the current
viewer's verified whole-supply-group options and its saved choice. The new
version-3 local command file is bound to the exact session binding, actor,
requirement, request ID and selected offered location. The compiled runtime
rechecks that this is a source-verified choice for the stated owner, checks the
current snapshot generation and applies it through the existing setup-record
transaction. It does not trust a command file as authorization. An opposing
view contains an empty own-side player-supply-group list and does not include
the Commonwealth requirement or saved counter identities.

The existing React hotseat handoff now renders the source-offered location
options, lets the selected player prepare the local command file, and clearly
continues to show the choice as pending until a refreshed compiled view is
loaded. After reopen, the same view reports the saved hex and three generated
counter identities/stock entries. Changing sides clears the previous side's
display. Start remains unavailable.

Verification:

- Full `cargo +1.100.1 test --locked` in `runtime/` — **35 passed** across
  runtime unit, compiled entry, migration, schedule, handoff and source-bound
  integration tests. The source-bound together-supply test exercises command
  file apply, new-generation duplicate rejection, stale and bundle-mismatched
  sessions, forged choices,
  byte-identical rejection, fresh-process reopen, unchanged fixed stock,
  owner-only stock and blocked Start.
- `cargo +1.100.1 fmt --all -- --check`,
  `cargo +1.100.1 clippy --locked --all-targets -- -D warnings`, and compiled
  `cna-headless --self-test` — passed.
- `npm run build` and `npm run test:views` — passed (16 tests). The available
  local Node was 24.22.3/npm 11.19.1 rather than the repository's pinned Node
  26.14.0/npm 11.21.3; local npm installation used an explicit engine-strict
  override. Exact-version portability is therefore left to hosted CI.
- Real local UI flow in Chromium via Playwright on `127.0.0.1`: loaded the
  dynamically generated compiled source-verified Commonwealth view, selected
  one currently offered location in the actual file-picker UI, downloaded the
  version-3 command, confirmed the UI still showed pending, applied it with
  the compiled CLI, reopened in a separate process, and loaded the refreshed
  view to confirm the three counters at the chosen hex. An explicit Axis
  handoff cleared the Commonwealth display and showed only coarse readiness.
  The dedicated CUA browser bridge was unavailable; the installed local
  Chromium executable was driven directly through Playwright.
- `git diff --check` — passed.
- Local `pytest` and `ruff` checks were not available because those Python
  tools are absent from the supplied environment; they were not installed.

No scenario data was added to fixtures. The existing pinned producer supplied
the real options at test time. This still covers one player choice only. Other
setup requirements, full terrain/stacking legality, Start, turn entry and
playability remain blocked or unverified. Issues #86 and #88 remain open.
Exact-SHA Windows and Ubuntu CI, including inspection of the focused test in
both job logs, is required after publication.
