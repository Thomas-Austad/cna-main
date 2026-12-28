# P07-01 / P07-02 / P07-03: el Grein and immutable opening harbor

Baseline: public main 44eea92d1530a65008b5245bc04434acc8f7b4ea.

The annotated scenario row 18 prints el Grein at C1715; bundle-bound
canonical places confirm C1715 and the Italian OA Minor Garrison sheet's
location note independently pairs EGUG with C1715. Its deployed unit has
no parent or children. No other opening row refers to the same counter or
formation. Therefore the Axis player can confirm this exact fixed counter
using the existing v5 command. No current strength is inferred.

Tobruk's scenario construction row explicitly supplies efficiency level
2. The accepted R-027 supports that level and R-151 confirms the special
blockship starts in Game-Turn 1 scenarios. The OA blockship record and
canonical places/map identify C4807; the blockship is not an ordinary
movable counter. The source-bound Land-only setup contract binds the
immutable opening harbor facts to the save identity (v18 view). These
public scenario facts are visible to both sides. Neither capacity,
percentage conversion, firing, removal, vulnerability, nor TOE is
implemented or inferred, and the current engine does not simulate
mutable port or ship state.

The preceding v17 contract remains accepted without injecting harbor
facts or el Grein retrospectively. Start remains blocked and no original
issue is closed. Source paths: data/scenarios/grazianis-offensive.json,
data/oa/it.json, data/map/places.json, data/map/hexes.json, rulings/R-027.md,
rulings/R-151.md, all within the pinned vendor/cna bundle.
