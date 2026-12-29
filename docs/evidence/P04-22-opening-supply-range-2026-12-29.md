# P04-22 (#58): conditional opening supply range

Baseline d4a4c1fd69616f1bd9743c3b6444c08c4fc7f901, exact Windows and Linux
CI 52608520104 passed. The source producer and existing partial rule
register are unchanged. This increment extends the previously reviewed
partial 32.16 evidence rather than asserting full implementation.

The read-only V6 owner-scoped nearby query computes bounded shortest
paths on the pinned hex graph for actual confirmed own stock locations,
separately in each direction, in normal and rainstorm assumptions. It
uses the exact half CPA budget in quarter-CP units and the source
foot-infantry or medium-truck trace mode. Odd CPA applies exact half
conservatively and retains the printed rounding example as unresolved.
Each direction must independently fit, not a summed round trip. The
search uses only positive source-resolved land crossing costs, excludes
rail-riding, unverified/impassable edges, dummy stock and holding boxes.
It does not consult hidden positions, control, occupancy or opposing
data. Failure to find a candidate is not a legal-supply shortage.

Actual opening stock identities and amounts are matched to the existing
owner ledger; isolated endpoint affordability reuses the same direct
cost comparison without claiming a traced payment. The client checks
binding, path steps, direction, endpoints, cumulative costs and own
inventory/affordability; display includes the per-weather route and
expandable evidence. All legal trace and execution flags remain false.

Independent source checks: clear C3926↔C3925 costs 2 CP per motor
crossing; a budget of 8 quarters admits both, 7 excludes. Cairo
E1730↔E1830 is adjacent plain major-city, 1 CP per infantry crossing;
4 quarters admits, 3 excludes. E1829's direct major river is not a
verified crossing, and the route through E1830 includes the minor
river cost. 1-Ches has own CPA8 (range 4 CP), actual supply at E1830
60 fuel/40 ammo and distinct own same-hex stock. No legal trace is
claimed. Actual 1-RTR CPA25 exact 12.5 and 11-Hus CPA45 exact 22.5
have no known off-origin geometry candidate; odd-CPA source
rounding is explicitly unresolved. Partial Scots motorisation uses
foot trace only where actual transport remains zero.

Local V2 source boundary test, fmt/clippy, 27 client tests/build,
13 bridge tests, 44 guards/audit and 4 table-manifest tests passed.
Source, trace, rights and golden audit verified. Worker V1 all modeled
fixture passed (246.77s), V2 actual Cairo endpoint and affordability
verified, and actual saved bytes unchanged. Exact V2 independent root full modeled compiled fixture passed in
226.54 seconds, including paired hidden-organisation noninterference.
All four ordinary fresh and completed owner snapshots were byte-identical.
Actual compiled browser confirmed Cairo positive route and stock affordability,
11-Hus odd-CPA no-known-route, and Axis HQ unresolved strength/formation. Wrong-owner and stale queries rejected;
all 40 saved files byte-identical after browser acceptance.

Full issue #58 remains open: graph eligibility is conditional, hidden
ZOC/lifting, actual route payment, stage/combat execution and other
abstract rules remain unimplemented. Start remains locked; do not
claim first legal turn.
