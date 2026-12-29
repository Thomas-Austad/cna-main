# Source-bound one-hex crossing options, opening preview

The unchanged v35 save and setup contract now support an additive v2 nearby
query. An independently confirmed on-map counter receives candidate off-route,
connected road, track and constructed-rail crossings. The legacy terrain-only
field is unchanged; separate route options express hypothetical normal-weather
and rainstorm terrain/edge CP, prohibition or unresolved source conditions.
Costs are exact integer quarter-CP from the pinned chart, including road 1/2
and halving 1/2 to 1/4 where appropriate; no floating-point cost accumulation.

Source rules and pins: 8.31–8.49, E-031, R-002, R-004, R-117, R-123, 29.4–5,
the printed terrain table and Graziani's construction starting state. Actual
source route features and neighboring incident routes prove continuity.
Recognized major-city or actual exterior-map endpoints may terminate a line;
an otherwise unproved endpoint does not earn a route discount. Printed
unbuilt road is a track, unbuilt rail gives no constructed-rail entitlement.
The Matruh-connected eastward printed rail component only is recognized for
this preview; other rail remains unresolved. Ordinary rail keeps base terrain,
except R-117 swamp road-rate and the explicit wadi/major-river exceptions.

Roads cancel terrain/edges except special crossings; tracks halve base and
applicable edge costs, with the vehicle down-escarpment +8 unhalved. Motorised
up-escarpment is prohibited regardless of route. In rain, roads cost as
tracks, wadi crossings require road/constructed rail with +2 CP, rivers
require road/rail, and motorised delta entry/exit requires road/rail.
Conflicting foot major-river, road downhill escarpment, vehicle salt-marsh
route or other unresolved cases never receive an invented cost. Hypothetical
weather is assumed for both endpoints and is not actual current weather;
sandstorm is not assessed. Generic motor mode does not establish vehicle class: desert and salt-marsh costs remain unresolved. Actual full verified Land-only infantry motorisation uses medium trucks (§32.51), checked against the saved TOE and transport ledger. Partly motorised foot counters with attached
points do not gain an invented homogeneous movement column under R-004.

The UI table reports these separate alternatives without claiming legality.
No movement, pathfinder, fuel, contact, mine, stacking, ZOC, weather roll,
occupancy, route availability, or Start transition is executed. Full P03/P04
acceptance, dependencies, and rights gates are unchanged.
