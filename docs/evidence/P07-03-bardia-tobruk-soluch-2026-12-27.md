# P07-03 / #88 and #86 — Bardia, Tobruk and Soluch

Baseline: public `main` `1e9a9208bd36f98e070981f37bf3be49451c3476`.

Graziani's Offensive Land-only now projects three exact, forced named-place
opening groups:

- Axis row 9, Bardia C4321: 15 units, comprising the retained four-counter
  headquarters subtree and eleven authored garrison counters. Both detached
  counters are explicitly placed in other opening rows.
- Axis row 10, Tobruk C4807: 23 units, comprising the explicitly alone HQ
  counter and 22 authored garrison counters. The previously verified opening
  HQ projection remains unchanged. The separately sourced special harbour
  blockship is excluded; no new blockship runtime state is inferred.
- Axis row 20, Soluch A4130: three individually listed deployed counters,
  each without OA descendants or parent. The source identifies the two
  garrison counters and the separate corps artillery regiment.

The 41 deployed identifiers are unique and disjoint from all other opening
rows after explicit source exclusions. The current contract retains exact
OA pointers and nominal parent identities; no active relationship is
inferred from a parent located elsewhere. Each whole group is confirmed
using the existing v4 fixed-hex command and v17 owner view. Bardia and
Tobruk's first-line truck pools remain pending. Soluch has no authored
truck pool. No additional allocation is introduced. Neither current
strength nor future stacking capacity, movement, combat or stock is
derived from opening placement.

Sources: `vendor/cna/data/scenarios/grazianis-offensive.json` (Axis rows
9, 10 and 20), `vendor/cna/data/oa/it.json`, the bundle-bound named-place
catalog `vendor/cna/data/map/places.json`, §59.2 in
`vendor/cna/rules/scenarios/00-reading-scenarios.md`, and accepted
`vendor/cna/rulings/R-189.md` and `vendor/cna/rulings/R-151.md`.
The forced initial hex authority is not an inferred numeric occupancy
allowance. The blockship remains separately unresolved in this increment.

The actual preceding producer generated the prior contract with digest
`59d223d1ba57b84f48e01b2e4636e7e59f8aba426089e296384e210482f788b1`.
The current verifier accepted it with verified map resolution. The first-line
truck and opening headquarters projections are exactly unchanged. The
new 19-group contract remains incomplete and Start-ineligible.

The compiled browser-shaped acceptance checks exact groups, source OA
membership, complete confirmation, saved version and side isolation, as
well as rejection of incomplete or malformed commands and mandatory
roster provenance. Both issues remain open pending full source-verified
setup and launch/first-turn acceptance. No release or playable build is
published.
