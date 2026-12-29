# P04-22 (#58): direct opening abstract supply affordability

Baseline: `2f62649206802a847619420b47365d2d3d1b9716`; Linux and Windows run
52567103639 passed. The source producer is unchanged, Land-only Graziani
contract digest `25192bb05b393aaf743d7a64a1ad43dffc0b6043343c4f87c67146e09168dff9`.

## Implemented subset and evidence

The compiled V5 nearby owner-only response derives real stock at the origin
and identified adjacent hexes from the confirmed typed opening ledger.
Dummies are counted separately and never offered as funding. Unknown
ammunition remains unknown; zero known ammunition is not an assertion of
empty stock. The selected independent counter's conditional abstract fuel and
ammunition tariffs use pinned source unit/weapon classes, shell status and
actual motorisation evidence. Half-point ammunition rates retain the source
company-equivalent rule; the isolated-counter comparison rounds up without
assuming pooled payment or rounding an entire side's combat prematurely.

Each isolated cost distinguishes zero, unresolved, known individually
sufficient real candidates, unknown ammo without a known sufficient candidate,
and no known sufficient direct candidate. Absence of a direct candidate is
not proof of overall shortage. No path is certified, no actual opposing
control is consulted, and execution, stage expenditure and combat commitment
remain explicitly false/unresolved. No full-logistics penalties or charges
are imported.

Partial source cases: 32.16 (same-hex candidates, not a traced route; R-119),
32.21 and 32.24 (conditional tariffs, R-013/R-121 and 9.28 shell size),
32.22/23 (payment prerequisite evidence only, R-120/R-129), 32.25
(read-only per-charge comparison, no actual expenditure). The exact
source and ruling files are verified by SHA-256 in the runtime. Remaining
rule cases, group payment, range/route verification, capture, destruction,
movement/combat consequences, shipping, air, convoy and phase integration
are not implemented by this increment.

Independent expected values from the scenario rows and chart:
- Bardia: two counters at 40 fuel and 10 ammo each; an independent full
  gun-class battalion costs 1 fuel, and conditional isolated ammunition
  costs 1/2/2/4. Each individual counter covers each isolated cost.
- Derna: one partial counter with 10 known fuel and unknown ammo; exact
  gun-class battalion fuel cost 1 has a known candidate, ammo charges
  have unknown affordability rather than a definite shortage.
- French company: half ammo point for defending; isolated payment rounds to
  one. No same-hex stock is not a claim of no supply elsewhere.
- Matruh: five counters at 60/40 each. Cairo: verified promoted own stock.
- Independently verified tank battalion cost 2 fuel; no direct candidate
  at its opening hex, no declaration of global shortage.
- Synthetic fixtures exercise exact/one-below thresholds, unknown ammo, zero
  and unresolved costs, dummy exclusion, shell and company half tariffs.

## Local validation

Commands: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`,
`cargo test --locked opening_supply::tests -- --nocapture`,
`cargo build --locked --bin cna-headless`, `npm run test:views`, `npm run build`,
`node --test scripts/local_hotseat_bridge_state.test.mjs`, and the four
CI/product/project/map test files (34 passed). Source inventory, rights,
traceability and SPI audit passed. The fully modeled opening fixture is
covered by the compiled integration test
`compiled_opening_completion_all_modeled_records_and_source_blockers`.
The exact V2 full modeled compiled fixture passed in 251.18 seconds, including the pre-existing paired hidden-organisation noninterference assertion. The exact V2 production code passed focused Rust tests, clippy, 26 client
tests and 13 bridge tests. Fresh and completed ordinary views for both
sides were byte-identical. Actual browser tests use the compiled bridge
and existing private actual save fixture (not published). Browser assertions passed Bardia, Derna, French company and adjacent stock projection; stale and wrong-owner requests returned 400. All 40 saved files remained byte-identical.

Full issue #58 and G4 remain open; Start remains locked. Exact hosted CI
is required after publication to main.
