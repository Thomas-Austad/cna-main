# P07-01/#86 — paired Axis opening dummy-supply groups — 2026-12-27

## Scope and source

Public baseline: `9cc2ec1d987bfa13049d4d42acf04f7f42f6d291`; `origin/main`
matched before editing. This increment adds the two directly authored Axis
Land-only dummy-supply groups to the existing source-bound compiled hotseat
setup path. It does not complete setup or enable Start. Issues #86 and #88
remain open; no issue state was changed.

The verified Graziani's Offensive Land-only source rows
`/abstractions/air_and_logistics/replaces/axis/supply/8` and `/9` each specify
three `dummy-supply-unit` markers, together, on Map C in Libya and more than
four hexes from Commonwealth units. §60.92 says the three-unit groups are
placed the same way as the dump groups. The resolver offers only C0103 for
the first group and C0104 for the second. It checks the pinned map and region,
Map C desert/unsettled identity, seam-aware distance from every source-permitted
Commonwealth opening-unit cell, fixed-stock occupancy, and separation from
other source opening choices. These are proven options, not an exhaustive list
of every possible site.

The compiled readiness guard requires both of the Axis real source groups to
be recorded and promoted before either Axis dummy option is offered. It
rechecks each source-bound count and promotion and requires the chosen cell to
remain empty of fixed or recorded stock. The two groups cannot be stacked
together. The verified Axis inventory is 15 fixed regular units plus 6 units
from the two promoted groups; six dummy markers are within §32.18 and R-128's
one-per-three running allowance. Dummy markers are kept distinct from regular
stock and are not spendable. No claim is made about combined real/dummy
capacity on an overlapping hex because the offered choices require empty
sites.

## Implementation and verification

The Python producer recomputes the row identities, source and map pins, the
candidate sites, and the paired Axis groups. The Rust runtime validates the
typed source contract, keeps the Axis and Commonwealth groups owner-scoped,
offers the Axis options only when their real groups are promoted, and stores
each explicit choice through the existing durable setup-record path. Client
side-view validation recognizes both Axis group requirements and rejects
wrong-side or inconsistent requirement/group projections. A previously
supported contract containing only the Commonwealth dummy row remains
verifiable and does not acquire Axis choices on reopen.

The final source-bound runtime integration target passed **17/17** tests,
including `compiled_hotseat_records_and_reopens_both_axis_dumps_at_verified_libyan_hexes`.
That test uses compiled commands against the pinned scenario, records the two
groups in both orders, reopens in new processes, checks the exact three
markers and owner-only projections, keeps real supply unchanged, and rejects
invalid, repeated, early, stale, overlapping and tampered choices without
save mutation. The same full integration run also passed the old-contract
replay and two-side redaction tests.

Other local checks on the final code: `scripts/test_setup_contract.py` passed
32 tests; client view tests passed 17; Rust `cargo fmt --all -- --check` and
`cargo clippy --locked --all-targets -- -D warnings` passed. The full suite
reported 17 tests in 1677.99 seconds. The implementation time was not
separately instrumented.

Repository guards also passed: table manifest validation (78 tables) and its
pytest suite (4); traceability, SPI trace audit, and rights-inventory pytest
tests (22 combined); SPI trace audit (1,736 cases, 0 unclassified); task
traceability (145 links / 1,736 cases); 28-component rights inventory;
pinned vendor-source verification; backlog validation; scenario manifest;
content-bundle checks; source-quarantine check; and `git diff --check`. These
checks do not replace external rights review or exact-SHA hosted CI.

## Remaining limits

This is a compiled setup command path, not a no-console hotseat UI that lets a
player choose these options in a browser. The options are a conservative
subset, not an exhaustive legality engine. The session remains incomplete and
Start-ineligible. The runtime still emits `setup_coverage_unverified` because
the paired source contract is explicitly incomplete; other recorded setup
choices may also remain pending. Complete setup coverage is the next direct
Start dependency. A browser handoff UI and legal opening-turn progression are
separate unverified dependencies.
