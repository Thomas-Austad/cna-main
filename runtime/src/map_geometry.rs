//! Source-pinned static map graph and conditional geometry paths; no occupancy or movement order.
use cna_clock::entities::HexId;
use cna_clock::event_log::canonical_state_hash;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const PINS: [(&str, &str); 15] = [
    (
        "data/map/hexes.json",
        "ea99a78ccbee220bf318c9fd6ccab631fa96c118df7d9d0b9e94904e0978a568",
    ),
    (
        "data/map/hexsides.json",
        "124e6f943930f4fa718eb04fa1dc86b6089582aebfaff8fcb83f98ab30d98e6c",
    ),
    (
        "data/map/seams.json",
        "ec848b363a41cb2e6485731a16c443d86dc2347409636be70f78ac2552f4e51c",
    ),
    (
        "data/map/sheets.json",
        "cdfe6a130c29e8d0705bd5f80222422088bab8fbbc60bc4afc1f5fa368b9bdfc",
    ),
    (
        "tools/map_geom.py",
        "1d37741ddf16f92d178a3a6070c1be0c053974bc57fdceb34518f493e177af37",
    ),
    (
        "data/tables/terrain-effects.json",
        "854cbd7b73a3001be1baa0cfb0bcdcdb749898f5bfd1cfee02803307f68e9a25",
    ),
    (
        "rules/40-movement.md",
        "214655c60a6510292e465d884c5a0714c85b8061a836792788103f7d983becd3",
    ),
    (
        "rulings/R-002.md",
        "b03dd4c35872a9729068fea616a145bc8be1ab70376f5f0a9e357f4d3a246829",
    ),
    (
        "rulings/R-004.md",
        "c7e5b8002996aa38d4bdc3e929a9e3a12140bd221a7355e03f7a7bed87ab8ad8",
    ),
    (
        "rulings/R-117.md",
        "43826b11158e6a443da637e135376fb42fce32db2f969d4a5d87340877ede143",
    ),
    (
        "rulings/R-123.md",
        "d0e38f8e0f980d4de5920cbce00a7fc1d1c89a174ac9cfe422908db95999c74e",
    ),
    (
        "data/errata/E-031.json",
        "dfa1c988f93dbd45bcaef84ca57ed0ab1b8e2ef07a71ae0256336402c00d56d0",
    ),
    (
        "data/scenarios/grazianis-offensive.json",
        "2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7",
    ),
    (
        "rules/90-special.md",
        "0c466a3b064d9d66b98c2880000b1161916b6b3510baadd9165e42651d4bf322",
    ),
    (
        "rules/95-abstract-logistics-and-air.md",
        "a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea",
    ),
];
const GRAPH_HASH: &str = "sha256:1b0ccfe32569269a21e2450636239272f9850c7138a276aa5c9b7ecd6aff21e0";
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Direction {
    E,
    SE,
    SW,
    W,
    NW,
    NE,
}
impl Direction {
    fn opposite(self) -> Self {
        match self {
            Self::E => Self::W,
            Self::SE => Self::NW,
            Self::SW => Self::NE,
            Self::W => Self::E,
            Self::NW => Self::SE,
            Self::NE => Self::SW,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Feature {
    Coast,
    Escarpment,
    MajorRiver,
    MinorRiver,
    Railroad,
    Ridge,
    Road,
    Slope,
    Track,
    UnfinishedRailroad,
    UnfinishedRoad,
    Wadi,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Terrain {
    Clear,
    Gravel,
    SaltMarsh,
    HeavyVegetation,
    Rough,
    Mountain,
    Delta,
    Desert,
    MajorCity,
    Swamp,
    Sea,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapHex {
    pub id: HexId,
    pub sheet: String,
    pub terrain: Terrain,
    pub settlement: Option<String>,
    pub coastal: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct SideRecord {
    a: HexId,
    b: Option<HexId>,
    side: Option<Direction>,
    features: BTreeSet<Feature>,
    up: Option<HexId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct SeamRecord {
    west: HexId,
    east: HexId,
    west_side: Direction,
    east_side: Direction,
    features: BTreeSet<Feature>,
    up: Option<HexId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Seam {
    west: String,
    east: String,
    pairs: Vec<SeamRecord>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Sheet {
    odd_rows_shift: String,
    rows: [i32; 2],
    cols: [i32; 2],
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapBoundary {
    pub hex: HexId,
    pub direction: Direction,
    pub features: BTreeSet<Feature>,
    pub up: Option<HexId>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapEdge {
    pub destination: HexId,
    pub direction: Direction,
    pub features: BTreeSet<Feature>,
    pub higher_hex: Option<HexId>,
    pub seam: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Elevation {
    Up,
    Down,
    None,
}
/// Exact integer quarter-CP estimates with explicit weather assumptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteKind {
    OffRoute,
    Road,
    Track,
    Railroad,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CrossingStatus {
    Hypothetical,
    Prohibited,
    Unresolved,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CrossingCost {
    pub status: CrossingStatus,
    pub cp_quarters: Option<u32>,
    pub reason: &'static str,
}
impl CrossingCost {
    fn hypothetical(n: u32) -> Self {
        Self {
            status: CrossingStatus::Hypothetical,
            cp_quarters: Some(n),
            reason: "terrain-and-edge-only",
        }
    }
    fn prohibited(reason: &'static str) -> Self {
        Self {
            status: CrossingStatus::Prohibited,
            cp_quarters: None,
            reason,
        }
    }
    fn unknown(reason: &'static str) -> Self {
        Self {
            status: CrossingStatus::Unresolved,
            cp_quarters: None,
            reason,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteOption {
    pub route: RouteKind,
    pub normal: CrossingCost,
    pub rainstorm: CrossingCost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupplyTraceStep {
    pub from: HexId,
    pub to: HexId,
    pub direction: Direction,
    pub features: BTreeSet<Feature>,
    pub seam: bool,
    pub route: RouteKind,
    pub cp_quarters: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SupplyTracePath {
    pub cp_quarters: u32,
    pub steps: Vec<SupplyTraceStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NearbyHex {
    pub destination: MapHex,
    pub direction: Direction,
    pub features: BTreeSet<Feature>,
    pub higher_hex: Option<HexId>,
    pub elevation: Elevation,
    pub seam: bool,
    /// Printed terrain CP only, not total crossing cost or movement permission.
    pub base_terrain_cp: Option<f64>,
    pub cost_status: &'static str,
    pub route_options: Vec<RouteOption>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_stack: Option<crate::opening_stacking::OpeningStackReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_supply: Option<crate::opening_supply::DirectOpeningSupply>,
    pub zoc_edge_status: &'static str,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreviewMode {
    Foot,
    Motorised,
    Unresolved,
}
pub struct MapGraph {
    hexes: BTreeMap<HexId, MapHex>,
    edges: BTreeMap<HexId, BTreeMap<Direction, MapEdge>>,
    boundaries: Vec<MapBoundary>,
    terrain_table: BTreeMap<(String, String), Value>,
    stack_ceilings: BTreeMap<String, u32>,
    constructed_rail: BTreeSet<HexId>,
}
fn parse_id(id: &HexId) -> Result<(char, i32, i32), String> {
    let s = id.as_str();
    let b = s.as_bytes();
    if b.len() != 5 || !b[1..].iter().all(u8::is_ascii_digit) || !b"ABCDEM".contains(&b[0]) {
        return Err("invalid source map hex id".to_owned());
    }
    Ok((
        b[0] as char,
        s[1..3].parse().unwrap(),
        s[3..5].parse().unwrap(),
    ))
}
pub(crate) fn source_bytes(root: &Path, path: &str, expected: &str) -> Result<Vec<u8>, String> {
    let p = root.join(path);
    let m = std::fs::symlink_metadata(&p).map_err(|e| e.to_string())?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err("source geometry file not regular".to_owned());
    }
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    let hash = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if hash != expected {
        return Err(format!("source geometry pin mismatch: {path}"));
    }
    Ok(bytes)
}
impl MapGraph {
    pub fn load_checkout() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        Self::load(&root)
    }
    pub fn load(root: &Path) -> Result<Self, String> {
        let bytes = PINS
            .iter()
            .map(|(p, h)| source_bytes(root, p, h))
            .collect::<Result<Vec<_>, _>>()?;
        let read = |i: usize| serde_json::from_slice::<Value>(&bytes[i]).map_err(|e| e.to_string());
        let nodes: Vec<MapHex> =
            serde_json::from_value(read(0)?["hexes"].clone()).map_err(|e| e.to_string())?;
        let sides: Vec<SideRecord> =
            serde_json::from_value(read(1)?["hexsides"].clone()).map_err(|e| e.to_string())?;
        let seams: Vec<Seam> =
            serde_json::from_value(read(2)?["seams"].clone()).map_err(|e| e.to_string())?;
        let sheets: BTreeMap<String, Sheet> =
            serde_json::from_value(read(3)?["sheets"].clone()).map_err(|e| e.to_string())?;
        let table = read(5)?;
        let terrain_table = table["rows"]
            .as_array()
            .ok_or("invalid terrain source")?
            .iter()
            .filter(|r| r["kind"] == "hex" || r["kind"] == "hexside")
            .map(|r| {
                (
                    (
                        r["kind"].as_str().unwrap().to_owned(),
                        r["terrain"].as_str().unwrap().to_owned(),
                    ),
                    r["cp"].clone(),
                )
            })
            .collect();
        let stack_ceilings = table["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "hex")
            .filter_map(|r| {
                Some((
                    r["terrain"].as_str()?.to_owned(),
                    r["stacking"].as_u64()? as u32,
                ))
            })
            .collect();
        let mut graph = Self {
            hexes: BTreeMap::new(),
            edges: BTreeMap::new(),
            boundaries: Vec::new(),
            terrain_table,
            stack_ceilings,
            constructed_rail: BTreeSet::new(),
        };
        for n in nodes {
            let (s, r, c) = parse_id(&n.id)?;
            let sheet = sheets.get(&s.to_string()).ok_or("unknown source sheet")?;
            if n.sheet != s.to_string()
                || !(sheet.rows[0]..=sheet.rows[1]).contains(&r)
                || !(sheet.cols[0]..=sheet.cols[1]).contains(&c)
                || graph.hexes.insert(n.id.clone(), n).is_some()
            {
                return Err("invalid or duplicate source hex".to_owned());
            }
        }
        let mut interiors = BTreeMap::new();
        for e in sides {
            if !graph.hexes.contains_key(&e.a) {
                return Err("unknown source side endpoint".to_owned());
            }
            if let Some(b) = &e.b {
                if e.side.is_some()
                    || !graph.hexes.contains_key(b)
                    || interiors
                        .insert((e.a.clone().min(b.clone()), e.a.clone().max(b.clone())), e)
                        .is_some()
                {
                    return Err("invalid or duplicate interior hexside".to_owned());
                }
            } else {
                graph.boundaries.push(MapBoundary {
                    hex: e.a,
                    direction: e.side.ok_or("missing boundary direction")?,
                    features: e.features,
                    up: e.up,
                });
            }
        }
        let ids = graph.hexes.keys().cloned().collect::<Vec<_>>();
        for a in &ids {
            let (s, r, c) = parse_id(a)?;
            let sh = &sheets[&s.to_string()];
            let shifted = (r % 2 == 1) == (sh.odd_rows_shift == "east");
            let (lo, hi) = if shifted { (c, c + 1) } else { (c - 1, c) };
            for (dir, y, x) in [
                (Direction::E, r, c + 1),
                (Direction::SE, r - 1, hi),
                (Direction::SW, r - 1, lo),
                (Direction::W, r, c - 1),
                (Direction::NW, r + 1, lo),
                (Direction::NE, r + 1, hi),
            ] {
                if !(0..100).contains(&x) || !(0..100).contains(&y) {
                    continue;
                }
                let b = HexId::new(format!("{s}{y:02}{x:02}")).map_err(|e| e.to_string())?;
                if &b <= a || !graph.hexes.contains_key(&b) {
                    continue;
                }
                let e = interiors.remove(&(a.clone(), b.clone()));
                let (features, up) = e.map_or((BTreeSet::new(), None), |v| (v.features, v.up));
                graph.add_pair(a, &b, dir, features, up, false)?;
            }
        }
        if !interiors.is_empty() {
            return Err("source side is not adjacent".to_owned());
        }
        for seam in seams {
            if !matches!(
                (seam.west.as_str(), seam.east.as_str()),
                ("A", "B") | ("B", "C") | ("C", "D") | ("D", "E")
            ) {
                return Err("invalid source seam section".to_owned());
            }
            for e in seam.pairs {
                if e.west.as_str()[..1] != seam.west
                    || e.east.as_str()[..1] != seam.east
                    || e.west_side.opposite() != e.east_side
                {
                    return Err("source seam direction differs".to_owned());
                }
                graph.add_pair(&e.west, &e.east, e.west_side, e.features, e.up, true)?;
            }
        }
        let hash = canonical_state_hash(&graph.canonical_edges()).map_err(|e| e.to_string())?;
        if graph.hexes.len() != 7073 || graph.boundaries.len() != 139 || hash != GRAPH_HASH {
            return Err("source geometry graph census or digest differs".to_owned());
        }
        let scenario = read(12)?;
        if scenario["construction"]["railroad_ends"] != "D3714"
            || read(11)?["patches"][2]["value"] != "halves-hex-terrain"
        {
            return Err("opening route source differs".to_owned());
        }
        // The Matruh-connected printed railroad component to the east is
        // the verified opening constructed railway. Other isolated lines
        // are not silently accepted as part of that entitlement.
        let terminal = HexId::new("D3714").unwrap();
        let mut queue = vec![terminal.clone()];
        graph.constructed_rail.insert(terminal);
        while let Some(a) = queue.pop() {
            for e in graph.edges.get(&a).into_iter().flat_map(|v| v.values()) {
                let (sheet, _, col) = parse_id(&e.destination)?;
                if e.features.contains(&Feature::Railroad)
                    && !e.features.contains(&Feature::UnfinishedRailroad)
                    && (sheet == 'E' || sheet == 'D' && col >= 14)
                    && graph.constructed_rail.insert(e.destination.clone())
                {
                    queue.push(e.destination.clone());
                }
            }
        }
        Ok(graph)
    }
    fn add_pair(
        &mut self,
        a: &HexId,
        b: &HexId,
        dir: Direction,
        features: BTreeSet<Feature>,
        up: Option<HexId>,
        seam: bool,
    ) -> Result<(), String> {
        if a == b
            || !self.hexes.contains_key(a)
            || !self.hexes.contains_key(b)
            || up.as_ref().is_some_and(|h| h != a && h != b)
        {
            return Err("invalid geometry endpoints".to_owned());
        }
        for (from, to, d) in [(a, b, dir), (b, a, dir.opposite())] {
            if self
                .edges
                .entry(from.clone())
                .or_default()
                .insert(
                    d,
                    MapEdge {
                        destination: to.clone(),
                        direction: d,
                        features: features.clone(),
                        higher_hex: up.clone(),
                        seam,
                    },
                )
                .is_some()
            {
                return Err("duplicate directed geometry edge".to_owned());
            }
        }
        Ok(())
    }
    fn canonical_edges(&self) -> Vec<Value> {
        let mut rows = self
            .edges
            .iter()
            .flat_map(|(a, es)| {
                es.values()
                    .filter(move |e| a < &e.destination)
                    .map(move |e| serde_json::json!([a, e.destination, e.features, e.higher_hex]))
            })
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| {
            a[0].as_str()
                .cmp(&b[0].as_str())
                .then_with(|| a[1].as_str().cmp(&b[1].as_str()))
        });
        rows
    }
    pub fn hex(&self, id: &HexId) -> Option<&MapHex> {
        self.hexes.get(id)
    }
    pub fn sheet_view(&self, sheet: &str) -> Result<Value, String> {
        if !matches!(sheet, "A" | "B" | "C" | "D" | "E" | "M") {
            return Err("unknown map sheet".to_owned());
        }
        let cells = self
            .hexes
            .values()
            .filter(|h| h.sheet == sheet)
            .collect::<Vec<_>>();
        let mut edges = Vec::new();
        for cell in &cells {
            for edge in self
                .edges
                .get(&cell.id)
                .into_iter()
                .flat_map(|r| r.values())
            {
                if (edge.seam || !edge.features.is_empty())
                    && (edge.seam || cell.id < edge.destination)
                {
                    edges.push(serde_json::json!({"from":cell.id,"to":edge.destination,"direction":edge.direction,"features":edge.features,"higher_hex":edge.higher_hex,"seam":edge.seam}));
                }
            }
        }
        let boundaries = self
            .boundaries
            .iter()
            .filter(|b| b.hex.as_str().starts_with(sheet))
            .collect::<Vec<_>>();
        Ok(
            serde_json::json!({"schema":"cna-source-map-sheet/v1","sheet":sheet,"odd_rows_shift":"west","cells":cells,"edges":edges,"boundaries":boundaries,"execution_permitted":false}),
        )
    }

    pub fn stack_ceiling(&self, id: &HexId) -> Option<u32> {
        let terrain = serde_json::to_value(self.hex(id)?.terrain).ok()?;
        self.stack_ceilings.get(terrain.as_str()?).copied()
    }
    pub fn boundaries(&self) -> &[MapBoundary] {
        &self.boundaries
    }
    pub fn edge(&self, a: &HexId, b: &HexId) -> Option<&MapEdge> {
        self.edges.get(a)?.values().find(|e| &e.destination == b)
    }
    fn quarter_cost(&self, kind: &str, terrain: &str, mode: PreviewMode) -> Option<u32> {
        let key = match mode {
            PreviewMode::Foot => "non_mot",
            PreviewMode::Motorised => "mot",
            PreviewMode::Unresolved => return None,
        };
        let cp = &self
            .terrain_table
            .get(&(kind.to_owned(), terrain.to_owned()))?[key];
        if let Some(n) = cp.as_u64() {
            return u32::try_from(n.checked_mul(4)?).ok();
        }
        if cp.as_f64() == Some(0.5) {
            return Some(2);
        }
        None
    }
    fn has_route(e: &MapEdge, route: RouteKind) -> bool {
        match route {
            RouteKind::OffRoute => true,
            RouteKind::Road => e.features.contains(&Feature::Road),
            RouteKind::Track => {
                e.features.contains(&Feature::Track)
                    || e.features.contains(&Feature::UnfinishedRoad)
            }
            RouteKind::Railroad => e.features.contains(&Feature::Railroad),
        }
    }
    fn endpoint_qualified(&self, id: &HexId, route: RouteKind) -> bool {
        // More than one distinct incident crossing proves the line continues.
        // Major-city is a marked terminus; no merely inferred village/fort/
        // airfield, or sheet-border stub is granted the discount.
        let edges = self.edges.get(id);
        edges
            .into_iter()
            .flat_map(|v| v.values())
            .filter(|e| Self::has_route(e, route))
            .count()
            >= 2
            || self
                .hex(id)
                .is_some_and(|h| h.terrain == Terrain::MajorCity)
            || self.boundaries.iter().any(|b| {
                &b.hex == id
                    && edges.is_none_or(|v| !v.contains_key(&b.direction))
                    && match route {
                        RouteKind::Road => b.features.contains(&Feature::Road),
                        RouteKind::Track => {
                            b.features.contains(&Feature::Track)
                                || b.features.contains(&Feature::UnfinishedRoad)
                        }
                        RouteKind::Railroad => b.features.contains(&Feature::Railroad),
                        RouteKind::OffRoute => false,
                    }
            })
    }
    #[allow(clippy::too_many_arguments)]
    fn route_options(
        &self,
        origin: &MapHex,
        dest: &MapHex,
        e: &MapEdge,
        elevation: Elevation,
        mode: PreviewMode,
        partial: bool,
        immobile: bool,
        verified_medium: bool,
    ) -> Vec<RouteOption> {
        let mut out = Vec::new();
        for route in [
            RouteKind::OffRoute,
            RouteKind::Road,
            RouteKind::Track,
            RouteKind::Railroad,
        ] {
            if !Self::has_route(e, route) {
                continue;
            }
            let normal = self.crossing_cost(
                origin,
                dest,
                e,
                elevation,
                mode,
                partial,
                immobile,
                verified_medium,
                route,
                false,
            );
            let rainstorm = self.crossing_cost(
                origin,
                dest,
                e,
                elevation,
                mode,
                partial,
                immobile,
                verified_medium,
                route,
                true,
            );
            out.push(RouteOption {
                route,
                normal,
                rainstorm,
            });
        }
        out
    }
    #[allow(clippy::too_many_arguments)]
    fn crossing_cost(
        &self,
        origin: &MapHex,
        dest: &MapHex,
        e: &MapEdge,
        elevation: Elevation,
        mode: PreviewMode,
        partial: bool,
        immobile: bool,
        verified_medium: bool,
        route: RouteKind,
        rain: bool,
    ) -> CrossingCost {
        let unknown = CrossingCost::unknown;
        let prohibited = CrossingCost::prohibited;
        let f = &e.features;
        let motor = mode == PreviewMode::Motorised;
        let road = route == RouteKind::Road;
        let track = route == RouteKind::Track;
        let rail = route == RouteKind::Railroad;
        if rain && (origin.sheet == "M" || dest.sheet == "M") {
            return unknown("rainstorm-not-applicable-malta");
        }
        if origin.terrain == Terrain::Sea || dest.terrain == Terrain::Sea {
            return prohibited("sea-not-land");
        }
        if immobile {
            return prohibited("immobile-counter");
        }
        if partial {
            return unknown("partial-motorisation-mixed-mode");
        }
        if mode == PreviewMode::Unresolved {
            return unknown("unit-mode-unresolved");
        }
        if motor && f.contains(&Feature::Escarpment) && elevation == Elevation::Up {
            return prohibited("motorised-up-escarpment");
        }
        if route != RouteKind::OffRoute
            && (!self.endpoint_qualified(&origin.id, route)
                || !self.endpoint_qualified(&dest.id, route))
        {
            return unknown("route-endpoint-unverified");
        }
        if rail
            && (!self.constructed_rail.contains(&origin.id)
                || !self.constructed_rail.contains(&dest.id))
        {
            return unknown("rail-construction-unverified");
        }
        if f.contains(&Feature::Coast) {
            return unknown("coastal-edge-rule-unresolved");
        }
        if motor
            && !verified_medium
            && (origin.terrain == Terrain::SaltMarsh
                || dest.terrain == Terrain::SaltMarsh
                || dest.terrain == Terrain::Desert)
        {
            return unknown("motorised-vehicle-class-unverified");
        }
        if motor && (origin.terrain == Terrain::SaltMarsh || dest.terrain == Terrain::SaltMarsh) {
            return if road || track {
                unknown("salt-marsh-vehicle-route-conflict")
            } else {
                prohibited("salt-marsh-off-route-vehicle")
            };
        }
        if (dest.terrain == Terrain::Swamp || origin.terrain == Terrain::Swamp) && !road && !rail {
            return prohibited("swamp-road-or-rail-only");
        }
        if rain
            && (f.contains(&Feature::MajorRiver) || f.contains(&Feature::MinorRiver))
            && !road
            && !rail
        {
            return prohibited("rainstorm-river-needs-road-or-rail");
        }
        if rain
            && motor
            && (origin.terrain == Terrain::Delta || dest.terrain == Terrain::Delta)
            && !road
            && !rail
        {
            return prohibited("rainstorm-delta-vehicle-needs-road-or-rail");
        }
        let flooded = rain && f.contains(&Feature::Wadi);
        if flooded && !road && !rail {
            return prohibited("rainstorm-wadi-needs-road-or-rail");
        }
        if f.contains(&Feature::MajorRiver) && !road && !rail {
            return if motor {
                prohibited("motorised-major-river-needs-road-or-rail")
            } else {
                unknown("foot-major-river-source-conflict")
            };
        }
        let terrain = serde_json::to_value(dest.terrain).unwrap();
        let effective_track = track || road && rain;
        let base = if (road && !rain) || (rail && dest.terrain == Terrain::Swamp) {
            self.quarter_cost("hex", "road", mode)
        } else {
            self.quarter_cost("hex", terrain.as_str().unwrap(), mode)
        };
        let Some(mut cost) = base else {
            return unknown("terrain-cost-unresolved");
        };
        if effective_track {
            cost /= 2;
        }
        // A road cancels other terrain and edge costs except special motor
        // escarpments and flooded wadi. Road-down handling is not explicit.
        if road && motor && f.contains(&Feature::Escarpment) {
            return unknown("motorised-road-down-escarpment-unresolved");
        }
        if road && !rain {
            if flooded {
                cost += 8;
            }
            return CrossingCost::hypothetical(cost);
        }
        for feature in f {
            let key = match feature {
                Feature::Ridge => "ridge",
                Feature::Slope => match elevation {
                    Elevation::Up => "up-slope",
                    Elevation::Down => "down-slope",
                    Elevation::None => return unknown("elevation-unresolved"),
                },
                Feature::Escarpment => {
                    if motor && !track {
                        return prohibited("motorised-down-escarpment-needs-track");
                    }
                    match elevation {
                        Elevation::Up => "up-escarpment",
                        Elevation::Down => "down-escarpment",
                        Elevation::None => return unknown("elevation-unresolved"),
                    }
                }
                Feature::Wadi if flooded => {
                    cost += 8;
                    continue;
                }
                Feature::Wadi => "wadi",
                Feature::MajorRiver if (rail || road) && motor => continue,
                Feature::MajorRiver if rail || road => {
                    return unknown("foot-major-river-rail-cost-unresolved");
                }
                Feature::MajorRiver => "major-river",
                Feature::MinorRiver => "minor-river",
                _ => continue,
            };
            let Some(mut extra) = self.quarter_cost("hexside", key, mode) else {
                return unknown("edge-cost-unresolved");
            };
            if effective_track
                && !(motor && *feature == Feature::Escarpment && elevation == Elevation::Down)
            {
                extra /= 2;
            }
            cost += extra;
        }
        CrossingCost::hypothetical(cost)
    }
    /// Bounded Dijkstra through only positive, source-resolved land edges.
    /// Reverse search evaluates actual reversed crossings, not reversed costs.
    pub(crate) fn supply_paths(
        &self,
        start: &HexId,
        mode: PreviewMode,
        rain: bool,
        budget: u32,
        reverse: bool,
    ) -> BTreeMap<HexId, SupplyTracePath> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let mut best = BTreeMap::new();
        let mut pending = BinaryHeap::new();
        if self.hex(start).is_none_or(|h| h.terrain == Terrain::Sea)
            || mode == PreviewMode::Unresolved
            || budget == 0
            || budget > 200
        {
            return best;
        }
        best.insert(
            start.clone(),
            SupplyTracePath {
                cp_quarters: 0,
                steps: vec![],
            },
        );
        pending.push(Reverse((0u32, start.clone())));
        while let Some(Reverse((cost, node))) = pending.pop() {
            if best[&node].cp_quarters != cost {
                continue;
            }
            let prefix = best[&node].steps.clone();
            for edge in self.edges.get(&node).into_iter().flat_map(|m| m.values()) {
                let next = &edge.destination;
                let (from, to, e) = if reverse {
                    (
                        next,
                        &node,
                        self.edge(next, &node).expect("symmetric geometry"),
                    )
                } else {
                    (&node, next, edge)
                };
                let (a, b) = (self.hex(from).unwrap(), self.hex(to).unwrap());
                let elevation = match &e.higher_hex {
                    Some(up) if up == to => Elevation::Up,
                    Some(_) => Elevation::Down,
                    None => Elevation::None,
                };
                let mut cheapest = None;
                for route in [RouteKind::OffRoute, RouteKind::Road, RouteKind::Track] {
                    if !Self::has_route(e, route) {
                        continue;
                    }
                    let c = self.crossing_cost(
                        a,
                        b,
                        e,
                        elevation,
                        mode,
                        false,
                        false,
                        mode == PreviewMode::Motorised,
                        route,
                        rain,
                    );
                    if c.status == CrossingStatus::Hypothetical
                        && let Some(n) = c.cp_quarters
                        && n > 0
                        && cheapest.is_none_or(|(old, _)| n < old)
                    {
                        cheapest = Some((n, route));
                    }
                }
                let Some((n, route)) = cheapest else {
                    continue;
                };
                let total = cost + n;
                if total > budget || best.get(next).is_some_and(|old| old.cp_quarters <= total) {
                    continue;
                }
                let step = SupplyTraceStep {
                    from: from.clone(),
                    to: to.clone(),
                    direction: e.direction,
                    features: e.features.clone(),
                    seam: e.seam,
                    route,
                    cp_quarters: n,
                };
                let mut steps = prefix.clone();
                if reverse {
                    steps.insert(0, step);
                } else {
                    steps.push(step);
                }
                best.insert(
                    next.clone(),
                    SupplyTracePath {
                        cp_quarters: total,
                        steps,
                    },
                );
                pending.push(Reverse((total, next.clone())));
            }
        }
        best
    }

    pub fn nearby(
        &self,
        a: &HexId,
        target: Option<&HexId>,
        mode: PreviewMode,
    ) -> Result<Vec<NearbyHex>, String> {
        self.nearby_with_context(a, target, mode, false, false, false)
    }
    pub fn nearby_with_context(
        &self,
        a: &HexId,
        target: Option<&HexId>,
        mode: PreviewMode,
        partial: bool,
        immobile: bool,
        verified_medium: bool,
    ) -> Result<Vec<NearbyHex>, String> {
        if !self.hexes.contains_key(a) {
            return Err("unknown source hex".to_owned());
        }
        if target.is_some_and(|b| self.edge(a, b).is_none()) {
            return Err("destination is not adjacent".to_owned());
        }
        let mut out = Vec::new();
        for e in self
            .edges
            .get(a)
            .into_iter()
            .flat_map(|m| m.values())
            .filter(|e| target.is_none_or(|b| b == &e.destination))
        {
            let h = self.hex(&e.destination).unwrap().clone();
            let elevation = match &e.higher_hex {
                Some(up) if up == &e.destination => Elevation::Up,
                Some(_) => Elevation::Down,
                None => Elevation::None,
            };
            let terrain = serde_json::to_value(h.terrain).unwrap();
            let key = match mode {
                PreviewMode::Foot => "non_mot",
                PreviewMode::Motorised => "mot",
                PreviewMode::Unresolved => "",
            };
            let (base, status) = if h.terrain == Terrain::Sea {
                (None, "sea-not-land")
            } else if matches!(
                h.terrain,
                Terrain::SaltMarsh | Terrain::Swamp | Terrain::Desert
            ) {
                (None, "conditional-terrain")
            } else if mode == PreviewMode::Unresolved {
                (None, "unit-mode-unresolved")
            } else if !e.features.is_empty() {
                (None, "edge-or-route-conditional")
            } else if let Some(cp) = self
                .terrain_table
                .get(&("hex".to_owned(), terrain.as_str().unwrap().to_owned()))
                .and_then(|v| v[key].as_f64())
            {
                (Some(cp), "terrain-only")
            } else {
                (None, "source-cost-unresolved")
            };
            let route_options = self.route_options(
                self.hex(a).unwrap(),
                &h,
                e,
                elevation,
                mode,
                partial,
                immobile,
                verified_medium,
            );
            let zoc_edge_status = if h.terrain == Terrain::Sea
                || e.features.contains(&Feature::MajorRiver)
                || e.features.contains(&Feature::Escarpment)
            {
                "source-edge-blocked"
            } else {
                "entry-eligibility-unresolved"
            };
            out.push(NearbyHex {
                destination: h,
                direction: e.direction,
                features: e.features.clone(),
                higher_hex: e.higher_hex.clone(),
                elevation,
                seam: e.seam,
                base_terrain_cp: base,
                cost_status: status,
                route_options,
                own_stack: None,
                own_supply: None,
                zoc_edge_status,
            });
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpeningMapPreview {
    pub schema: &'static str,
    pub viewer_side: String,
    pub unit_id: String,
    pub origin: MapHex,
    pub mode: PreviewMode,
    pub movement_allowance: Option<u64>,
    pub route_mode: &'static str,
    pub origin_stack: crate::opening_stacking::OpeningStackReport,
    pub origin_supply: crate::opening_supply::DirectOpeningSupply,
    pub supply_tariff: crate::opening_supply::AbstractOpeningTariff,
    pub origin_affordability: crate::opening_supply::DirectOpeningAffordability,
    pub supply_trace: crate::opening_supply_trace::OpeningSupplyTrace,
    pub holding_box_counters: u32,
    pub capability_flags: u16,
    pub neighbors: Vec<NearbyHex>,
    pub execution_permitted: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(s: &str) -> HexId {
        HexId::new(s).unwrap()
    }
    #[test]
    fn supply_path_exact_boundaries_and_directions() {
        let g = MapGraph::load_checkout().unwrap();
        for reverse in [false, true] {
            let paths = g.supply_paths(&id("C3926"), PreviewMode::Motorised, false, 8, reverse);
            let p = &paths[&id("C3925")];
            assert_eq!(p.cp_quarters, 8);
            assert_eq!(p.steps.len(), 1);
            assert_eq!(
                p.steps[0].from,
                if reverse { id("C3925") } else { id("C3926") }
            );
            assert_eq!(
                p.steps[0].to,
                if reverse { id("C3926") } else { id("C3925") }
            );
            assert!(
                !g.supply_paths(&id("C3926"), PreviewMode::Motorised, false, 7, reverse)
                    .contains_key(&id("C3925"))
            );
            let p = g.supply_paths(&id("E1730"), PreviewMode::Foot, false, 4, reverse);
            assert_eq!(p[&id("E1830")].cp_quarters, 4);
            assert!(
                !g.supply_paths(&id("E1730"), PreviewMode::Foot, false, 3, reverse)
                    .contains_key(&id("E1830"))
            );
            assert!(!p.contains_key(&id("E1829")));
            for path in paths.values() {
                assert_eq!(
                    path.cp_quarters,
                    path.steps.iter().map(|s| s.cp_quarters).sum::<u32>()
                );
                assert!(path.steps.iter().all(|s| s.route != RouteKind::Railroad));
            }
        }
        assert!(
            g.supply_paths(&id("C3926"), PreviewMode::Unresolved, false, 8, false)
                .is_empty()
        );
    }
    #[test]
    fn source_graph_oracle_and_direction() {
        let g = MapGraph::load_checkout().unwrap();
        assert_eq!(g.hexes.len(), 7073);
        assert_eq!(g.edges.values().map(BTreeMap::len).sum::<usize>(), 41448);
        assert_eq!(
            g.edges
                .iter()
                .filter(|(a, _)| a.as_str().starts_with('M'))
                .map(|(_, v)| v.len())
                .sum::<usize>(),
            316
        );
        assert!(g.edges.iter().all(|(a, es)| {
            es.values()
                .all(|e| a.as_str().starts_with('M') == e.destination.as_str().starts_with('M'))
        }));
        assert_eq!(g.boundaries().len(), 139);
        let e = g.edge(&id("C3922"), &id("C4021")).unwrap();
        assert_eq!(e.direction, Direction::NW);
        assert_eq!(e.higher_hex, Some(id("C4021")));
        assert!(
            e.features.contains(&Feature::Escarpment)
                && e.features.contains(&Feature::UnfinishedRoad)
        );
        let rev = g.edge(&id("C4021"), &id("C3922")).unwrap();
        assert_eq!(rev.direction, Direction::SE);
        assert_eq!(rev.higher_hex, e.higher_hex);
        assert!(g.edge(&id("A1233"), &id("B1201")).unwrap().seam);
        assert!(g.edge(&id("A1233"), &id("M0500")).is_none());
        let v = g
            .nearby(&id("C3926"), Some(&id("C3925")), PreviewMode::Foot)
            .unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].direction, Direction::W);
        assert_eq!(v[0].base_terrain_cp, Some(2.0));
        assert!(
            g.nearby(&id("C3926"), Some(&id("C4021")), PreviewMode::Foot)
                .is_err()
        );
        assert_eq!(
            g.nearby(&id("C3922"), Some(&id("C4021")), PreviewMode::Motorised)
                .unwrap()[0]
                .elevation,
            Elevation::Up
        );
    }
    #[test]
    fn sheet_query_is_bounded_and_source_complete() {
        let g = MapGraph::load_checkout().unwrap();
        let mut total = 0;
        for sheet in ["A", "B", "C", "D", "E", "M"] {
            let v = g.sheet_view(sheet).unwrap();
            let cells = v["cells"].as_array().unwrap();
            total += cells.len();
            assert!(!cells.is_empty());
            assert!(serde_json::to_vec(&v).unwrap().len() < 1024 * 1024);
            assert!(cells.iter().all(|c| c["sheet"] == sheet));
            if sheet == "E" {
                assert!(
                    cells
                        .iter()
                        .all(|c| !c["id"].as_str().unwrap().ends_with("00"))
                );
            }
            if sheet == "M" {
                assert!(
                    v["edges"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|e| e["seam"] == false)
                );
            }
            if sheet == "D" {
                assert!(
                    v["edges"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|e| e["seam"] == true && e["to"].as_str().unwrap().starts_with("E"))
                );
            }
        }
        assert_eq!(total, 7073);
        assert!(g.sheet_view("Z").is_err());
    }
    #[test]
    fn source_crossing_options_exact_quarters_and_conditions() {
        let g = MapGraph::load_checkout().unwrap();
        let options = |a: &str, b: &str, mode| {
            g.nearby(&id(a), Some(&id(b)), mode)
                .unwrap()
                .remove(0)
                .route_options
        };
        let cost =
            |rows: &[RouteOption], route| rows.iter().find(|r| r.route == route).unwrap().clone();
        let french = options("C3926", "C3826", PreviewMode::Motorised);
        assert_eq!(
            cost(&french, RouteKind::OffRoute).normal.cp_quarters,
            Some(8)
        );
        assert_eq!(cost(&french, RouteKind::Track).normal.cp_quarters, Some(4));
        let unfinished = options("C3926", "C3825", PreviewMode::Motorised);
        assert_eq!(
            cost(&unfinished, RouteKind::Track).normal.cp_quarters,
            Some(4)
        );
        assert!(!unfinished.iter().any(|r| r.route == RouteKind::Road));
        let up = options("C3922", "C4021", PreviewMode::Motorised);
        assert!(
            up.iter()
                .all(|r| r.normal.status == CrossingStatus::Prohibited
                    && r.rainstorm.status == CrossingStatus::Prohibited)
        );
        let down = options("A4133", "A4132", PreviewMode::Motorised);
        assert_eq!(cost(&down, RouteKind::Track).normal.cp_quarters, Some(36));
        assert_eq!(
            cost(&down, RouteKind::OffRoute).normal.status,
            CrossingStatus::Prohibited
        );
        let wadi = options("A1320", "A1321", PreviewMode::Motorised);
        assert_eq!(
            cost(&wadi, RouteKind::OffRoute).normal.cp_quarters,
            Some(24)
        );
        assert_eq!(
            cost(&wadi, RouteKind::OffRoute).rainstorm.status,
            CrossingStatus::Prohibited
        );
        let flooded = options("A2307", "A2406", PreviewMode::Motorised);
        assert_eq!(cost(&flooded, RouteKind::Road).normal.cp_quarters, Some(2));
        assert_eq!(
            cost(&flooded, RouteKind::Road).rainstorm.cp_quarters,
            Some(12)
        );
        let rail = options("E3211", "E3312", PreviewMode::Motorised);
        assert_eq!(cost(&rail, RouteKind::Railroad).normal.cp_quarters, Some(2));
        assert_eq!(
            cost(&rail, RouteKind::OffRoute).normal.status,
            CrossingStatus::Prohibited
        );
        let river = options("E0127", "E0128", PreviewMode::Foot);
        assert_eq!(
            cost(&river, RouteKind::OffRoute).normal.status,
            CrossingStatus::Unresolved
        );
        let quarter_city = options("C4707", "C4807", PreviewMode::Motorised);
        assert_eq!(
            cost(&quarter_city, RouteKind::Track).normal.cp_quarters,
            Some(5)
        ); // 1/4 city + 1 down-slope
        let stub = options("A2022", "A2123", PreviewMode::Foot);
        assert_eq!(
            cost(&stub, RouteKind::Road).normal.reason,
            "route-endpoint-unverified"
        );
        assert_eq!(cost(&stub, RouteKind::OffRoute).normal.cp_quarters, Some(8));
        let delta = options("E1730", "E1629", PreviewMode::Motorised);
        assert_eq!(
            cost(&delta, RouteKind::OffRoute).rainstorm.status,
            CrossingStatus::Prohibited
        );
        let generic_desert = options("A0127", "A0128", PreviewMode::Motorised);
        assert_eq!(
            cost(&generic_desert, RouteKind::OffRoute).normal.reason,
            "motorised-vehicle-class-unverified"
        );
        let known_desert = g
            .nearby_with_context(
                &id("A0127"),
                Some(&id("A0128")),
                PreviewMode::Motorised,
                false,
                false,
                true,
            )
            .unwrap();
        assert_eq!(
            known_desert[0].route_options[0].normal.cp_quarters,
            Some(16)
        );
        let generic_marsh = options("A0119", "A0118", PreviewMode::Motorised);
        assert_eq!(
            generic_marsh[0].normal.reason,
            "motorised-vehicle-class-unverified"
        );
        let known_marsh = g
            .nearby_with_context(
                &id("A0119"),
                Some(&id("A0118")),
                PreviewMode::Motorised,
                false,
                false,
                true,
            )
            .unwrap();
        assert_eq!(
            known_marsh[0].route_options[0].normal.status,
            CrossingStatus::Prohibited
        );
        let partial = g
            .nearby_with_context(
                &id("C4131"),
                Some(&id("C4132")),
                PreviewMode::Foot,
                true,
                false,
                false,
            )
            .unwrap();
        assert!(
            partial[0]
                .route_options
                .iter()
                .all(|r| r.normal.reason == "partial-motorisation-mixed-mode")
        );
    }
    #[test]
    fn changed_source_pin_rejected() {
        let root = std::env::temp_dir().join(format!("cna-map-pin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data/map")).unwrap();
        std::fs::write(root.join(PINS[0].0), b"{}").unwrap();
        assert!(
            MapGraph::load(&root)
                .err()
                .unwrap()
                .contains("pin mismatch")
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
