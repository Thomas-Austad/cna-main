//! Controlled GT1 Land Game I/II forward supply entitlement ledger. No
//! initial convoy import, port allocation, arrival, or full II completion.
use crate::motorisation_planning::{MotorisationEntitlement, MotorisationPlanningTables};
use crate::{
    DurableCommandError, DurableEventStore, DurableTransactionReceipt, stage_weather::Side,
};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;
pub const OPENING_NAVAL_ALLOWANCE_EVENT: &str = "land.opening-secret-naval-allowance";
pub const FIXED_INITIATIVE_EVENT: &str = "land.turn-fixed-initiative";
pub const PLAN_MOTORISATION_EVENT: &str = "land.turn-forward-motorisation-plan";
pub const PLAN_SUPPLY_EVENT: &str = "land.turn-forward-supply-plan";
const DOMAIN: &[u8] = b"cna-forward-naval-supply-v1\0";
const PINS: [(&str, &str); 7] = [
    (
        "rules/95-abstract-logistics-and-air.md",
        "a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea",
    ),
    (
        "rules/20-sequence-of-play.md",
        "ea81b728909089c17aa60c1f5477a2dcfb84dd9bcc2e2c92971c732202f29acb",
    ),
    (
        "rules/scenarios/10-the-italians.md",
        "45fa1467b7403d851ac0cd55366229796a0dad5014b4d60d40de60b7b4c56a9e",
    ),
    (
        "data/tables/axis-convoy-level.json",
        "a58e13119f6ca9ec3b6e0f7d91752275f06a4d0703661884703ea236f8f16836",
    ),
    (
        "data/tables/simplified-supply.json",
        "0d5f352bb523fa05df6964e87f012e199003c949f161991c5b9f6b5872874e4d",
    ),
    (
        "data/tables/calendar.json",
        "8873d7a56385fec1288ec71945ad7df6ed7cd7073457744f42f4ef639ae491fa",
    ),
    (
        "data/scenarios/grazianis-offensive.json",
        "2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7",
    ),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalendarWeek {
    pub game_turn: u16,
    pub year: u16,
    pub month: u8,
    pub week: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlanningColumn {
    AxisB,
    CwI,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyEntitlement {
    pub owner: Side,
    pub planned_at: CalendarWeek,
    pub due: CalendarWeek,
    pub column: PlanningColumn,
    pub die: u8,
    pub random_counter: u64,
    pub real_supply_units: u32,
}
pub struct ForwardSupplyTables {
    planned: CalendarWeek,
    axis_due: CalendarWeek,
    cw_due: CalendarWeek,
    axis: [u32; 6],
    cw: [u32; 6],
}
fn week(v: &Value, turn: u16) -> Result<CalendarWeek, String> {
    let r = v["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["game_turn"] == turn))
        .ok_or("missing calendar turn")?;
    serde_json::from_value(r.clone()).map_err(|e| e.to_string())
}
fn chart_faces(table: &Value, index: usize) -> Result<[u32; 6], String> {
    let rows = table["rows"]
        .as_array()
        .ok_or("missing supply chart rows")?;
    if rows.len() != 6 {
        return Err("unexpected supply chart face count".into());
    }
    let mut result = [0; 6];
    for (i, r) in rows.iter().enumerate() {
        if r["die"] != i + 1 {
            return Err("unexpected supply die order".into());
        }
        result[i] = r["units"]
            .get(index)
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("invalid supply table quantity")?;
    }
    Ok(result)
}
impl ForwardSupplyTables {
    pub fn verified() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        let mut bytes = Vec::new();
        for (path, pin) in PINS {
            bytes.push(crate::map_geometry::source_bytes(&root, path, pin)?);
        }
        let data = |i: usize| -> Result<Value, String> {
            serde_json::from_slice(&bytes[i]).map_err(|e| e.to_string())
        };
        let levels = data(3)?;
        let supply = data(4)?;
        let calendar = data(5)?;
        let scenario = data(6)?;
        if scenario["id"] != "scenario:grazianis-offensive"
            || scenario["end"] != serde_json::json!({"game_turn":6,"opstage":3})
            || scenario["start"] != serde_json::json!({"game_turn":1,"opstage":1})
            || scenario["initiative"]
                != serde_json::json!({"side":"axis","through":{"game_turn":1,"opstage":3}})
        {
            return Err("unexpected fixed initiative scenario".into());
        }
        let planned = week(&calendar, 1)?;
        let later = |side: &str| -> Result<CalendarWeek, String> {
            let delay = supply[side]["arrive_turns_later"]
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .ok_or("unknown supply delay")?;
            week(
                &calendar,
                planned
                    .game_turn
                    .checked_add(delay)
                    .ok_or("due turn overflow")?,
            )
        };
        let axis_due = later("axis")?;
        let cw_due = later("cw")?;
        if (planned.year, planned.month, planned.week) != (1940, 9, 3)
            || (
                axis_due.game_turn,
                axis_due.year,
                axis_due.month,
                axis_due.week,
            ) != (3, 1940, 10, 1)
            || (cw_due.game_turn, cw_due.year, cw_due.month, cw_due.week) != (5, 1940, 10, 3)
        {
            return Err("unexpected supply calendar".into());
        }
        let letter = levels["levels"][planned.year.to_string()][usize::from(planned.month - 1)]
            .as_str()
            .ok_or("missing Axis planning-month level")?;
        if letter != "B" {
            return Err("unexpected Axis planning-month level".into());
        }
        let column = supply["axis"]["letters"]
            .as_array()
            .and_then(|v| v.iter().position(|x| x == letter))
            .ok_or("unknown Axis letter column")?;
        let arrival_month = format!("{:04}-{:02}", cw_due.year, cw_due.month);
        let (period_index, period) = supply["cw"]["periods"]
            .as_array()
            .and_then(|v| {
                v.iter().enumerate().find(|(_, x)| {
                    x["from"]
                        .as_str()
                        .is_some_and(|from| from <= arrival_month.as_str())
                        && x["to"]
                            .as_str()
                            .is_none_or(|to| arrival_month.as_str() <= to)
                })
            })
            .ok_or("unknown CW arrival period")?;
        if period["period"] != "I" {
            return Err("unexpected CW arrival period".into());
        }
        Ok(Self {
            planned,
            axis_due,
            cw_due,
            axis: chart_faces(&supply["axis"], column)?,
            cw: chart_faces(&supply["cw"], period_index)?,
        })
    }
    pub fn quantity(&self, side: Side, die: u8) -> Result<u32, String> {
        if !(1..=6).contains(&die) {
            return Err("invalid d6 face".into());
        }
        Ok(match side {
            Side::Axis => self.axis,
            Side::Cw => self.cw,
        }[usize::from(die - 1)])
    }
    pub fn due(&self, side: Side) -> CalendarWeek {
        match side {
            Side::Axis => self.axis_due,
            Side::Cw => self.cw_due,
        }
    }
}
/// Host-only authority after authentic scenario entry is established. The
/// receipt and committed secret are external prerequisites, not proof of
/// live setup completion. No command can provide a seed or die.
pub struct ForwardSupplyAuthority {
    identity: String,
    seed: [u8; 32],
    tables: ForwardSupplyTables,
    motorisation_tables: MotorisationPlanningTables,
}
impl ForwardSupplyAuthority {
    pub fn controlled_graziani_gt1_after_verified_entry(
        prior_entry: [u8; 32],
        seed: [u8; 32],
    ) -> Result<Self, String> {
        if prior_entry == [0; 32] {
            return Err("missing trusted scenario entry receipt".into());
        }
        let tables = ForwardSupplyTables::verified()?;
        let motorisation_tables =
            MotorisationPlanningTables::verified(tables.planned, tables.cw_due)?;
        let mut h = Sha256::new();
        h.update(DOMAIN);
        h.update(b"authority\0");
        h.update(prior_entry);
        h.update(seed);
        let identity = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Ok(Self {
            identity,
            seed,
            tables,
            motorisation_tables,
        })
    }
    pub fn motorisation_tables(&self) -> &MotorisationPlanningTables {
        &self.motorisation_tables
    }
    // Independent opening-only stream; keep existing supply, motorisation,
    // weather streams and authority digest byte-compatible with prior saves.
    fn opening_naval_allowance(&self) -> Result<OpeningNavalAllowance, String> {
        let mut counter = 0u64;
        let die = loop {
            let mut h = Sha256::new();
            h.update(b"cna-graziani-opening-naval-allowance-v1\0");
            h.update(b"die\0");
            h.update(self.seed);
            h.update(self.identity.as_bytes());
            h.update(counter.to_be_bytes());
            counter = counter.checked_add(1).ok_or("random counter exhausted")?;
            let b = h.finalize()[0];
            if b < 252 {
                break b % 6 + 1;
            }
        };
        // §32.71 standalone scenario count is a single die. The campaign
        // modifier is not applicable to this source-pinned Graziani scenario.
        Ok(OpeningNavalAllowance {
            owner: Side::Axis,
            initial_allowance: die,
            random_counter: counter,
        })
    }
    fn plan_motorisation(&self) -> Result<MotorisationEntitlement, String> {
        let mut counter = 0u64;
        let die = loop {
            let mut h = Sha256::new();
            h.update(b"cna-forward-motorisation-v1\0");
            h.update(b"die\0");
            h.update(self.seed);
            h.update(self.identity.as_bytes());
            h.update([1u8]);
            h.update(counter.to_be_bytes());
            counter = counter.checked_add(1).ok_or("random counter exhausted")?;
            let b = h.finalize()[0];
            if b < 252 {
                break b % 6 + 1;
            }
        };
        self.motorisation_tables.entitlement(die, counter)
    }
    fn plan(&self, side: Side) -> Result<SupplyEntitlement, String> {
        let mut counter = 0u64;
        let die = loop {
            let mut h = Sha256::new();
            h.update(DOMAIN);
            h.update(b"die\0");
            h.update(self.seed);
            h.update(self.identity.as_bytes());
            h.update([match side {
                Side::Axis => 0,
                Side::Cw => 1,
            }]);
            h.update(counter.to_be_bytes());
            counter = counter.checked_add(1).ok_or("random counter exhausted")?;
            let b = h.finalize()[0];
            if b < 252 {
                break b % 6 + 1;
            }
        };
        Ok(SupplyEntitlement {
            owner: side,
            planned_at: self.tables.planned,
            due: self.tables.due(side),
            column: match side {
                Side::Axis => PlanningColumn::AxisB,
                Side::Cw => PlanningColumn::CwI,
            },
            die,
            random_counter: counter,
            real_supply_units: self.tables.quantity(side, die)?,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreludePhase {
    #[serde(rename = "i-initiative")]
    IInitiative,
    #[serde(rename = "ii-naval-supply-planning")]
    IINavalSupplyPlanning,
}
// Authoritative private saved record, never sent in the opponent projection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningNavalAllowance {
    owner: Side,
    initial_allowance: u8,
    random_counter: u64,
}
/// Only the Axis player's abstract opening allowance; no future action,
/// combat effect, RNG counter, seed, or other private state is projected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningNavalAllowanceView {
    pub initial_allowance: u8,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForwardSupplyState {
    authority_identity: String,
    game_turn: u16,
    phase: PreludePhase,
    initiative: Option<Side>,
    axis: Option<SupplyEntitlement>,
    cw: Option<SupplyEntitlement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cw_motorisation: Option<MotorisationEntitlement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    axis_opening_naval_allowance: Option<OpeningNavalAllowance>,
}
impl ForwardSupplyState {
    pub fn new(a: &ForwardSupplyAuthority) -> Self {
        Self {
            authority_identity: a.identity.clone(),
            game_turn: 1,
            phase: PreludePhase::IInitiative,
            initiative: None,
            axis: None,
            cw: None,
            cw_motorisation: None,
            axis_opening_naval_allowance: None,
        }
    }
    pub fn phase(&self) -> PreludePhase {
        self.phase
    }
    pub fn initiative(&self) -> Option<Side> {
        self.initiative
    }
    pub fn entitlement(&self, side: Side) -> Option<&SupplyEntitlement> {
        match side {
            Side::Axis => self.axis.as_ref(),
            Side::Cw => self.cw.as_ref(),
        }
    }
    pub fn both_forward_entitlements_recorded(&self) -> bool {
        self.axis.is_some() && self.cw.is_some()
    }
    pub fn motorisation(&self) -> Option<&MotorisationEntitlement> {
        self.cw_motorisation.as_ref()
    }
    /// Side-filtered projection for a host-authorised hotseat handoff.
    /// CW gets the same null before/after regardless of the secret roll.
    /// This host save is not itself a player snapshot.
    pub fn opening_naval_allowance_view(&self, viewer: Side) -> Option<OpeningNavalAllowanceView> {
        if viewer != Side::Axis {
            return None;
        }
        self.axis_opening_naval_allowance
            .as_ref()
            .map(|r| OpeningNavalAllowanceView {
                initial_allowance: r.initial_allowance,
            })
    }
    fn validate(&self, a: &ForwardSupplyAuthority) -> Result<(), String> {
        if self.authority_identity != a.identity || self.game_turn != 1 {
            return Err("trusted prelude authority mismatch".into());
        }
        if let Some(r) = &self.axis_opening_naval_allowance
            && *r != a.opening_naval_allowance()?
        {
            return Err("forged private opening naval allowance".into());
        }
        match self.phase {
            PreludePhase::IInitiative => {
                // Optional scenario-start roll may precede the fixed initiative
                // transition. Prior saves lacking it remain legacy/fenced.
                let mut normalized = self.clone();
                normalized.axis_opening_naval_allowance = None;
                if normalized != Self::new(a) {
                    return Err("invalid fixed initiative seed".into());
                }
            }
            PreludePhase::IINavalSupplyPlanning => {
                if self.initiative != Some(Side::Axis) {
                    return Err("wrong fixed initiative".into());
                }
                if let Some(r) = &self.cw_motorisation
                    && *r != a.plan_motorisation()?
                {
                    return Err("forged motorisation entitlement".into());
                }
                for side in [Side::Axis, Side::Cw] {
                    if let Some(r) = self.entitlement(side)
                        && *r != a.plan(side)?
                    {
                        return Err("forged forward supply entitlement".into());
                    }
                }
            }
        }
        Ok(())
    }
    fn revision(&self) -> u64 {
        u64::from(self.phase == PreludePhase::IINavalSupplyPlanning)
            + u64::from(self.axis.is_some())
            + u64::from(self.cw.is_some())
            + u64::from(self.cw_motorisation.is_some())
            + u64::from(self.axis_opening_naval_allowance.is_some())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedInitiativeCommand {
    pub game_turn: u16,
    pub phase: PreludePhase,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanSupplyCommand {
    pub actor: Side,
    pub game_turn: u16,
    pub phase: PreludePhase,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreludeEvent<T> {
    authority_identity: String,
    command: T,
}
fn reduce(
    s: &mut ForwardSupplyState,
    e: &LoggedEvent,
    a: &ForwardSupplyAuthority,
) -> Result<(), String> {
    s.validate(a)?;
    match e.event_type.as_str() {
        OPENING_NAVAL_ALLOWANCE_EVENT => {
            let event: PreludeEvent<PlanSupplyCommand> =
                serde_json::from_value(e.payload.clone()).map_err(|e| e.to_string())?;
            let c = event.command;
            if event.authority_identity != a.identity
                || c.actor != Side::Axis
                || c.game_turn != 1
                || c.phase != PreludePhase::IInitiative
                || s.phase != c.phase
                || s.axis_opening_naval_allowance.is_some()
            {
                return Err(
                    "opening naval allowance wrong owner/turn/phase or already recorded".into(),
                );
            }
            s.axis_opening_naval_allowance = Some(a.opening_naval_allowance()?);
        }
        FIXED_INITIATIVE_EVENT => {
            let event: PreludeEvent<FixedInitiativeCommand> =
                serde_json::from_value(e.payload.clone()).map_err(|e| e.to_string())?;
            if event.authority_identity != a.identity
                || event.command.game_turn != 1
                || event.command.phase != PreludePhase::IInitiative
                || s.phase != PreludePhase::IInitiative
            {
                return Err("fixed initiative wrong turn/phase/authority".into());
            }
            s.initiative = Some(Side::Axis);
            s.phase = PreludePhase::IINavalSupplyPlanning;
        }
        PLAN_SUPPLY_EVENT => {
            let event: PreludeEvent<PlanSupplyCommand> =
                serde_json::from_value(e.payload.clone()).map_err(|e| e.to_string())?;
            let c = event.command;
            if event.authority_identity != a.identity
                || c.game_turn != 1
                || c.phase != PreludePhase::IINavalSupplyPlanning
                || s.phase != c.phase
                || s.entitlement(c.actor).is_some()
            {
                return Err("forward supply wrong turn/phase/authority or already planned".into());
            }
            let plan = a.plan(c.actor)?;
            match c.actor {
                Side::Axis => s.axis = Some(plan),
                Side::Cw => s.cw = Some(plan),
            }
        }
        PLAN_MOTORISATION_EVENT => {
            let event: PreludeEvent<PlanSupplyCommand> =
                serde_json::from_value(e.payload.clone()).map_err(|e| e.to_string())?;
            let c = event.command;
            if event.authority_identity != a.identity
                || c.actor != Side::Cw
                || c.game_turn != 1
                || c.phase != PreludePhase::IINavalSupplyPlanning
                || s.phase != c.phase
                || s.cw_motorisation.is_some()
            {
                return Err("motorisation wrong owner/phase/turn or already planned".into());
            }
            s.cw_motorisation = Some(a.plan_motorisation()?);
        }
        _ => return Err("unexpected prelude event".into()),
    }
    Ok(())
}
fn invariant(e: String) -> DurableCommandError {
    DurableCommandError::Event(EventLogError::InvariantRejected(e))
}
fn transact<T: Serialize>(
    store: &mut DurableEventStore<ForwardSupplyState>,
    a: &ForwardSupplyAuthority,
    request: impl Into<String>,
    version: u64,
    event_type: &str,
    command: T,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let state = store.store().state();
    state.validate(a).map_err(invariant)?;
    if state.revision() != store.store().version() {
        return Err(invariant("prelude revision mismatch".into()));
    }
    let event = GameEvent::new(
        event_type,
        serde_json::to_value(PreludeEvent {
            authority_identity: a.identity.clone(),
            command,
        })
        .map_err(|e| invariant(e.to_string()))?,
    );
    store.transact(
        request,
        version,
        vec![event],
        |s, e| reduce(s, e, a),
        |s| s.validate(a),
    )
}
/// Host records fixed source initiative, never a player-selectable choice.
/// Legacy saves may enter controlled II without the opening allowance. This
/// remains a fenced, incomplete prelude, not source-complete scenario entry.
pub fn record_fixed_initiative(
    store: &mut DurableEventStore<ForwardSupplyState>,
    a: &ForwardSupplyAuthority,
    request: impl Into<String>,
    version: u64,
    command: FixedInitiativeCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    transact(store, a, request, version, FIXED_INITIATIVE_EVENT, command)
}
/// Trusted command dispatcher provides authenticated side separately. The
/// caller must not let a player choose this parameter.
pub fn plan_forward_supply(
    store: &mut DurableEventStore<ForwardSupplyState>,
    a: &ForwardSupplyAuthority,
    authenticated_actor: Side,
    request: impl Into<String>,
    version: u64,
    command: PlanSupplyCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    if authenticated_actor != command.actor {
        return Err(invariant("foreign forward supply actor".into()));
    }
    transact(store, a, request, version, PLAN_SUPPLY_EVENT, command)
}
pub fn plan_forward_motorisation(
    store: &mut DurableEventStore<ForwardSupplyState>,
    a: &ForwardSupplyAuthority,
    authenticated_actor: Side,
    request: impl Into<String>,
    version: u64,
    command: PlanSupplyCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    if authenticated_actor != command.actor {
        return Err(invariant("foreign motorisation actor".into()));
    }
    transact(store, a, request, version, PLAN_MOTORISATION_EVENT, command)
}
/// Host dispatcher accepts only the authenticated Axis actor at initial
/// scenario entry. No roll value or campaign modifier in the command.
pub fn record_opening_naval_allowance(
    store: &mut DurableEventStore<ForwardSupplyState>,
    a: &ForwardSupplyAuthority,
    authenticated_actor: Side,
    request: impl Into<String>,
    version: u64,
    command: PlanSupplyCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    if authenticated_actor != Side::Axis || command.actor != authenticated_actor {
        return Err(invariant("foreign opening naval allowance actor".into()));
    }
    transact(
        store,
        a,
        request,
        version,
        OPENING_NAVAL_ALLOWANCE_EVENT,
        command,
    )
}
pub fn load_forward_supply(
    json: &str,
    bundle: &BundleIdentity,
    a: &ForwardSupplyAuthority,
) -> Result<EventStore<ForwardSupplyState>, EventLogError> {
    let mut first = true;
    let store = EventStore::load_json(
        json,
        bundle,
        &MigrationRegistry::new(),
        |s, e| reduce(s, e, a),
        |s| {
            if first {
                first = false;
                if *s != ForwardSupplyState::new(a) {
                    return Err("forged initial forward supply state".into());
                }
            }
            s.validate(a)
        },
    )?;
    if store.version() != store.state().revision()
        || store.transactions().iter().any(|r| r.events.len() != 1)
    {
        return Err(EventLogError::InvariantRejected(
            "prelude transaction structure mismatch".into(),
        ));
    }
    Ok(store)
}
