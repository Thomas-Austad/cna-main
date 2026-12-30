//! Controlled assigned infantry-battalion attach/detach in joint phase C.
//! This is not an inference of actual scenario strengths or relationships.
use crate::{
    abstract_fuel::{FuelRate, FuelUnitAccount},
    map_geometry::{MapGraph, Terrain},
    stage_cursor::StagePhase,
    stage_weather::{OperationsStage, Side},
};
use cna_clock::entities::HexId;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub const ORGANISE_EVENT: &str = "land.stage-assigned-organisation";
const PINS: [(&str, &str); 6] = [
    (
        "rules/70-organisation.md",
        "c419c2b70315d688dc18a1206308f40738d09823f25954d6ba4995e173c947e9",
    ),
    (
        "rules/30-capability-points.md",
        "2c11d9e78c7589ad467377f77809348f83784e91cc9777b6fd0962f8bb9a46fc",
    ),
    (
        "rules/50-stacking-and-zoc.md",
        "3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc",
    ),
    (
        "rulings/R-141.md",
        "bb31d6c251d5b0ff208492e06bd7b8ead3e26f0c42511c90808fb92d17c83071",
    ),
    (
        "data/tables/cp-costs.json",
        "e69eaf9da28fe729d25acf7799c92e4f7138f0c35498e80001f0a3083b84ed02",
    ),
    (
        "data/tables/formation-organisation.json",
        "6089e800c8faec94acc4f7ff62958e21f5f801db14b5d1d1e2a6c29de62ea9c4",
    ),
];
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattalionProfile {
    pub id: String,
    pub hex: HexId,
    pub attached: bool,
    pub current_toe: u32,
    pub max_toe: u32,
    pub allowance_quarters: Option<u32>,
    pub ordinary_eligible: bool,
}
/// Trusted complete standard three-battalion infantry brigade/regiment.
/// No extra attachments, nesting, substitution, or other slots. All
/// participants must have the same verified effective CPA for this slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationProfile {
    pub parent: String,
    pub owner: Side,
    pub hex: HexId,
    pub allowance_quarters: Option<u32>,
    pub ordinary_eligible: bool,
    pub children: [BattalionProfile; 3],
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedStack {
    pub owner: Side,
    pub sp: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlledOrganisationBoard {
    pub formations: Vec<FormationProfile>,
    /// Complete trusted remaining visible occupancy, known effective SP only.
    /// No unmodeled excess, enemy, exemption or unknown stack contributor.
    pub fixed_stacks: BTreeMap<HexId, FixedStack>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganisationState {
    board: ControlledOrganisationBoard,
    accounts: BTreeMap<String, FuelUnitAccount>,
}
fn owner(s: Side) -> &'static str {
    match s {
        Side::Axis => "axis",
        Side::Cw => "cw",
    }
}
fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
}
fn non_shell(c: &BattalionProfile) -> bool {
    c.current_toe > 0
        && c.max_toe > 0
        && c.current_toe <= c.max_toe
        && u64::from(c.current_toe) * 2 >= u64::from(c.max_toe)
}
fn still_non_shell(f: &FormationProfile) -> bool {
    f.children
        .iter()
        .filter(|c| c.attached && non_shell(c))
        .count()
        >= 2
}
pub(crate) struct OrganisationAuthority {
    initial: OrganisationState,
    ceilings: BTreeMap<HexId, u32>,
    costs: [u32; 2],
}
impl OrganisationAuthority {
    pub(crate) fn new(board: ControlledOrganisationBoard) -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        for (p, h) in PINS {
            crate::map_geometry::source_bytes(&root, p, h)?;
        }
        let table: serde_json::Value = serde_json::from_slice(&crate::map_geometry::source_bytes(
            &root, PINS[4].0, PINS[4].1,
        )?)
        .map_err(|e| e.to_string())?;
        let read_cost = |id: &str| -> Result<u32, String> {
            let row = table["rows"]
                .as_array()
                .and_then(|r| r.iter().find(|r| r["id"] == id))
                .ok_or("missing organisation cost")?;
            if row["cost"] != 1 || row["charged_to_parent"] != true {
                return Err("unexpected organisation tariff".into());
            }
            Ok(4)
        };
        let costs = [read_cost("attach-assigned")?, read_cost("detach")?];
        let chart: serde_json::Value = serde_json::from_slice(&crate::map_geometry::source_bytes(
            &root, PINS[5].0, PINS[5].1,
        )?)
        .map_err(|e| e.to_string())?;
        for (nation, parent) in [("cw", "infantry-brigade"), ("it", "infantry-regiment")] {
            let row = chart["rows"]
                .as_array()
                .and_then(|r| {
                    r.iter()
                        .find(|r| r["nation"] == nation && r["parent"] == parent)
                })
                .ok_or("missing standard infantry organisation")?;
            let expected = serde_json::json!([{"count":3,"unit":"infantry-battalion","sp":1,"counts_for_shell":true}]);
            if row["sp"] != 2 || row["components"] != expected {
                return Err("unexpected standard infantry slot structure".into());
            }
        }
        let graph = MapGraph::load_checkout()?;
        let ceiling = |hex: &HexId| -> Result<u32, String> {
            if graph.hex(hex).is_none_or(|x| x.terrain == Terrain::Sea) {
                return Err("non-land controlled location".into());
            }
            graph
                .stack_ceiling(hex)
                .filter(|x| *x > 0)
                .ok_or("unverified land stack ceiling".into())
        };
        let mut accounts = BTreeMap::new();
        let mut ids = BTreeSet::new();
        let mut ceilings = BTreeMap::new();
        let mut register =
            |id: &str, side: Side, hex: &HexId, allowance: Option<u32>| -> Result<(), String> {
                if !valid_id(id) || !ids.insert(id.to_owned()) {
                    return Err("duplicate/invalid controlled counter".into());
                }
                let cap = ceiling(hex)?;
                ceilings.insert(hex.clone(), cap);
                if let Some(cp) = allowance {
                    accounts.insert(
                        id.into(),
                        FuelUnitAccount::new(owner(side), cp, FuelRate::Unknown),
                    );
                }
                Ok(())
            };
        if board.formations.is_empty() {
            return Err("empty controlled formation board".into());
        }
        for f in &board.formations {
            register(&f.parent, f.owner, &f.hex, f.allowance_quarters)?;
            if !still_non_shell(f) {
                return Err("controlled parent starts shell".into());
            }
            for c in &f.children {
                if c.current_toe > c.max_toe || c.max_toe == 0 || (c.attached && c.hex != f.hex) {
                    return Err("invalid trusted battalion profile".into());
                }
                register(&c.id, f.owner, &c.hex, c.allowance_quarters)?;
            }
        }
        for hex in board.fixed_stacks.keys() {
            ceilings.insert(hex.clone(), ceiling(hex)?);
        }
        let initial = OrganisationState { board, accounts };
        let a = Self {
            initial,
            ceilings,
            costs,
        };
        a.initial.check_stacks(&a)?;
        Ok(a)
    }
    pub(crate) fn initial(&self) -> OrganisationState {
        self.initial.clone()
    }
}
impl OrganisationState {
    pub fn board(&self) -> &ControlledOrganisationBoard {
        &self.board
    }
    pub fn spent_quarters(&self, id: &str) -> Option<u32> {
        self.accounts
            .get(id)
            .map(FuelUnitAccount::spent_cp_quarters)
    }
    pub fn visible_hex(&self, id: &str) -> Option<&HexId> {
        for f in &self.board.formations {
            if f.parent == id {
                return Some(&f.hex);
            }
            for c in &f.children {
                if c.id == id {
                    return (!c.attached).then_some(&c.hex);
                }
            }
        }
        None
    }
    pub fn assigned_parent(&self, id: &str) -> Option<&str> {
        self.board
            .formations
            .iter()
            .find(|f| f.children.iter().any(|c| c.id == id))
            .map(|f| f.parent.as_str())
    }
    pub fn attached_parent(&self, id: &str) -> Option<&str> {
        self.board
            .formations
            .iter()
            .find(|f| f.children.iter().any(|c| c.id == id && c.attached))
            .map(|f| f.parent.as_str())
    }
    fn check_stacks(&self, a: &OrganisationAuthority) -> Result<(), String> {
        let mut stacks = self.board.fixed_stacks.clone();
        let mut add = |hex: &HexId, side: Side, sp: u32| -> Result<(), String> {
            let cell = stacks
                .entry(hex.clone())
                .or_insert(FixedStack { owner: side, sp: 0 });
            if cell.owner != side {
                return Err("opposed stack outside controlled scope".into());
            }
            cell.sp = cell.sp.checked_add(sp).ok_or("stack overflow")?;
            Ok(())
        };
        for f in &self.board.formations {
            if !still_non_shell(f) {
                return Err("shell transition unsupported".into());
            }
            add(&f.hex, f.owner, 2)?;
            for c in &f.children {
                if !c.attached {
                    add(&c.hex, f.owner, 1)?;
                }
            }
        }
        for (hex, stack) in stacks {
            if stack.sp > *a.ceilings.get(&hex).ok_or("unverified stack ceiling")? {
                return Err("conservative stack ceiling exceeded".into());
            }
        }
        Ok(())
    }
    pub(crate) fn validate(&self, a: &OrganisationAuthority) -> Result<(), String> {
        // Static identity/positions/strength/slots/eligibility must remain bound to
        // the seed. The only dynamic board field in this scope is attachment.
        let mut normalized = self.board.clone();
        for (f, initial) in normalized
            .formations
            .iter_mut()
            .zip(&a.initial.board.formations)
        {
            for (c, old) in f.children.iter_mut().zip(&initial.children) {
                c.attached = old.attached;
            }
        }
        if normalized != a.initial.board || self.accounts.len() != a.initial.accounts.len() {
            return Err("organisation seed metadata changed".into());
        }
        for (id, account) in &self.accounts {
            if !account
                .valid_nonmovement_successor(a.initial.accounts.get(id).ok_or("unknown account")?)
            {
                return Err("forged organisation CP account".into());
            }
        }
        self.check_stacks(a)
    }
    pub(crate) fn apply(
        &mut self,
        a: &OrganisationAuthority,
        c: &OrganisationCommand,
    ) -> Result<(), String> {
        self.validate(a)?;
        let f = self
            .board
            .formations
            .iter_mut()
            .find(|f| f.parent == c.parent)
            .ok_or("unknown parent")?;
        if f.owner != c.actor || !f.ordinary_eligible || !still_non_shell(f) {
            return Err("parent not eligible".into());
        }
        let common = f
            .allowance_quarters
            .filter(|cp| *cp >= 4)
            .ok_or("parent CPA unavailable")?;
        if f.children
            .iter()
            .any(|x| x.allowance_quarters != Some(common))
        {
            return Err("uncertain or changing formation CPA".into());
        }
        let child = f
            .children
            .iter_mut()
            .find(|x| x.id == c.child)
            .ok_or("child not assigned to parent")?;
        if !child.ordinary_eligible || !non_shell(child) || child.hex != f.hex {
            return Err("child not eligible or not co-located".into());
        }
        let attach = c.action == OrganisationAction::Attach;
        if child.attached == attach {
            return Err("attachment already in requested state".into());
        }
        let cost = a.costs[usize::from(!attach)];
        child.attached = attach;
        // Both debits and board validation run on a staged event-store candidate.
        for id in [&c.parent, &c.child] {
            self.accounts
                .get_mut(id)
                .ok_or("missing CPA account")?
                .charge_nonmovement(cost)?;
        }
        self.validate(a)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrganisationAction {
    Attach,
    Detach,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganisationCommand {
    pub actor: Side,
    pub stage: OperationsStage,
    pub phase: StagePhase,
    pub parent: String,
    pub child: String,
    pub action: OrganisationAction,
}
