# P07-03 / #88 and #86 — retained headquarters formations

Baseline: public `main` `774fe4166cc118472efe36391a3748de5423adef`.

The Graziani's Offensive Land-only source contains three forced fixed-hex
headquarters placements with explicitly excluded members. The source-bound
interpreter expands the retained OA subtree and removes the authored
detached/less subtrees, rather than placing an entire nominal formation:

- Axis row 4, C3919: two retained members. Three detached members are
  already explicitly placed elsewhere.
- Commonwealth row 8, D3612: seven retained members. Six detached members
  are explicitly placed elsewhere; the omitted motor brigade HQ has a
  later authored OA arrival.
- Commonwealth row 9, D3615: eleven retained members. The detached field
  regiment is explicitly elsewhere; the other detached brigade and the
  listed omitted field regiment have exact later reinforcement records.

All 20 members are deployed, unique and disjoint from other opening rows.
Nominal OA parent identities and source-ledger pointers remain visible only
to the owner; a nominal parent outside the retained set does not become an
active external relationship. The v17 snapshot exposes typed fixed-hex
rosters while preserving the older v14/v15/v16 snapshots and commands.
The existing v4 command confirms the exact whole group, not its excluded
members. The three authored first-line truck pools remain pending, with no
new allocation offer, invented capacity or truck effect. Source-forced
placement confirmation is not proof of cumulative stacking or complete
game-state readiness.

Source paths: `vendor/cna/data/scenarios/grazianis-offensive.json`,
`vendor/cna/data/oa/it.json`, `vendor/cna/data/oa/cw.json`,
`vendor/cna/data/tables/reinforcement-schedule.json`,
`vendor/cna/rules/scenarios/00-reading-scenarios.md` (§59.2) and
`vendor/cna/rulings/R-189.md`. The accepted ruling permits explicitly
forced starting hexes; a future non-increasing stacking allowance is not
derived from missing strength and stacking values. No map movement, combat,
supply, fuel or strength is inferred.

## Actual private browser-to-save acceptance

A disposable compiled Graziani Land-only save was exercised with Rust
1.100.1, locked Python 3.12 dependencies, pinned Node 26.14.0 and Chrome
for Testing headless shell 151.0.7922.34 via Playwright. The browser loaded
the Axis view, confirmed the two-member retained group, then handed off to
Commonwealth and confirmed the seven- and eleven-member groups. All three
actions returned HTTP 200 and advanced one saved session from version 0 to
3. Each whole-group command included the exact retained identities and no
excluded members. The displayed groups showed their pending first-line
trucks. Separate compiled processes reopened the exact records and showed
no opposing group member details. Stale and wrong-side requests returned
HTTP 409 and 400 without mutating the saved tree. The previous owner's
details were cleared during handoff. No command download or browser script
error occurred. Start remained unavailable.

The exact preceding producer from the baseline commit independently
generated its prior contract. The new verifier accepted it field-for-field
and the compiled runtime initialized/reopened the previous v16 view with
no added retained groups. Existing truck allocation offers remain identical
to the actual preceding projection.

The full locked runtime suite passed all 46 tests, including 21 source-bound
compiled integration cases (832.34 seconds), the actual historical 6ec fixture,
retained group confirmation and negative missing-roster tests. The only
subsequent source edit removed two redundant borrows to satisfy Clippy;
production behavior and test bodies are unchanged. The final source was
independently built and exercised in the browser, and a rehashed contract
missing the retained OA roster was rejected without mutating the save.
Client 20/20, production build, bridge 9/9, Rust fmt/Clippy/self-test, Python
source-contract 39/39, 29 CI/project guards, source verification, rights
inventory, traceability and SPI audit passed. Exact-SHA hosted CI remains required.

#86 and #88 remain open; full source-verified setup, actual Start, the
first legal turn and playthrough remain outstanding. No release or public
playable artifact was made.
