//! Source-pinned static map graph. No pathfinding, occupancy or movement order.
use cna_clock::entities::HexId;
use cna_clock::event_log::canonical_state_hash;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const PINS: [(&str, &str); 6] = [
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
    terrain_table: BTreeMap<String, Value>,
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
fn source_bytes(root: &Path, path: &str, expected: &str) -> Result<Vec<u8>, String> {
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
            .filter(|r| r["kind"] == "hex")
            .map(|r| (r["terrain"].as_str().unwrap().to_owned(), r["cp"].clone()))
            .collect();
        let mut graph = Self {
            hexes: BTreeMap::new(),
            edges: BTreeMap::new(),
            boundaries: Vec::new(),
            terrain_table,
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
    pub fn boundaries(&self) -> &[MapBoundary] {
        &self.boundaries
    }
    pub fn edge(&self, a: &HexId, b: &HexId) -> Option<&MapEdge> {
        self.edges.get(a)?.values().find(|e| &e.destination == b)
    }
    pub fn nearby(
        &self,
        a: &HexId,
        target: Option<&HexId>,
        mode: PreviewMode,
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
                .get(terrain.as_str().unwrap())
                .and_then(|v| v[key].as_f64())
            {
                (Some(cp), "terrain-only")
            } else {
                (None, "source-cost-unresolved")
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
