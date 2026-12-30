//! Independent abstract Land Game fuel transaction foundation. No live-session,
//! movement execution, route validation or Start integration.
use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub const ABSTRACT_FUEL_EVENT: &str = "abstract-land.fuel-movement-accounting";
const RULE_PINS: [(&str, &str); 4] = [
    (
        "rules/95-abstract-logistics-and-air.md",
        "a104df36c5bff48b653b73d59fab58a201e4b089f2729ff252db6983e0d7daea",
    ),
    (
        "rules/30-capability-points.md",
        "2c11d9e78c7589ad467377f77809348f83784e91cc9777b6fd0962f8bb9a46fc",
    ),
    (
        "rules/10-units-and-state.md",
        "09362ea60871dbcd933f735f21b4fc4d136e488cf9e4f9eed507cfb4a9e44c78",
    ),
    (
        "rulings/R-120.md",
        "2596fef2f825ff3773ab31b3bceaeef171794028cb95e74ac7f49340c355f8dd",
    ),
];
fn verify_rules() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
    for (path, sha) in RULE_PINS {
        crate::map_geometry::source_bytes(&root, path, sha)?;
    }
    Ok(())
}
fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
}
fn valid_side(s: &str) -> bool {
    matches!(s, "axis" | "cw")
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FuelRate {
    Zero,
    One,
    Two,
    Unknown,
}
impl FuelRate {
    fn points(self) -> Option<u32> {
        match self {
            Self::Zero => Some(0),
            Self::One => Some(1),
            Self::Two => Some(2),
            Self::Unknown => None,
        }
    }
    /// Only the source-derived opening tariff's fee denomination, not its
    /// hypothetical availability or authorisation, is reusable by a caller.
    pub fn from_source_tariff(
        t: &crate::opening_supply::AbstractOpeningTariff,
    ) -> Result<Self, String> {
        match t.fuel_per_land_charge {
            Some(0) => Ok(Self::Zero),
            Some(1) => Ok(Self::One),
            Some(2) => Ok(Self::Two),
            None => Ok(Self::Unknown),
            _ => Err("unsupported abstract fuel tariff".into()),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelUnitAccount {
    owner: String,
    allowance_quarters: u32,
    rate: FuelRate,
    spent_quarters: u32,
    land_charges: u8,
}
impl FuelUnitAccount {
    pub fn new(owner: &str, allowance_quarters: u32, rate: FuelRate) -> Self {
        Self {
            owner: owner.into(),
            allowance_quarters,
            rate,
            spent_quarters: 0,
            land_charges: 0,
        }
    }
    pub fn spent_cp_quarters(&self) -> u32 {
        self.spent_quarters
    }
    pub fn land_charges(&self) -> u8 {
        self.land_charges
    }
    /// Same quarter-CP account denomination as movement; nonmovement does
    /// not consume fuel or increment land charge counters. Narrow no-overspend.
    pub(crate) fn charge_nonmovement(&mut self, quarters: u32) -> Result<(), String> {
        let next = self
            .spent_quarters
            .checked_add(quarters)
            .ok_or("CP overflow")?;
        if quarters == 0 || next > self.allowance_quarters {
            return Err("unsupported nonmovement overspend".into());
        }
        self.spent_quarters = next;
        Ok(())
    }
    pub(crate) fn valid_nonmovement_successor(&self, initial: &Self) -> bool {
        let mut normalized = self.clone();
        normalized.spent_quarters = initial.spent_quarters;
        normalized == *initial
            && self.spent_quarters >= initial.spent_quarters
            && self.spent_quarters <= self.allowance_quarters
            && (self.spent_quarters - initial.spent_quarters).is_multiple_of(4)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum FuelStock {
    Real {
        owner: String,
        fuel: u32,
        ammo: Option<u32>,
    },
    Dummy {
        owner: String,
    },
}
impl FuelStock {
    pub fn real(owner: &str, fuel: u32, ammo: Option<u32>) -> Self {
        Self::Real {
            owner: owner.into(),
            fuel,
            ammo,
        }
    }
    pub fn dummy(owner: &str) -> Self {
        Self::Dummy {
            owner: owner.into(),
        }
    }
    pub fn fuel(&self) -> Option<u32> {
        match self {
            Self::Real { fuel, .. } => Some(*fuel),
            Self::Dummy { .. } => None,
        }
    }
    pub fn ammo(&self) -> Option<u32> {
        match self {
            Self::Real { ammo, .. } => *ammo,
            Self::Dummy { .. } => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelStageState {
    policy_identity: String,
    stage: String,
    phase: String,
    units: BTreeMap<String, FuelUnitAccount>,
    stocks: BTreeMap<String, FuelStock>,
    used_permits: BTreeSet<String>,
}
impl FuelStageState {
    /// A trusted caller starts a stage with source-verified tariff/CPA, own
    /// real-stock balances and dummy identities. It must coordinate all stage
    /// CP (including both halves and nonmovement spending) before integration.
    pub fn new(
        policy: &impl FuelMovementPolicy,
        stage: &str,
        phase: &str,
        units: BTreeMap<String, FuelUnitAccount>,
        stocks: BTreeMap<String, FuelStock>,
    ) -> Result<Self, String> {
        verify_rules()?;
        let s = Self {
            policy_identity: policy.identity().into(),
            stage: stage.into(),
            phase: phase.into(),
            units,
            stocks,
            used_permits: BTreeSet::new(),
        };
        validate_seed(&s, policy)?;
        Ok(s)
    }
    pub fn stage(&self) -> &str {
        &self.stage
    }
    pub fn phase(&self) -> &str {
        &self.phase
    }
    pub fn units(&self) -> &BTreeMap<String, FuelUnitAccount> {
        &self.units
    }
    pub fn stocks(&self) -> &BTreeMap<String, FuelStock> {
        &self.stocks
    }
    pub fn unit(&self, id: &str) -> Option<&FuelUnitAccount> {
        self.units.get(id)
    }
    pub fn stock(&self, id: &str) -> Option<&FuelStock> {
        self.stocks.get(id)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementMode {
    Land,
    TroopRail,
    TroopSeaBetweenPorts,
}
/// Trusted policy result for an independently authorised movement. No player
/// supplied amount or CP field exists in the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedMovement {
    pub mode: MovementMode,
    pub cp_quarters: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelMovementCommand {
    pub actor: String,
    pub unit: String,
    pub stage: String,
    pub phase: String,
    pub permit: String,
    pub supply: Option<String>,
}
/// Deterministic trusted caller boundary. A real integration must check the
/// actual phase, path, occupancy, control, movement mode and CP; a geometry
/// preview or same-hex candidate alone is not a legal supply trace.
/// The versioned identity must bind the complete permit/cost/range semantics.
pub trait FuelMovementPolicy {
    fn identity(&self) -> &str;
    /// Bind the seed to the actual caller-authorized stage, roster and
    /// inventory. Rechecked on initial publication and replay.
    fn validate_seed(&self, state: &FuelStageState) -> Result<(), String>;

    fn verified_movement(
        &self,
        state: &FuelStageState,
        command: &FuelMovementCommand,
    ) -> Result<VerifiedMovement, String>;
    fn legal_supply_range(
        &self,
        state: &FuelStageState,
        command: &FuelMovementCommand,
        supply: &str,
    ) -> Result<(), String>;
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FuelEvent {
    policy_identity: String,
    command: FuelMovementCommand,
}
fn validate_seed(s: &FuelStageState, p: &impl FuelMovementPolicy) -> Result<(), String> {
    validate_state(s, p)?;
    if !s.used_permits.is_empty()
        || s.units
            .values()
            .any(|u| u.spent_quarters != 0 || u.land_charges != 0)
    {
        return Err("fuel stage seed must begin unspent".into());
    }
    p.validate_seed(s)
}
fn validate_state(s: &FuelStageState, p: &impl FuelMovementPolicy) -> Result<(), String> {
    if s.policy_identity != p.identity()
        || ![&s.policy_identity, &s.stage, &s.phase]
            .into_iter()
            .all(|id| valid_id(id))
    {
        return Err("fuel state policy/stage/phase mismatch".into());
    }
    for (id, u) in &s.units {
        if !valid_id(id)
            || !valid_side(&u.owner)
            || u.land_charges > 2
            || (u.rate.points().is_none_or(|v| v == 0) && u.land_charges > 0)
            || (u.land_charges > 0 && u.spent_quarters == 0)
            || (u.land_charges == 2 && u.spent_quarters <= u.allowance_quarters)
        {
            return Err("invalid fuel unit account".into());
        }
    }
    for (id, stock) in &s.stocks {
        if !valid_id(id) {
            return Err("invalid stock identity".into());
        }
        match stock {
            FuelStock::Real { owner, fuel, ammo }
                if valid_side(owner)
                    && *fuel <= 60
                    && ammo.is_none_or(|a| a <= 40)
                    && !(*fuel == 0 && *ammo == Some(0)) => {}
            FuelStock::Dummy { owner } if valid_side(owner) => {}
            _ => return Err("invalid abstract supply balance".into()),
        }
    }
    if s.used_permits.iter().any(|id| !valid_id(id)) {
        return Err("invalid used movement permit".into());
    }
    Ok(())
}
fn invariant(message: String) -> DurableCommandError {
    DurableCommandError::Event(EventLogError::InvariantRejected(message))
}
pub fn apply_fuel_movement(
    store: &mut DurableEventStore<FuelStageState>,
    policy: &impl FuelMovementPolicy,
    request_id: impl Into<String>,
    expected_version: u64,
    command: FuelMovementCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    verify_rules().map_err(invariant)?;
    if store.store().version() == 0 {
        validate_seed(store.store().state(), policy).map_err(invariant)?;
    }
    let event = GameEvent::new(
        ABSTRACT_FUEL_EVENT,
        serde_json::to_value(FuelEvent {
            policy_identity: policy.identity().into(),
            command,
        })
        .map_err(|e| invariant(e.to_string()))?,
    );
    store.transact(
        request_id,
        expected_version,
        vec![event],
        |state, event| reduce_fuel_event(state, event, policy),
        |state| validate_state(state, policy),
    )
}
pub fn load_fuel_stage(
    json: &str,
    bundle: &BundleIdentity,
    policy: &impl FuelMovementPolicy,
) -> Result<EventStore<FuelStageState>, EventLogError> {
    verify_rules().map_err(EventLogError::InvariantRejected)?;
    let mut first = true;
    EventStore::load_json(
        json,
        bundle,
        &MigrationRegistry::new(),
        |state, event| reduce_fuel_event(state, event, policy),
        |state| {
            if first {
                first = false;
                validate_seed(state, policy)
            } else {
                validate_state(state, policy)
            }
        },
    )
}
pub fn reduce_fuel_event(
    state: &mut FuelStageState,
    event: &LoggedEvent,
    policy: &impl FuelMovementPolicy,
) -> Result<(), String> {
    validate_state(state, policy)?;
    if event.event_type != ABSTRACT_FUEL_EVENT {
        return Err("unsupported fuel event".into());
    }
    let decoded: FuelEvent =
        serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
    if decoded.policy_identity != policy.identity() {
        return Err("fuel event policy identity differs".into());
    }
    account_fuel_movement(state, &decoded.command, policy)
}

/// Internal deterministic accounting used by composed movement reducers.
/// The caller must derive its verified movement, not accept player cost.
pub(crate) fn account_fuel_movement(
    state: &mut FuelStageState,
    c: &FuelMovementCommand,
    policy: &impl FuelMovementPolicy,
) -> Result<(), String> {
    validate_state(state, policy)?;

    if c.stage != state.stage
        || c.phase != state.phase
        || !valid_side(&c.actor)
        || ![&c.unit, &c.permit].into_iter().all(|id| valid_id(id))
        || c.supply.as_ref().is_some_and(|id| !valid_id(id))
    {
        return Err("fuel command owner/stage/phase/policy mismatch".into());
    }
    if state.used_permits.contains(&c.permit) {
        return Err("movement permit already accounted".into());
    }
    let unit = state.units.get(&c.unit).ok_or("unknown fuel unit")?;
    if unit.owner != c.actor {
        return Err("fuel unit owner mismatch".into());
    }
    let movement = policy.verified_movement(state, c)?;
    match movement.mode {
        MovementMode::Land if movement.cp_quarters == 0 || unit.allowance_quarters == 0 => {
            return Err("nonpositive land movement cost or immobile CPA".into());
        }
        MovementMode::TroopRail | MovementMode::TroopSeaBetweenPorts
            if movement.cp_quarters != 0 =>
        {
            return Err("troop rail or between-ports transport must cost zero CP".into());
        }
        _ => {}
    }
    let next_spent = unit
        .spent_quarters
        .checked_add(movement.cp_quarters)
        .ok_or("stage CP overflow")?;
    let mut charges = unit.land_charges;
    let debit = if movement.mode != MovementMode::Land {
        0
    } else {
        let rate = unit.rate.points().ok_or("unknown land fuel tariff")?;
        if rate == 0 {
            0
        } else {
            // Unreachable with this movement-only accounting and zero-CP
            // troop transport. Future nonmovement CP integration must resolve
            // when the second land fuel charge applies before admitting it.
            if unit.spent_quarters > unit.allowance_quarters && charges < 2 {
                return Err("prior nonmovement CPA crossing unresolved".into());
            }
            if next_spent
                > unit
                    .allowance_quarters
                    .checked_mul(2)
                    .ok_or("CPA overflow")?
            {
                return Err("fuel charge beyond second CPA unsupported".into());
            }
            let needed: u8 = if next_spent > unit.allowance_quarters {
                2
            } else {
                1
            };
            let add = needed
                .checked_sub(charges)
                .ok_or("fuel charge state inconsistent")?;
            charges = needed;
            rate * u32::from(add)
        }
    };
    let mut candidate = state.clone();
    if debit == 0 {
        if c.supply.is_some() {
            return Err("zero-charge event must not select supply".into());
        }
    } else {
        let id = c
            .supply
            .as_deref()
            .ok_or("positive fuel charge requires a real supply")?;
        let stock = state.stocks.get(id).ok_or("unknown fuel inventory")?;
        let FuelStock::Real { owner, fuel, ammo } = stock else {
            return Err("dummy supply is not payable".into());
        };
        if owner != &c.actor {
            return Err("fuel supply owner mismatch".into());
        }
        policy.legal_supply_range(state, c, id)?;
        let left = fuel
            .checked_sub(debit)
            .ok_or("insufficient verified fuel")?;
        if left == 0 && *ammo == Some(0) {
            candidate.stocks.remove(id);
        } else {
            candidate
                .stocks
                .insert(id.into(), FuelStock::real(owner, left, *ammo));
        }
    }
    let unit = candidate.units.get_mut(&c.unit).unwrap();
    unit.spent_quarters = next_spent;
    unit.land_charges = charges;
    candidate.used_permits.insert(c.permit.clone());
    validate_state(&candidate, policy)?;
    *state = candidate;
    Ok(())
}
