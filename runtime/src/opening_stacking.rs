//! Source-pinned owner-only opening stack census. No movement or setup edits.
use crate::map_geometry::{MapGraph, Terrain, source_bytes};
use crate::session_handoff::{
    OpeningLogisticsLedger, OpeningPaperAssignment, OpeningUnitRegistry, PromotedOpeningStrength,
};
use cna_clock::entities::{HexId, LocationNode, RuntimeUnitId, UnitLocation};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const PINS: [(&str, &str); 14] = [
    (
        "data/oa/it.json",
        "04c0d7ed85c90c60f47b009669d277218079fc1dd847621887d8c70a34ff080c",
    ),
    (
        "data/oa/cw.json",
        "456fce8a1e2917cb3ad2488ba8cde5f5f418a8bd08190fdf0e25c70202fdebe2",
    ),
    (
        "data/tables/unit-characteristics.json",
        "1bdba3d7b82ed934cd42af8414a451c06f7dd05fe6f20bbb8d3f5d4eba691a44",
    ),
    (
        "data/tables/weapon-systems.json",
        "1d42754e43dba22328753ef449a895236fcbf08210a0fbc9646ee2b56e600dbe",
    ),
    (
        "data/tables/stacking-point-values.json",
        "3c67dea2606d2b07973842894ab6d90885369724940b561fce7ac8f66869ffd9",
    ),
    (
        "data/tables/formation-organisation.json",
        "6089e800c8faec94acc4f7ff62958e21f5f801db14b5d1d1e2a6c29de62ea9c4",
    ),
    (
        "rules/50-stacking-and-zoc.md",
        "3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc",
    ),
    (
        "rulings/R-189.md",
        "8f5b17fb6c78ebc8f215a4fd48d0c68633942f80059957c6a307701206ea24de",
    ),
    (
        "rulings/R-141.md",
        "bb31d6c251d5b0ff208492e06bd7b8ead3e26f0c42511c90808fb92d17c83071",
    ),
    (
        "rulings/R-142.md",
        "541c4d373f7c06c17e92f30282c6f54b346f297920f42c0faf4eb88727ae684c",
    ),
    (
        "rules/10-units-and-state.md",
        "09362ea60871dbcd933f735f21b4fc4d136e488cf9e4f9eed507cfb4a9e44c78",
    ),
    (
        "rules/60-combat.md",
        "15f65c545f2e40d0c759ff422e354776338919d4d9c159fceb543b9e019e96aa",
    ),
    (
        "rulings/R-164.md",
        "5ce347af5fd949a1726ae7f9888480de2babf181d2182146b61ce163e1d25587",
    ),
    (
        "data/errata/INDEX.md",
        "f1584592772fbffabdefa1243621aa51c9aa74422eb73207c6e537cf9cc09c37",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShellQuota {
    pub slots: u32,
    pub matched_lower: u32,
    pub matched_upper: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StackContribution {
    pub unit_id: String,
    pub sp_lower: u32,
    pub sp_upper: u32,
    pub shell: Option<bool>,
    pub quota: Option<ShellQuota>,
    pub possible_tiny: bool,
    pub reason: &'static str,
}

/// Source-rated input bounds, BEFORE unknown cohesion/ammo and any declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpeningZocInputs {
    pub combat_sp_lower: u32,
    pub combat_sp_upper: u32,
    pub raw_defence_lower: u64,
    pub raw_defence_upper: Option<u64>,
    pub cohesion_known: bool,
    pub qualification: &'static str,
    pub declaration_permitted: bool,
}
impl Default for OpeningZocInputs {
    fn default() -> Self {
        Self {
            combat_sp_lower: 0,
            combat_sp_upper: 0,
            raw_defence_lower: 0,
            raw_defence_upper: Some(0),
            cohesion_known: false,
            qualification: "below-input-threshold",
            declaration_permitted: false,
        }
    }
}
impl OpeningZocInputs {
    fn finish(&mut self) {
        self.qualification =
            if self.combat_sp_upper <= 1 || self.raw_defence_upper.is_some_and(|u| u < 10) {
                "below-input-threshold"
            } else if self.combat_sp_lower > 1 && self.raw_defence_lower >= 10 {
                "cohesion-and-availability-unresolved"
            } else {
                "threshold-input-unresolved"
            };
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpeningStackReport {
    pub hex_id: HexId,
    pub terrain_ceiling: Option<u32>,
    pub sp_lower: u32,
    pub sp_upper: u32,
    pub unknown_roots: u32,
    pub confirmed_counters: u32,
    pub counted_roots: u32,
    pub attached_counters: u32,
    pub discretionary_counters: u32,
    pub possible_tiny: u32,
    pub tiny_ceiling: Option<u32>,
    pub tiny_status: &'static str,
    pub unattached_motorisation_points: u64,
    pub road_space_limit: u32,
    pub road_occupancy_known: bool,
    pub status: &'static str,
    pub forced_exception_ceiling: Option<u32>,
    pub roots: Vec<StackContribution>,
    pub zoc_inputs: OpeningZocInputs,
}
#[derive(Debug, Clone, Default)]
pub struct OpeningStackSnapshot {
    pub occupied: BTreeMap<HexId, OpeningStackReport>,
    pub holding_box_counters: u32,
}
impl OpeningStackSnapshot {
    pub fn report(&self, graph: &MapGraph, hex: &HexId) -> Result<OpeningStackReport, String> {
        if let Some(row) = self.occupied.get(hex) {
            return Ok(row.clone());
        }
        let h = graph.hex(hex).ok_or("unknown stack hex")?;
        Ok(empty_report(
            hex.clone(),
            graph.stack_ceiling(hex),
            h.terrain,
        ))
    }
}
fn empty_report(
    hex_id: HexId,
    terrain_ceiling: Option<u32>,
    terrain: Terrain,
) -> OpeningStackReport {
    OpeningStackReport {
        hex_id,
        terrain_ceiling,
        sp_lower: 0,
        sp_upper: 0,
        unknown_roots: 0,
        confirmed_counters: 0,
        counted_roots: 0,
        attached_counters: 0,
        discretionary_counters: 0,
        possible_tiny: 0,
        tiny_ceiling: (terrain != Terrain::MajorCity).then_some(5),
        tiny_status: if terrain == Terrain::MajorCity {
            "no-major-city-limit"
        } else {
            "within-upper-bound"
        },
        unattached_motorisation_points: 0,
        road_space_limit: 5,
        road_occupancy_known: false,
        status: if terrain_ceiling.is_some() {
            "within-terrain-bound"
        } else {
            "no-land-ceiling"
        },
        forced_exception_ceiling: None,
        roots: vec![],
        zoc_inputs: OpeningZocInputs::default(),
    }
}
#[derive(Clone)]
struct SourceUnit {
    oa: Value,
    chart: Value,
    formation: String,
}
struct SourceTables {
    units: BTreeMap<String, SourceUnit>,
    formation_rows: Vec<Value>,
    weapon_rows: BTreeMap<String, Value>,
    sp: BTreeMap<String, u32>,
}
impl SourceTables {
    fn load() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        let bytes = PINS
            .iter()
            .map(|(p, h)| source_bytes(&root, p, h))
            .collect::<Result<Vec<_>, _>>()?;
        let read = |i: usize| serde_json::from_slice::<Value>(&bytes[i]).map_err(|e| e.to_string());
        let char_rows = read(2)?;
        let chars = char_rows["rows"]
            .as_array()
            .ok_or("characteristics missing")?
            .iter()
            .map(|r| {
                (
                    (
                        r["nation"].as_str().unwrap(),
                        r["id_code"].as_str().unwrap(),
                    ),
                    r,
                )
            })
            .collect::<BTreeMap<_, _>>();
        let mut units = BTreeMap::new();
        for (i, nation) in [(0, "it"), (1, "cw")] {
            for f in read(i)?["formations"]
                .as_array()
                .ok_or("OA formations missing")?
            {
                for u in f["units"].as_array().ok_or("OA units missing")? {
                    let id = u["id"].as_str().unwrap();
                    if let Some(chart) = chars.get(&(nation, u["id_code"].as_str().unwrap_or("")))
                        && units
                            .insert(
                                id.to_owned(),
                                SourceUnit {
                                    oa: u.clone(),
                                    chart: (*chart).clone(),
                                    formation: f["id"].as_str().unwrap().to_owned(),
                                },
                            )
                            .is_some()
                    {
                        return Err("duplicate OA unit".to_owned());
                    }
                }
            }
        }
        let sp = read(4)?["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["equivalent"].as_str().unwrap().to_owned(),
                    r["sp"].as_u64().unwrap() as u32,
                )
            })
            .collect();
        let weapon_rows = read(3)?["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["id"].as_str().unwrap().to_owned(), r.clone()))
            .collect();
        Ok(Self {
            units,
            formation_rows: read(5)?["rows"].as_array().unwrap().clone(),
            weapon_rows,
            sp,
        })
    }
    fn organisation(&self, u: &SourceUnit) -> Option<&Value> {
        let nation = u.oa["id"].as_str()?.split(':').nth(1)?;
        let org = u.oa["organisation"].as_str()?;
        let mut rows = self.formation_rows.iter().filter(|r| {
            r["nation"] == nation
                && r["parent"] == org
                && r["turns"]["from"].as_u64().unwrap_or(1) == 1
        });
        let first = rows.next()?;
        rows.next().is_none().then_some(first)
    }
}
// Maximum bipartite cardinality: one attached unit may satisfy only one
// counted slot, including any-of alternatives. No name-based equivalence.
fn matching(slots: &[Vec<String>], candidates: &[Vec<String>]) -> u32 {
    fn augment(
        i: usize,
        slots: &[Vec<String>],
        candidates: &[Vec<String>],
        seen: &mut [bool],
        owners: &mut [Option<usize>],
    ) -> bool {
        for (j, slot) in slots.iter().enumerate() {
            if seen[j] || !slot.iter().any(|s| candidates[i].contains(s)) {
                continue;
            }
            seen[j] = true;
            if owners[j].is_none_or(|old| augment(old, slots, candidates, seen, owners)) {
                owners[j] = Some(i);
                return true;
            }
        }
        false
    }
    let mut owners = vec![None; slots.len()];
    for i in 0..candidates.len() {
        augment(
            i,
            slots,
            candidates,
            &mut vec![false; slots.len()],
            &mut owners,
        );
    }
    owners.iter().filter(|x| x.is_some()).count() as u32
}
// The two-battalion brigade exception needs two distinct occupied slots
// and at least one non-shell counter.  A simple non-shell quota cannot
// distinguish one full + one shell from one full + one absent.
fn two_battalion_full(slots: &[Vec<String>], candidates: &[(Vec<String>, bool)]) -> bool {
    slots.len() == 2
        && candidates.iter().enumerate().any(|(i, (a, a_full))| {
            candidates.iter().enumerate().any(|(j, (b, b_full))| {
                i != j
                    && (*a_full || *b_full)
                    && slots[0].iter().any(|s| a.contains(s))
                    && slots[1].iter().any(|s| b.contains(s))
            })
        })
}
fn strength_and_max(s: &PromotedOpeningStrength) -> (Option<u64>, Option<u64>) {
    match s {
        PromotedOpeningStrength::Counter(e) => {
            (e.current_toe_points, e.printed_maximum_toe.as_u64())
        }
        PromotedOpeningStrength::RefinedCounter(e) => (
            Some(e.current_toe_points),
            e.printed_maximum_toe.as_u64().or_else(|| {
                e.component_limits
                    .iter()
                    .map(|v| v.maximum)
                    .sum::<Option<u64>>()
            }),
        ),
        PromotedOpeningStrength::Unknown(e) => (None, e.printed_maximum_toe.as_u64()),
        PromotedOpeningStrength::HeadquartersOwnComponent(_)
        | PromotedOpeningStrength::HeadquartersOwnComponentNotApplicable(_)
        | PromotedOpeningStrength::ConditionalHeadquartersNormalOne(_)
        | PromotedOpeningStrength::ConditionalEngineerNormalOne(_) => (None, None),
    }
}
fn discretionary(req: &str) -> bool {
    [
        ".free-location",
        ".saharan-location",
        ".city-location",
        ".alexandria-location",
    ]
    .iter()
    .any(|v| req.ends_with(v))
}
struct Derive<'a> {
    src: &'a SourceTables,
    reg: &'a OpeningUnitRegistry,
    graph: &'a MapGraph,
    ledger: &'a OpeningLogisticsLedger,
    kids: BTreeMap<RuntimeUnitId, Vec<RuntimeUnitId>>,
    memo: BTreeMap<RuntimeUnitId, StackContribution>,
    pre_exemption_upper: BTreeMap<RuntimeUnitId, u32>,
    visiting: BTreeSet<RuntimeUnitId>,
}
fn combat_type(t: &str) -> bool {
    [
        "Infantry",
        "Tank",
        "Recce",
        "Reconnaissance",
        "Anti-tank",
        "Anti-air",
        "Light Anti-air",
        "Heavy Anti-air",
        "Artillery",
    ]
    .iter()
    .any(|p| t.starts_with(p))
}
fn rating_bounds(rating: &Value, points: u64, conditional: bool) -> (u64, Option<u64>) {
    if let Some(n) = rating.as_u64() {
        let raw = n * points;
        return (if conditional { 0 } else { raw }, Some(raw));
    }
    if rating.is_null() {
        return (0, Some(0));
    }
    if let Some(n) = rating
        .as_str()
        .and_then(|s| s.strip_prefix('('))
        .and_then(|s| s.strip_suffix(')'))
        .and_then(|s| s.parse::<u64>().ok())
    {
        return (0, Some(n * points));
    }
    (0, None)
}
impl Derive<'_> {
    // True/false bounds for whether at least one actual combat counter is
    // present in a root tree; unknown TOE cannot become a known combat unit.
    fn combat_presence(&self, id: &RuntimeUnitId) -> (bool, bool) {
        let (_, m) = self.reg.get(id).unwrap();
        let t = self.src.units[id.as_str()].chart["unit_type"]
            .as_str()
            .unwrap_or("");
        let mut presence = if combat_type(t) {
            match m.strength.counter_points() {
                Some(n) => (n > 0, n > 0),
                None => (false, true),
            }
        } else if t == "Headquarters" {
            match &m.strength {
                PromotedOpeningStrength::HeadquartersOwnComponent(e)
                    if e.current_toe_points > 0 =>
                {
                    (false, true)
                }
                _ => (false, false),
            }
        } else {
            (false, false)
        };
        for kid in self.kids.get(id).into_iter().flatten() {
            let p = self.combat_presence(kid);
            presence.0 |= p.0;
            presence.1 |= p.1;
        }
        presence
    }
    // A mixed or unknown formation cannot inherit its whole stack lower
    // bound as qualifying combat SP merely because one child is combat.
    fn fully_combat_supported(&self, id: &RuntimeUnitId) -> bool {
        let (_, m) = self.reg.get(id).unwrap();
        let t = self.src.units[id.as_str()].chart["unit_type"]
            .as_str()
            .unwrap_or("");
        let kids = self.kids.get(id).map(Vec::as_slice).unwrap_or(&[]);
        let own = if t == "Headquarters" {
            !kids.is_empty()
        } else {
            combat_type(t) && m.strength.counter_points().is_some_and(|p| p > 0)
        };
        own && kids.iter().all(|kid| self.fully_combat_supported(kid))
    }
    fn raw_defence_tree(&self, id: &RuntimeUnitId) -> (u64, Option<u64>) {
        let (_, m) = self.reg.get(id).unwrap();
        let chart = &self.src.units[id.as_str()].chart;
        let t = chart["unit_type"].as_str().unwrap_or("");
        let own_hq = matches!(
            m.strength,
            PromotedOpeningStrength::HeadquartersOwnComponent(_)
        );
        let own = if combat_type(t)
            || own_hq
            || (t != "Headquarters" && !chart["close_assault_defence"].is_null())
        {
            let (points, weapons) = match &m.strength {
                PromotedOpeningStrength::Counter(e) => {
                    (e.current_toe_points, &e.weapon_system_points[..])
                }
                PromotedOpeningStrength::RefinedCounter(e)
                | PromotedOpeningStrength::HeadquartersOwnComponent(e) => {
                    (Some(e.current_toe_points), &e.weapon_system_points[..])
                }
                _ => (None, &[][..]),
            };
            match points {
                None => (0, None),
                Some(0) => (0, Some(0)),
                Some(n) if !weapons.is_empty() => {
                    let sum = weapons.iter().map(|w| w.points).sum::<u64>();
                    if sum != n {
                        (0, None)
                    } else {
                        weapons.iter().fold((0, Some(0)), |(lo, hi), w| {
                            let (l, h) = self
                                .src
                                .weapon_rows
                                .get(&w.weapon_id)
                                .map(|r| {
                                    let conditional = own_hq
                                        || !combat_type(t)
                                        || matches!(
                                            r["class"].as_str(),
                                            Some("artillery" | "anti-air")
                                        );
                                    rating_bounds(
                                        &r["close_assault_defence"],
                                        w.points,
                                        conditional,
                                    )
                                })
                                .unwrap_or((0, None));
                            (lo + l, hi.zip(h).map(|(a, b)| a + b))
                        })
                    }
                }
                Some(_) if chart["close_assault_defence"].is_null() => {
                    // The unit chart delegates tank/gun ratings to weapon
                    // rows; absence of assigned weapon evidence is unknown.
                    (0, None)
                }
                Some(n) => rating_bounds(
                    &chart["close_assault_defence"],
                    n,
                    own_hq
                        || !combat_type(t)
                        || t.starts_with("Artillery")
                        || t.contains("Anti-air"),
                ),
            }
        } else {
            (0, Some(0))
        };
        self.kids
            .get(id)
            .into_iter()
            .flatten()
            .fold(own, |(lo, hi), kid| {
                let (l, h) = self.raw_defence_tree(kid);
                (lo + l, hi.zip(h).map(|(a, b)| a + b))
            })
    }
    fn known_combat_descendant(
        &self,
        id: &RuntimeUnitId,
        seen: &mut BTreeSet<RuntimeUnitId>,
    ) -> bool {
        if !seen.insert(id.clone()) {
            return false;
        }
        self.kids.get(id).into_iter().flatten().any(|child| {
            let source = &self.src.units[child.as_str()];
            let known = self
                .reg
                .get(child)
                .is_some_and(|(_, m)| m.strength.counter_points().is_some_and(|n| n > 0))
                && !source.chart["unit_type"]
                    .as_str()
                    .is_some_and(|u| u.contains("Engineer") || u.contains("Construction"));
            known || self.known_combat_descendant(child, seen)
        })
    }
    fn solve(&mut self, id: &RuntimeUnitId) -> Result<StackContribution, String> {
        if let Some(r) = self.memo.get(id) {
            return Ok(r.clone());
        }
        if !self.visiting.insert(id.clone()) {
            return Err("stack attachment cycle".to_owned());
        }
        let (unit, m) = self.reg.get(id).ok_or("stack unit missing")?;
        let source = self
            .src
            .units
            .get(id.as_str())
            .ok_or("stack OA identity missing")?;
        let UnitLocation::At(LocationNode::Hex(hex)) = unit.location() else {
            return Err("stack requires map hex".to_owned());
        };
        let terrain = self.graph.hex(hex).ok_or("stack map node missing")?;
        let eq = source.chart["equivalent"]
            .as_str()
            .ok_or("source equivalent missing")?;
        let eq = if eq == "by-unit" {
            source.oa["equivalent"].as_str().unwrap_or(eq)
        } else {
            eq
        };
        let mut r = StackContribution {
            unit_id: id.as_str().to_owned(),
            sp_lower: 0,
            sp_upper: 0,
            shell: None,
            quota: None,
            possible_tiny: false,
            reason: "source-equivalent",
        };
        let children = self.kids.get(id).cloned().unwrap_or_default();
        if eq == "hq" {
            if children.is_empty() {
                r.reason = "empty-hq";
                r.shell = Some(true);
            } else if let Some(org) = self.src.organisation(source) {
                let full = org["sp"].as_u64().ok_or("organisation SP missing")? as u32;
                let shell_sp = if full == 5 {
                    self.src.sp["super-brigade"]
                } else {
                    self.src.sp["battalion"]
                };
                let slots = org["components"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|r| r["counts_for_shell"] == true)
                    .flat_map(|r| {
                        let alternatives = r["any_of"]
                            .as_array()
                            .map(|a| a.iter().map(|x| x.as_str().unwrap().to_owned()).collect())
                            .unwrap_or_else(|| vec![r["unit"].as_str().unwrap().to_owned()]);
                        vec![alternatives; r["count"].as_u64().unwrap() as usize]
                    })
                    .collect::<Vec<_>>();
                let mut lower = vec![];
                let mut upper = vec![];
                let mut all_lower = vec![];
                let mut all_upper = vec![];
                for child in children {
                    let v = self.solve(&child)?;
                    let (_, cm) = self.reg.get(&child).unwrap();
                    // Divisions count assigned AND physically attached units.
                    if full==5&&!cm.organisation.as_ref().is_some_and(|o|matches!(&o.assigned_to,OpeningPaperAssignment::Assigned(p) if p.as_str()==id.as_str())){continue;}
                    let oa = &self.src.units[child.as_str()].oa;
                    let fills = oa["fills"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect::<Vec<_>>();
                    all_lower.push((fills.clone(), v.shell == Some(false)));
                    if v.shell == Some(false) {
                        lower.push(fills.clone());
                    }
                    let mut possible = fills;
                    possible.extend(
                        oa["fills_part"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(str::to_owned),
                    );
                    all_upper.push((possible.clone(), v.shell != Some(true)));
                    if v.shell != Some(true) {
                        upper.push(possible);
                    }
                }
                let n = slots.len() as u32;
                let lo = matching(&slots, &lower);
                let hi = matching(&slots, &upper);
                let is_shell = |matched: u32, all: &[(Vec<String>, bool)]| {
                    if full == 5 {
                        matched * 2 <= n
                    } else if n == 2 {
                        !two_battalion_full(&slots, all)
                    } else {
                        matched * 3 < n * 2
                    }
                };
                r.quota = Some(ShellQuota {
                    slots: n,
                    matched_lower: lo,
                    matched_upper: hi,
                });
                if n == 0 {
                    r.sp_upper = full;
                    r.reason = "shell-slot-source-unresolved";
                } else if is_shell(hi, &all_upper) {
                    r.shell = Some(true);
                    r.sp_lower = shell_sp;
                    r.sp_upper = shell_sp;
                    r.reason = "formation-shell";
                } else if !is_shell(lo, &all_lower) {
                    r.shell = Some(false);
                    r.sp_lower = full;
                    r.sp_upper = full;
                    r.reason = "formation-full";
                } else {
                    r.sp_lower = shell_sp;
                    r.sp_upper = full;
                    r.reason = "formation-shell-unresolved";
                }
            } else {
                r.sp_upper = if source.oa["echelon"] == "division" {
                    self.src.sp["division"]
                } else {
                    self.src.sp["super-brigade"]
                };
                r.reason = "organisation-chart-unresolved";
            }
        } else if eq == "company" {
            r.shell = Some(false);
            r.possible_tiny = true;
            r.reason = "zero-company-printed-marker-unverified";
        } else if eq == "brigade" {
            r.sp_lower = self.src.sp["brigade"];
            r.sp_upper = r.sp_lower;
            r.shell = Some(false);
            r.reason = "single-brigade-equivalent";
        } else if eq == "battalion" {
            let (points, max) = strength_and_max(&m.strength);
            let factor = if source.chart["unit_type"]
                .as_str()
                .is_some_and(|v| v.starts_with("Artillery"))
            {
                4
            } else {
                2
            };
            r.sp_upper = self.src.sp["battalion"];
            if let (Some(p), Some(max)) = (points, max)
                && max > 0
            {
                let shell = p * factor < max;
                r.shell = Some(shell);
                if shell {
                    r.sp_upper = 0;
                    r.possible_tiny = true;
                    r.reason = "battalion-shell";
                } else {
                    r.sp_lower = r.sp_upper;
                    r.reason = "battalion-full";
                }
            }
            if r.shell.is_none() {
                r.possible_tiny = true;
                r.reason = "battalion-shell-unresolved";
            }
        } else {
            r.sp_upper = self.src.sp["super-brigade"];
            r.reason = "equivalent-unresolved";
        }
        if eq == "hq" && r.sp_lower > 0 && !self.known_combat_descendant(id, &mut BTreeSet::new()) {
            r.sp_lower = 0;
            r.reason = "formation-combat-component-unresolved";
        }
        self.pre_exemption_upper.insert(id.clone(), r.sp_upper);
        // Named garrison context is NOT a printed G marker. In a settlement
        // preserve uncertainty instead of declaring a free counter.
        if (source.formation.contains("garrison") || id.as_str().contains("garrison"))
            && matches!(
                terrain.settlement.as_deref(),
                Some("village" | "major-city")
            )
            && r.sp_upper > 0
        {
            r.sp_lower = 0;
            r.reason = "garrison-marker-unverified";
        }
        let weapon_points = match &m.strength {
            PromotedOpeningStrength::Counter(e) => Some(&e.weapon_system_points),
            PromotedOpeningStrength::RefinedCounter(e) => Some(&e.weapon_system_points),
            _ => None,
        };
        let pure_aa = weapon_points.is_some_and(|v| {
            !v.is_empty()
                && v.iter().all(|w| {
                    self.src
                        .weapon_rows
                        .get(&w.weapon_id)
                        .is_some_and(|r| r["class"] == "anti-air")
                })
        });
        if pure_aa && children_is_empty(&self.kids, id) {
            if terrain.terrain == Terrain::MajorCity {
                r.sp_lower = 0;
                r.sp_upper = 0;
                r.reason = "pure-aa-major-city";
            } else if r.sp_upper > 0 {
                r.sp_lower = 0;
                r.reason = "aa-site-or-zero-plus-unresolved";
            }
        }
        // 0+ weapon rows do not silently become a printed 0+ counter.
        if source.chart["cpa"] == "0+"
            && !self
                .ledger
                .attached
                .iter()
                .any(|a| &a.unit == id && a.transport_points > 0)
        {
            r.sp_lower = 0;
            r.sp_upper = 0;
            r.reason = "nonmotorised-zero-plus";
        }
        self.visiting.remove(id);
        self.memo.insert(id.clone(), r.clone());
        Ok(r)
    }
}
fn children_is_empty(
    kids: &BTreeMap<RuntimeUnitId, Vec<RuntimeUnitId>>,
    id: &RuntimeUnitId,
) -> bool {
    kids.get(id).is_none_or(Vec::is_empty)
}
pub(crate) fn derive_opening_stacks(
    side: &str,
    contract: &Value,
    reg: &OpeningUnitRegistry,
    ledger: &OpeningLogisticsLedger,
    graph: &MapGraph,
) -> Result<OpeningStackSnapshot, String> {
    let src = SourceTables::load()?;
    let rows = contract["opening_unit_registry"]["by_side"][side]
        .as_array()
        .ok_or("stack source roster absent")?;
    let mut snapshot = OpeningStackSnapshot::default();
    let mut root_ids = Vec::new();
    let mut kids = BTreeMap::<RuntimeUnitId, Vec<RuntimeUnitId>>::new();
    for row in rows {
        let id = RuntimeUnitId::new(row["unit_id"].as_str().unwrap()).map_err(|e| e.to_string())?;
        let (unit, m) = reg
            .get(&id)
            .ok_or("stack census requires all owner placements")?;
        if unit.side().as_str() != side {
            return Err("stack owner differs".to_owned());
        }
        let org = m
            .organisation
            .as_ref()
            .ok_or("stack census requires confirmed owner organisation")?;
        if let UnitLocation::At(LocationNode::Hex(h)) = unit.location() {
            if !org.physical_attachment_resolved() {
                return Err("on-map physical attachment unresolved".to_owned());
            }
            let terrain = graph.hex(h).ok_or("stack hex unknown")?.terrain;
            let report = snapshot
                .occupied
                .entry(h.clone())
                .or_insert_with(|| empty_report(h.clone(), graph.stack_ceiling(h), terrain));
            report.confirmed_counters += 1;
            if discretionary(&m.requirement_id) {
                report.discretionary_counters += 1;
            }
            if let Some(parent) = &org.attached_to {
                let (p, _) = reg.get(parent).ok_or("stack parent absent")?;
                if p.location() != unit.location() || p.side() != unit.side() {
                    return Err("stack parent location or owner differs".to_owned());
                }
                kids.entry(parent.clone()).or_default().push(id);
                report.attached_counters += 1;
            } else {
                root_ids.push(id);
            }
        } else {
            snapshot.holding_box_counters += 1;
        }
    }
    let mut derive = Derive {
        src: &src,
        reg,
        graph,
        ledger,
        kids,
        memo: BTreeMap::new(),
        pre_exemption_upper: BTreeMap::new(),
        visiting: BTreeSet::new(),
    };
    for id in root_ids {
        let (unit, _) = reg.get(&id).unwrap();
        let UnitLocation::At(LocationNode::Hex(hex)) = unit.location() else {
            unreachable!()
        };
        let contribution = derive.solve(&id)?;
        let r = snapshot.occupied.get_mut(hex).unwrap();
        r.counted_roots += 1;
        r.sp_lower += contribution.sp_lower;
        r.sp_upper += contribution.sp_upper;
        r.unknown_roots += u32::from(contribution.sp_lower != contribution.sp_upper);
        r.possible_tiny += u32::from(contribution.possible_tiny);
        let (known, possible) = derive.combat_presence(&id);
        if known && derive.fully_combat_supported(&id) {
            r.zoc_inputs.combat_sp_lower += contribution.sp_lower;
        }
        if possible {
            r.zoc_inputs.combat_sp_upper += derive.pre_exemption_upper[&id];
        }
        let (lo, hi) = derive.raw_defence_tree(&id);
        r.zoc_inputs.raw_defence_lower += lo;
        r.zoc_inputs.raw_defence_upper = r.zoc_inputs.raw_defence_upper.zip(hi).map(|(a, b)| a + b);
        r.roots.push(contribution);
    }
    for a in &ledger.unattached {
        if let LocationNode::Hex(h) = &a.location {
            let terrain = graph.hex(h).ok_or("truck pool location absent")?.terrain;
            snapshot
                .occupied
                .entry(h.clone())
                .or_insert_with(|| empty_report(h.clone(), graph.stack_ceiling(h), terrain))
                .unattached_motorisation_points += a.points;
        }
    }
    for r in snapshot.occupied.values_mut() {
        r.zoc_inputs.finish();
        if r.tiny_ceiling.is_some_and(|n| r.possible_tiny > n) {
            r.tiny_status = "printed-marker-count-unresolved";
        }
        if let Some(cap) = r.terrain_ceiling {
            r.status = if r.sp_lower > cap {
                if r.discretionary_counters == r.confirmed_counters {
                    "discretionary-over-ceiling"
                } else if r.discretionary_counters > 0 {
                    "mixed-location-over-ceiling-review"
                } else if r.sp_lower == r.sp_upper {
                    "fixed-location-over-ceiling-exact-review"
                } else {
                    "fixed-location-over-ceiling-bounded-review"
                }
            } else if r.sp_upper > cap {
                "terrain-bound-unresolved"
            } else {
                "within-terrain-bound"
            };
        }
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoc_source_inputs_threshold_and_rating() {
        assert!(combat_type("Infantry Bn-Eq"));
        assert!(combat_type("Anti-tank Company-Eq"));
        assert!(!combat_type("Engineer Battalion-Eq"));
        assert!(!combat_type("Headquarters"));
        assert_eq!(
            rating_bounds(&serde_json::json!(6), 3, false),
            (18, Some(18))
        );
        assert_eq!(rating_bounds(&serde_json::json!(1), 6, true), (0, Some(6)));
        assert_eq!(
            rating_bounds(&serde_json::json!("(2)"), 3, false),
            (0, Some(6))
        );
        let mut q = OpeningZocInputs {
            combat_sp_lower: 1,
            combat_sp_upper: 1,
            raw_defence_lower: 10,
            raw_defence_upper: Some(10),
            ..Default::default()
        };
        q.finish();
        assert_eq!(q.qualification, "below-input-threshold");
        q.combat_sp_lower = 2;
        q.combat_sp_upper = 2;
        q.raw_defence_lower = 9;
        q.raw_defence_upper = Some(9);
        q.finish();
        assert_eq!(q.qualification, "below-input-threshold");
        q.raw_defence_upper = None;
        q.finish();
        assert_eq!(q.qualification, "threshold-input-unresolved");
        q.raw_defence_lower = 10;
        q.finish();
        assert_eq!(q.qualification, "cohesion-and-availability-unresolved");
        assert!(!q.declaration_permitted);
    }
    #[test]
    fn source_tables_and_slot_matching() {
        let src = SourceTables::load().unwrap();
        assert_eq!(src.sp["division"], 5);
        assert_eq!(src.sp["super-brigade"], 3);
        assert_eq!(src.sp["company"], 0);
        let slots = vec![
            vec!["infantry".to_owned(), "artillery".to_owned()],
            vec!["infantry".to_owned()],
        ];
        assert_eq!(
            matching(
                &slots,
                &[vec!["infantry".to_owned(), "artillery".to_owned()]]
            ),
            1
        );
        assert_eq!(
            matching(
                &slots,
                &[vec!["infantry".to_owned()], vec!["artillery".to_owned()]]
            ),
            2
        );
        assert!(two_battalion_full(
            &slots,
            &[
                (vec!["artillery".to_owned()], false),
                (vec!["infantry".to_owned()], true)
            ]
        ));
        assert!(!two_battalion_full(
            &slots,
            &[(vec!["infantry".to_owned()], true)]
        ));
        assert!(!two_battalion_full(
            &slots,
            &[
                (vec!["artillery".to_owned()], false),
                (vec!["infantry".to_owned()], false)
            ]
        ));
        let org = src
            .organisation(&src.units["unit:cw:7th-armored-div-hq"])
            .unwrap();
        assert_eq!(org["type"], "I");
    }
}
