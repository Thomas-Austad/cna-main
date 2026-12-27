# P07-03 / #88 and #86 — Tripolitania off-map confirmation

Baseline: public `main` `a9b4e0ba0a2141e4e3a29475527634f3c6ba055b`.

The Land-only Graziani's Offensive scenario now offers the exact authored
Axis deployment at `/sides/axis/deployments/25` as a fixed unit in a typed
holding box. The pinned scenario, Italian organization catalog and
reading rule §59.2 establish the single deployed unit and absence of assigned
descendants. Rule §8.81–88 identifies Tripolitania as a region box, permits Axis
units there, and does not impose a stacking ceiling. The location is not a map
hex. This does not infer a current combat strength, supply stock, transit
movement, fuel consumption, or any other opening state. Tripoli's distinct
multi-member row 24 remains unsupported. Sources:
`vendor/cna/data/scenarios/grazianis-offensive.json`,
`vendor/cna/data/oa/it.json`,
`vendor/cna/rules/scenarios/00-reading-scenarios.md`,
`vendor/cna/rules/40-movement.md`.

The v15 owner view adds the explicit holding-box discriminator while maintaining
the existing fixed hex and group confirmation paths. The v5 single-unit command
must match the source unit, location, kind, actor and current exact session.
Only the verified terminal box exception is excluded from map-cell lookup; no
fake hex or inferred initial-unit state is created. The bridge confirms success
only when both the refreshed authoritative record and location kind match.
Legacy contracts are reverified from the previous exact projections.

## Actual private acceptance

In pinned Rust 1.100.1, locked Python 3.12 dependencies, Node 26.14.0, and
Chrome for Testing headless shell 151.0.7922.34 with Playwright, a fresh local
compiled Graziani Land-only save was initialized. The browser loaded the Axis
view and displayed the off-map region box. Clicking its explicit confirmation
button returned HTTP 200 and changed the compiled session from version 0 to 1.
A separate compiled process reopened the same typed recorded unit. No command
file download or browser script errors occurred. Stale duplicate and wrong-side
attempts returned 409 and 400 respectively, with byte-identical saved trees.
Explicit handoff cleared the Axis view; the Commonwealth had no unit detail.
Start remained unavailable.

The compiled browser-shaped fixed-confirmation integration test also passed
with both sides' groups, an on-map fixed unit, wrong-box and wrong-kind
rejections (unchanged saved bytes), a valid box confirmation, independent
reopen, opponent redaction, and Start rejection. A separate exact preceding
producer from the baseline commit produced an old contract that the changed
compiled runtime initialized and displayed as v14 with no added box request.
This preserves the prior contract rather than mutating historical saves.

Focused checks passed: source-contract tests 36/36, client view tests 19/19,
production build, bridge state tests 8/8, Rust format/Clippy/self-test,
29 CI/project guards, source and rights inventory, traceability and SPI audit,
and diff whitespace check. Full runtime regression validation passed in two
parts: 19 unchanged source-bound integration cases and all other runtime tests
on the reconciled runtime, followed by both corrected historical/map fixture
cases (2/2) on the final test file with unchanged production code. The actual
6ec producer is independently reproduced and compared field-by-field before
compiled save/replay. The reconciled production binary passed the real browser
acceptance again. Exact-SHA hosted Windows/Ubuntu CI remains required.

#86/#88 remain open: neither full opening setup nor a real legal first turn
has been demonstrated. This evidence is private-development behavior, not
a game release or a gameplay-ready build.
