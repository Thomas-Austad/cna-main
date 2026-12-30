//! Controlled first-segment voluntary foot movement. Separate from live setup.
use crate::abstract_fuel::{
    FuelMovementCommand, FuelMovementPolicy, FuelRate, FuelStageState, FuelUnitAccount,
    MovementMode, VerifiedMovement, account_fuel_movement,
};
use crate::map_geometry::{
    CrossingStatus, MapGraph, PreviewMode, RouteKind, Terrain, source_bytes,
};
use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};
use cna_clock::{
    entities::HexId,
    event_log::{
        BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
const EVENT: &str = "abstract-land.voluntary-foot-step";
const PINS: [(&str, &str); 6] = [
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
        "rules/50-stacking-and-zoc.md",
        "3624ad8cc4a139c71cd5c8b094121fd2e793fd6b3f53580a9fe10823a15134cc",
    ),
    (
        "rules/30-capability-points.md",
        "2c11d9e78c7589ad467377f77809348f83784e91cc9777b6fd0962f8bb9a46fc",
    ),
    (
        "rules/10-units-and-state.md",
        "09362ea60871dbcd933f735f21b4fc4d136e488cf9e4f9eed507cfb4a9e44c78",
    ),
];
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootProfile {
    pub definition_id: String,
    pub current_toe: u64,
    pub cohesion: i32,
    pub independent: bool,
    pub unmotorised: bool,
    pub contact: bool,
    pub engaged: bool,
    pub reserve: bool,
    /// Authoritative policy confirms no other special voluntary restrictions.
    pub ordinary_voluntary_eligible: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardPiece {
    pub side: String,
    pub hex: HexId,
    pub foot: Option<FootProfile>,
}
/// This isolated game fixture supports no other mode or segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlledFootScope {
    LandOnlyFirstVoluntaryMovement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlledFootBoard {
    pub scope: ControlledFootScope,
    pub stage: String,
    pub phasing_side: String,
    pub normal_weather: bool,
    /// Explicitly verified no mines or other dynamic cost modifications.
    pub ordinary_cells: BTreeSet<HexId>,
    /// Complete controlled board occupancy, including nonmoving units and
    /// markers. Caller policy must authoritatively bind the full seed.
    pub pieces: BTreeMap<String, BoardPiece>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootMoveState {
    policy_identity: String,
    board: ControlledFootBoard,
    fuel: FuelStageState,
}
impl FootMoveState {
    pub fn board(&self) -> &ControlledFootBoard {
        &self.board
    }
    pub fn fuel(&self) -> &FuelStageState {
        &self.fuel
    }
    pub fn new(
        policy: &impl ControlledFootPolicy,
        board: ControlledFootBoard,
    ) -> Result<Self, String> {
        let sources = FootSources::load()?;
        let fuel = expected_fuel_seed(&board, policy, &sources)?;
        let state = Self {
            policy_identity: policy.identity().into(),
            board,
            fuel,
        };
        validate_seed(&state, policy, &sources)?;
        Ok(state)
    }
}
/// Trusted caller must bind the complete controlled board, stage, weather,
/// mine state and unit current status. No live phase or setup integration.
pub trait ControlledFootPolicy {
    fn identity(&self) -> &str;
    fn validate_seed(&self, board: &ControlledFootBoard) -> Result<(), String>;
}
struct FootSources {
    graph: MapGraph,
    oa: Vec<Value>,
    chars: Value,
}
impl FootSources {
    fn load() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        let bytes = PINS
            .iter()
            .map(|(p, h)| source_bytes(&root, p, h))
            .collect::<Result<Vec<_>, _>>()?;
        let read = |i: usize| serde_json::from_slice(&bytes[i]).map_err(|e| e.to_string());
        Ok(Self {
            graph: MapGraph::load_checkout()?,
            oa: vec![read(0)?, read(1)?],
            chars: read(2)?,
        })
    }
    fn profile(&self, p: &BoardPiece) -> Result<(u32, u32), String> {
        let f = p.foot.as_ref().ok_or("not a controlled foot counter")?;
        let (idx, nation) = match p.side.as_str() {
            "axis" => (0, "it"),
            "cw" => (1, "cw"),
            _ => return Err("unknown side".into()),
        };
        let u = self.oa[idx]["formations"]
            .as_array()
            .ok_or("OA absent")?
            .iter()
            .flat_map(|f| f["units"].as_array().into_iter().flatten())
            .find(|u| u["id"] == f.definition_id)
            .ok_or("source unit unknown or wrong side")?;
        let code = u["id_code"].as_str().ok_or("source code unknown")?;
        let r = self.chars["rows"]
            .as_array()
            .ok_or("chart absent")?
            .iter()
            .find(|r| r["nation"] == nation && r["id_code"] == code)
            .ok_or("source class absent")?;
        let cpa = r["cpa"].as_u64().ok_or("marked or unresolved CPA")?;
        let max = r["max_toe"].as_u64().ok_or("unresolved TOE maximum")?;
        if !matches!(cpa, 8 | 10)
            || r["unit_type"] != "Infantry Bn-Eq"
            || r["equivalent"] != "battalion"
            || u["arrives"] != "deployed"
            || u["toe_mark"] != "N"
            || !u["parent"].is_null()
            || !u["toe"].as_array().is_some_and(Vec::is_empty)
            || f.current_toe != max
            || max == 0
        {
            return Err("not a fully known independent foot battalion source profile".into());
        }
        // A full infantry battalion-equivalent is one stacking point (§9.4).
        Ok((u32::try_from(cpa * 4).unwrap(), 1))
    }
    fn accounts(
        &self,
        b: &ControlledFootBoard,
    ) -> Result<BTreeMap<String, FuelUnitAccount>, String> {
        let mut accounts = BTreeMap::new();
        // Source counter identity is not allowed to appear twice in this exercise.
        let mut definitions = BTreeSet::new();
        for (id, p) in &b.pieces {
            if let Some(f) = &p.foot {
                if !definitions.insert(f.definition_id.as_str()) {
                    return Err("duplicate foot definition".into());
                }
                let (cpa, _) = self.profile(p)?;
                accounts.insert(
                    id.clone(),
                    FuelUnitAccount::new(&p.side, cpa, FuelRate::Zero),
                );
            }
        }
        Ok(accounts)
    }
}
struct FuelAdapter<'a> {
    identity: &'a str,
    cp: Option<u32>,
    seed: Option<&'a BTreeMap<String, FuelUnitAccount>>,
}
impl FuelMovementPolicy for FuelAdapter<'_> {
    fn identity(&self) -> &str {
        self.identity
    }
    fn validate_seed(&self, state: &FuelStageState) -> Result<(), String> {
        if self.seed == Some(state.units()) && state.stocks().is_empty() {
            Ok(())
        } else {
            Err("foot ledger seed differs".into())
        }
    }
    fn verified_movement(
        &self,
        _: &FuelStageState,
        _: &FuelMovementCommand,
    ) -> Result<VerifiedMovement, String> {
        Ok(VerifiedMovement {
            mode: MovementMode::Land,
            cp_quarters: self.cp.ok_or("foot cost not derived")?,
        })
    }
    fn legal_supply_range(
        &self,
        _: &FuelStageState,
        _: &FuelMovementCommand,
        _: &str,
    ) -> Result<(), String> {
        Err("foot zero tariff never draws stock".into())
    }
}
fn side(s: &str) -> bool {
    matches!(s, "axis" | "cw")
}
fn clean(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
}
fn validate_state(
    s: &FootMoveState,
    p: &impl ControlledFootPolicy,
    src: &FootSources,
) -> Result<(), String> {
    if s.policy_identity != p.identity()
        || !clean(p.identity())
        || !clean(&s.board.stage)
        || !side(&s.board.phasing_side)
        || !s.board.normal_weather
        || s.fuel.stage() != s.board.stage
        || s.fuel.phase() != "first-movement"
        || !s.fuel.stocks().is_empty()
    {
        return Err("invalid controlled stage or weather".into());
    }
    if s.board.pieces.iter().any(|(id, x)| {
        !clean(id)
            || !side(&x.side)
            || src
                .graph
                .hex(&x.hex)
                .is_none_or(|h| h.terrain == Terrain::Sea)
    }) {
        return Err("invalid controlled piece location".into());
    }
    if s.board
        .ordinary_cells
        .iter()
        .any(|h| src.graph.hex(h).is_none_or(|c| c.terrain == Terrain::Sea))
    {
        return Err("invalid ordinary cell".into());
    }
    let accounts = src.accounts(&s.board)?;
    if accounts.keys().ne(s.fuel.units().keys()) {
        return Err("foot ledger roster differs".into());
    }
    Ok(())
}
fn expected_fuel_seed(
    board: &ControlledFootBoard,
    policy: &impl ControlledFootPolicy,
    src: &FootSources,
) -> Result<FuelStageState, String> {
    let accounts = src.accounts(board)?;
    let adapter = FuelAdapter {
        identity: policy.identity(),
        cp: None,
        seed: Some(&accounts),
    };
    FuelStageState::new(
        &adapter,
        &board.stage,
        "first-movement",
        accounts.clone(),
        BTreeMap::new(),
    )
}
fn validate_seed(
    s: &FootMoveState,
    p: &impl ControlledFootPolicy,
    src: &FootSources,
) -> Result<(), String> {
    validate_state(s, p, src)?;
    if s.fuel != expected_fuel_seed(&s.board, p, src)? {
        return Err("foot ledger seed differs".into());
    }
    p.validate_seed(&s.board)
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FootStepCommand {
    pub actor: String,
    pub stage: String,
    pub phase: String,
    pub unit: String,
    pub from: HexId,
    pub to: HexId,
    pub permit: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FootEvent {
    policy_identity: String,
    command: FootStepCommand,
}
fn within_two(graph: &MapGraph, a: &HexId, b: &HexId) -> bool {
    if a == b || graph.edge(a, b).is_some() {
        return true;
    }
    graph
        .nearby(a, None, PreviewMode::Unresolved)
        .is_ok_and(|v| v.iter().any(|n| graph.edge(&n.destination.id, b).is_some()))
}
fn ordinary_land(t: Terrain) -> bool {
    matches!(t, Terrain::Clear | Terrain::Gravel | Terrain::MajorCity)
}
fn reduce(
    s: &mut FootMoveState,
    event: &LoggedEvent,
    p: &impl ControlledFootPolicy,
    src: &FootSources,
) -> Result<(), String> {
    validate_state(s, p, src)?;
    if event.event_type != EVENT {
        return Err("unsupported foot event".into());
    }
    let ev: FootEvent = serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
    let c = ev.command;
    if ev.policy_identity != p.identity()
        || c.actor != s.board.phasing_side
        || c.stage != s.board.stage
        || c.phase != "first-movement"
    {
        return Err("wrong voluntary actor/stage/phase".into());
    }
    let unit = s.board.pieces.get(&c.unit).ok_or("unknown moving piece")?;
    if unit.side != c.actor || unit.hex != c.from {
        return Err("wrong owner or origin".into());
    }
    let f = unit.foot.as_ref().ok_or("not a controlled foot counter")?;
    if !f.independent
        || !f.unmotorised
        || f.contact
        || f.engaged
        || f.reserve
        || !f.ordinary_voluntary_eligible
        || f.cohesion <= -26
        || f.cohesion > 10
    {
        return Err("foot status outside safe subset".into());
    }
    let (allowance, sp) = src.profile(unit)?;
    // CW west boundary: the entire A sheet and Malta are excluded by this
    // conservative subset rather than extrapolating the Marble Arch line.
    if c.actor == "cw"
        && [&c.from, &c.to]
            .iter()
            .any(|h| h.as_str().starts_with(['A', 'M']))
    {
        return Err("CW boundary outside conservative subset".into());
    }
    if !s.board.ordinary_cells.contains(&c.from) || !s.board.ordinary_cells.contains(&c.to) {
        return Err("dynamic terrain not verified ordinary".into());
    }
    if ![&c.from, &c.to]
        .iter()
        .all(|h| src.graph.hex(h).is_some_and(|x| ordinary_land(x.terrain)))
    {
        return Err("terrain outside safe subset".into());
    }
    let e = src
        .graph
        .edge(&c.from, &c.to)
        .ok_or("destination not adjacent")?;
    if e.seam || !e.features.is_empty() {
        return Err("featured or seam crossing outside safe subset".into());
    }
    if s.board
        .pieces
        .iter()
        .any(|(id, p)| id != &c.unit && p.hex == c.to)
    {
        return Err("destination not empty".into());
    }
    if s.board.pieces.values().any(|p| {
        p.side != c.actor
            && (within_two(&src.graph, &c.from, &p.hex) || within_two(&src.graph, &c.to, &p.hex))
    }) {
        return Err("opposition within two hexes; control/reaction unresolved".into());
    }
    if src.graph.stack_ceiling(&c.to).is_none_or(|cap| sp > cap) {
        return Err("stacking not proven".into());
    }
    let neighbors = src.graph.nearby(&c.from, Some(&c.to), PreviewMode::Foot)?;
    let cost = neighbors[0]
        .route_options
        .iter()
        .find(|r| r.route == RouteKind::OffRoute)
        .filter(|r| r.normal.status == CrossingStatus::Hypothetical)
        .and_then(|r| r.normal.cp_quarters)
        .filter(|n| *n > 0)
        .ok_or("source foot terrain cost unresolved")?;
    let account = s.fuel.unit(&c.unit).ok_or("foot account missing")?;
    if account
        .spent_cp_quarters()
        .checked_add(cost)
        .is_none_or(|spent| spent > allowance)
    {
        return Err("movement beyond CPA outside safe subset".into());
    }
    let mut next = s.clone();
    let adapter = FuelAdapter {
        identity: p.identity(),
        cp: Some(cost),
        seed: None,
    };
    account_fuel_movement(
        &mut next.fuel,
        &FuelMovementCommand {
            actor: c.actor,
            stage: c.stage,
            phase: c.phase,
            unit: c.unit.clone(),
            permit: c.permit,
            supply: None,
        },
        &adapter,
    )?;
    next.board.pieces.get_mut(&c.unit).unwrap().hex = c.to;
    validate_state(&next, p, src)?;
    *s = next;
    Ok(())
}
fn inv(e: String) -> DurableCommandError {
    DurableCommandError::Event(EventLogError::InvariantRejected(e))
}
pub fn apply_foot_step(
    store: &mut DurableEventStore<FootMoveState>,
    policy: &impl ControlledFootPolicy,
    request_id: impl Into<String>,
    version: u64,
    command: FootStepCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let src = FootSources::load().map_err(inv)?;
    if store.store().version() == 0 {
        validate_seed(store.store().state(), policy, &src).map_err(inv)?;
    }
    let event = GameEvent::new(
        EVENT,
        serde_json::to_value(FootEvent {
            policy_identity: policy.identity().into(),
            command,
        })
        .map_err(|e| inv(e.to_string()))?,
    );
    store.transact(
        request_id,
        version,
        vec![event],
        |s, e| reduce(s, e, policy, &src),
        |s| validate_state(s, policy, &src),
    )
}
pub fn load_foot_state(
    json: &str,
    bundle: &BundleIdentity,
    policy: &impl ControlledFootPolicy,
) -> Result<EventStore<FootMoveState>, EventLogError> {
    let src = FootSources::load().map_err(EventLogError::InvariantRejected)?;
    let mut first = true;
    EventStore::load_json(
        json,
        bundle,
        &MigrationRegistry::new(),
        |s, e| reduce(s, e, policy, &src),
        |s| {
            if first {
                first = false;
                validate_seed(s, policy, &src)
            } else {
                validate_state(s, policy, &src)
            }
        },
    )
}
