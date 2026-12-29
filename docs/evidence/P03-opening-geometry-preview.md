# Opening geometry foundation, read-only

The pinned source graph contains 7,073 nodes and 20,724 undirected neighbor
pairs (20,365 same-sheet, 359 explicit A–E seams). The Malta inset has
158 internal pairs and no mainland connection. Source border-only feature
records remain typed boundary metadata, not nonexistent traversable edges.
The Rust graph checks exact source byte SHA256, the upstream geometry oracle's
canonical pair/feature/elevation digest, unique reciprocal directions and
source node bounds. Independent Python oracle uses the pinned map_geom
geometry, clipping negative candidate coordinates at Malta column zero.

The source-hotseat-nearby CLI and /api/nearby are additive read-only APIs on the
unchanged v35 setup contract and ordinary owner snapshots. The compiled query
requires exact session generation and snapshot digest, explicitly selected
owner, a confirmed physically independent on-map counter, optional adjacent
destination, and the verified source bundle. It never reads opponent unit
data into the response and never changes the save. The response is bounded to
six source neighbors, with terrain, settlement, reciprocal direction,
seam, feature set and higher hex. The UI selects a nearby hex from that
bounded response; standalone imported snapshots are unchanged and do not
contain the source graph.

Only a source-supported independent foot unit or actually fully motorised
infantry with resolved movement allowance has an identified mode. Mixed
formation, uncertain weapon CPA, unknown strength and other unresolved
mode remain explicit unknown. For an unfeatured crossing into simple
nonconditional land terrain, display the source printed terrain-only CP
from the pinned table. Salt marsh, desert, swamp, sea, edge/route features
and unresolved modes are withheld rather than guessing. No total crossing
cost, weather, mine, occupancy, stacking, ZOC, road/track rule, route
legality, pathfinding, actual movement or Start is claimed. Existing full
P03/P04 acceptance and dependency gates remain unchanged. No source map
art or generated data is added.
