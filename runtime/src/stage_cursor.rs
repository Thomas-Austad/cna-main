//! Controlled GT1 operations-stage A -> B -> C -> D cursor. Trusted callers
//! attest prior completion; this does not start a live source scenario.
use crate::stage_arrival::{
    self, ArrivalAuthority, ArrivalCommand, ControlledArrivalInventory, ReinforcementReceipt,
};
use crate::stage_joint_c::{
    self, ControlledJointInventory, FinishSegmentCommand, JointAuthority, JointCState,
    TrainingCommand,
};
use crate::stage_organisation::{
    self, ControlledOrganisationBoard, OrganisationAuthority, OrganisationCommand,
    OrganisationState,
};
use crate::{
    DurableCommandError, DurableEventStore, DurableTransactionReceipt,
    stage_weather::{
        self, DeclaredPlayer, OperationsStage, ResolveWeatherCommand, Side, StageWeatherAuthority,
        StageWeatherState,
    },
};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
pub const DECLARE_EVENT: &str = "land.stage-initiative-declaration";
const SCENARIO_RULES: [(&str, &str); 3] = [
    (
        "rules/20-sequence-of-play.md",
        "ea81b728909089c17aa60c1f5477a2dcfb84dd9bcc2e2c92971c732202f29acb",
    ),
    (
        "rules/scenarios/10-the-italians.md",
        "45fa1467b7403d851ac0cd55366229796a0dad5014b4d60d40de60b7b4c56a9e",
    ),
    (
        "data/scenarios/grazianis-offensive.json",
        "2058f8b5bb6aa007439648704dce54737519ccf6e2f1ece2613ef762835271b7",
    ),
];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StagePhase {
    ADeclaration,
    BWeather,
    COrganisation,
    DConvoyArrival,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InitiativeChoice {
    First,
    Last,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerOrder {
    pub player_a: Side,
    pub player_b: Side,
}
impl PlayerOrder {
    fn from_choice(initiative: Side, choice: InitiativeChoice) -> Self {
        let other = match initiative {
            Side::Axis => Side::Cw,
            Side::Cw => Side::Axis,
        };
        match choice {
            InitiativeChoice::First => Self {
                player_a: initiative,
                player_b: other,
            },
            InitiativeChoice::Last => Self {
                player_a: other,
                player_b: initiative,
            },
        }
    }
    fn declared(self, initiative: Side) -> DeclaredPlayer {
        if self.player_a == initiative {
            DeclaredPlayer::A
        } else {
            DeclaredPlayer::B
        }
    }
}
/// Trusted host's prior authority. Digests are attestations from the
/// authoritative preceding phases, never player parameters. This isolated
/// module does not establish that convoy planning actually completed.
pub struct VerifiedStageEntry {
    stage: OperationsStage,
    initiative: Side,
    seed: [u8; 32],
    identity: String,
    organisation: Option<OrganisationAuthority>,
    joint: Option<JointAuthority>,
    arrival: Option<ArrivalAuthority>,
}
impl VerifiedStageEntry {
    /// Controlled Graziani GT1 only; stages 2/3 additionally require the host's
    /// verified prior-stage completion. Secret seed is committed before A.
    pub fn graziani_gt1_after_verified_prelude(
        stage: OperationsStage,
        initiative: Side,
        turn_prelude: [u8; 32],
        previous_stage: Option<[u8; 32]>,
        seed: [u8; 32],
    ) -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/cna");
        for (path, pin) in SCENARIO_RULES {
            crate::map_geometry::source_bytes(&root, path, pin)?;
        }
        if stage.game_turn != 1
            || !(1..=3).contains(&stage.operations_stage)
            || initiative != Side::Axis
            || turn_prelude == [0; 32]
            || (stage.operations_stage == 1) != previous_stage.is_none()
            || previous_stage == Some([0; 32])
        {
            return Err("invalid controlled Graziani GT1 prior stage authority".into());
        }
        let mut h = Sha256::new();
        h.update(b"cna-graziani-stage-entry-v1\0");
        h.update(stage.game_turn.to_be_bytes());
        h.update([stage.operations_stage, 0]);
        h.update(turn_prelude);
        if let Some(prev) = previous_stage {
            h.update([1]);
            h.update(prev);
        } else {
            h.update([0]);
        }
        h.update(seed);
        let identity = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        // Validate the same pinned weather source for all stage entry seeds.
        StageWeatherAuthority::after_verified_declaration(
            stage,
            initiative,
            DeclaredPlayer::A,
            seed,
        )?;
        Ok(Self {
            stage,
            initiative,
            seed,
            identity,
            organisation: None,
            joint: None,
            arrival: None,
        })
    }
    /// Optional controlled C board, bound to authority before phase A.
    pub fn with_controlled_organisation(
        mut self,
        board: ControlledOrganisationBoard,
    ) -> Result<Self, String> {
        if self.organisation.is_some() {
            return Err("organisation authority already bound".into());
        }
        let mut h = Sha256::new();
        h.update(b"cna-stage-organisation-entry-v1\0");
        h.update(self.identity.as_bytes());
        h.update(serde_json::to_vec(&board).map_err(|e| e.to_string())?);
        self.identity = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        self.organisation = Some(OrganisationAuthority::new(board)?);
        Ok(self)
    }
    pub fn with_controlled_joint_inventory(
        mut self,
        inventory: ControlledJointInventory,
    ) -> Result<Self, String> {
        if self.joint.is_some() {
            return Err("joint inventory already bound".into());
        }
        let org = self
            .organisation
            .as_ref()
            .ok_or("joint inventory requires controlled organisation board")?
            .initial();
        let mut h = Sha256::new();
        h.update(b"cna-stage-joint-entry-v1\0");
        h.update(self.identity.as_bytes());
        h.update(serde_json::to_vec(&inventory).map_err(|e| e.to_string())?);
        self.identity = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        self.joint = Some(JointAuthority::new(inventory, &org)?);
        Ok(self)
    }
    pub fn with_controlled_arrival_inventory(
        mut self,
        inventory: ControlledArrivalInventory,
    ) -> Result<Self, String> {
        if self.arrival.is_some() || self.joint.is_none() {
            return Err("arrival inventory requires joint controlled stage authority".into());
        }
        let org = self
            .organisation
            .as_ref()
            .ok_or("missing controlled board")?
            .initial();
        let mut h = Sha256::new();
        h.update(b"cna-stage-arrival-entry-v1\0");
        h.update(self.identity.as_bytes());
        h.update(serde_json::to_vec(&inventory).map_err(|e| e.to_string())?);
        self.identity = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        self.arrival = Some(ArrivalAuthority::new(inventory, &org)?);
        Ok(self)
    }
    fn weather(&self, order: PlayerOrder) -> Result<StageWeatherAuthority, String> {
        StageWeatherAuthority::after_verified_declaration(
            self.stage,
            self.initiative,
            order.declared(self.initiative),
            self.seed,
        )
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageCursor {
    authority_identity: String,
    stage: OperationsStage,
    initiative: Side,
    phase: StagePhase,
    order: Option<PlayerOrder>,
    weather: Option<StageWeatherState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    organisation: Option<OrganisationState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joint: Option<JointCState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reinforcement: Option<ReinforcementReceipt>,
}
impl StageCursor {
    pub fn new(a: &VerifiedStageEntry) -> Self {
        Self {
            authority_identity: a.identity.clone(),
            stage: a.stage,
            initiative: a.initiative,
            phase: StagePhase::ADeclaration,
            order: None,
            weather: None,
            organisation: a.organisation.as_ref().map(OrganisationAuthority::initial),
            joint: a.joint.as_ref().map(|_| JointCState::new()),
            reinforcement: None,
        }
    }
    pub fn phase(&self) -> StagePhase {
        self.phase
    }
    pub fn order(&self) -> Option<PlayerOrder> {
        self.order
    }
    pub fn weather(&self) -> Option<&StageWeatherState> {
        self.weather.as_ref()
    }
    pub fn organisation(&self) -> Option<&OrganisationState> {
        self.organisation.as_ref()
    }
    pub fn joint(&self) -> Option<&JointCState> {
        self.joint.as_ref()
    }
    pub fn reinforcement(&self) -> Option<&ReinforcementReceipt> {
        self.reinforcement.as_ref()
    }
    fn validate(&self, a: &VerifiedStageEntry) -> Result<(), String> {
        if let Some(r) = &self.reinforcement {
            if self.phase != StagePhase::DConvoyArrival
                || self.stage.game_turn != 1
                || self.stage.operations_stage != 3
            {
                return Err("reinforcement outside due D".into());
            }
            a.arrival
                .as_ref()
                .ok_or("missing arrival authority")?
                .validate(self.organisation.as_ref().ok_or("missing organisation")?, r)?;
        }

        match (&self.joint, &a.joint) {
            (None, None) => {
                if self.phase == StagePhase::DConvoyArrival {
                    return Err("D requires completed joint inventory".into());
                }
            }
            (Some(j), Some(p)) => {
                j.validate(p, self.organisation.as_ref().ok_or("missing organisation")?)?;
                if matches!(self.phase, StagePhase::ADeclaration | StagePhase::BWeather)
                    && *j != JointCState::new()
                {
                    return Err("joint state mutated before C".into());
                }
                if (self.phase == StagePhase::DConvoyArrival) != j.all_complete() {
                    return Err("joint completion phase mismatch".into());
                }
            }
            _ => return Err("joint inventory authority mismatch".into()),
        }

        match (&self.organisation, &a.organisation) {
            (None, None) => (),
            (Some(s), Some(p)) => {
                s.validate(p)?;
                if matches!(self.phase, StagePhase::ADeclaration | StagePhase::BWeather)
                    && *s != p.initial()
                {
                    return Err("organisation mutated before C".into());
                }
            }
            _ => return Err("organisation authority mismatch".into()),
        }

        if self.authority_identity != a.identity
            || self.stage != a.stage
            || self.initiative != a.initiative
        {
            return Err("stage authority mismatch".into());
        }
        match (self.phase, self.order, self.weather.as_ref()) {
            (StagePhase::ADeclaration, None, None) => Ok(()),
            (StagePhase::BWeather, Some(o), Some(w))
            | (StagePhase::COrganisation, Some(o), Some(w))
            | (StagePhase::DConvoyArrival, Some(o), Some(w)) => {
                if o.player_a == o.player_b {
                    return Err("invalid player order".into());
                }
                w.validate(&a.weather(o)?)?;
                if matches!(
                    self.phase,
                    StagePhase::COrganisation | StagePhase::DConvoyArrival
                ) != w.outcome().is_some()
                {
                    return Err("weather/cursor mismatch".into());
                }
                Ok(())
            }
            _ => Err("invalid stage cursor state".into()),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclareCommand {
    pub actor: Side,
    pub stage: OperationsStage,
    pub phase: StagePhase,
    pub choice: InitiativeChoice,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclareEvent {
    authority_identity: String,
    command: DeclareCommand,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OrganisationEvent {
    authority_identity: String,
    command: OrganisationCommand,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JointEvent<T> {
    authority_identity: String,
    command: T,
}
fn reduce(s: &mut StageCursor, event: &LoggedEvent, a: &VerifiedStageEntry) -> Result<(), String> {
    s.validate(a)?;
    match event.event_type.as_str() {
        DECLARE_EVENT => {
            let e: DeclareEvent =
                serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
            if e.authority_identity != a.identity
                || s.phase != StagePhase::ADeclaration
                || e.command.phase != s.phase
                || e.command.stage != s.stage
                || e.command.actor != s.initiative
            {
                return Err("invalid declaration actor/stage/phase".into());
            }
            let order = PlayerOrder::from_choice(s.initiative, e.command.choice);
            let weather = StageWeatherState::new(&a.weather(order)?)?;
            s.order = Some(order);
            s.weather = Some(weather);
            s.phase = StagePhase::BWeather;
        }
        stage_weather::WEATHER_EVENT => {
            if s.phase != StagePhase::BWeather {
                return Err("weather requires phase B after declaration".into());
            }
            let authority = a.weather(s.order.ok_or("missing declaration")?)?;
            stage_weather::reduce(
                s.weather.as_mut().ok_or("missing weather")?,
                event,
                &authority,
            )?;
            s.phase = StagePhase::COrganisation;
        }
        stage_organisation::ORGANISE_EVENT => {
            let e: OrganisationEvent =
                serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
            if e.authority_identity != a.identity
                || e.command.stage != s.stage
                || e.command.phase != StagePhase::COrganisation
                || s.phase != StagePhase::COrganisation
            {
                return Err("wrong organisation stage/phase/authority".into());
            }
            if let Some(j) = &s.joint {
                j.may_organise(
                    &e.command,
                    s.organisation.as_ref().ok_or("missing organisation")?,
                )?;
            }
            s.organisation
                .as_mut()
                .ok_or("no controlled organisation")?
                .apply(
                    a.organisation.as_ref().ok_or("missing authority")?,
                    &e.command,
                )?;
        }
        stage_joint_c::FINISH_SEGMENT_EVENT => {
            let e: JointEvent<FinishSegmentCommand> =
                serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
            if e.authority_identity != a.identity
                || e.command.stage != s.stage
                || e.command.phase != StagePhase::COrganisation
                || s.phase != StagePhase::COrganisation
            {
                return Err("wrong segment stage/phase/authority".into());
            }
            let joint = s.joint.as_mut().ok_or("no joint inventory")?;
            joint.finish(
                a.joint.as_ref().ok_or("missing joint authority")?,
                &e.command,
            )?;
            if joint.all_complete() {
                s.phase = StagePhase::DConvoyArrival
            }
        }
        stage_joint_c::TRAINING_EVENT => {
            let e: JointEvent<TrainingCommand> =
                serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
            if e.authority_identity != a.identity
                || e.command.stage != s.stage
                || e.command.phase != StagePhase::COrganisation
                || s.phase != StagePhase::COrganisation
            {
                return Err("wrong training stage/phase/authority".into());
            }
            s.joint
                .as_mut()
                .ok_or("no joint inventory")?
                .declare_training(
                    a.joint.as_ref().ok_or("missing joint authority")?,
                    s.organisation.as_ref().ok_or("missing organisation")?,
                    &e.command,
                )?;
        }
        stage_arrival::ARRIVAL_EVENT => {
            let e: JointEvent<ArrivalCommand> =
                serde_json::from_value(event.payload.clone()).map_err(|e| e.to_string())?;
            if e.authority_identity != a.identity
                || e.command.stage != s.stage
                || s.phase != StagePhase::DConvoyArrival
                || s.reinforcement.is_some()
            {
                return Err("invalid arrival authority/phase or already arrived".into());
            }
            s.reinforcement = Some(
                a.arrival
                    .as_ref()
                    .ok_or("missing arrival authority")?
                    .apply(
                        s.organisation.as_ref().ok_or("missing organisation")?,
                        &e.command,
                    )?,
            );
        }
        _ => return Err("unexpected stage cursor event".into()),
    }
    Ok(())
}
fn invariant(e: String) -> DurableCommandError {
    DurableCommandError::Event(EventLogError::InvariantRejected(e))
}
fn validate_before(
    store: &DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
) -> Result<(), DurableCommandError> {
    let s = store.store().state();
    s.validate(a).map_err(invariant)?;
    let expected = match store.store().version() {
        0 => StagePhase::ADeclaration,
        1 => StagePhase::BWeather,
        2 => StagePhase::COrganisation,
        3.. if a.organisation.is_some() => {
            if a.joint.is_some() && s.phase == StagePhase::DConvoyArrival {
                StagePhase::DConvoyArrival
            } else {
                StagePhase::COrganisation
            }
        }
        _ => return Err(invariant("unexpected cursor version".into())),
    };
    if s.phase != expected {
        return Err(invariant("stage cursor version mismatch".into()));
    }
    Ok(())
}
pub fn declare_initiative(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    command: DeclareCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    validate_before(store, a)?;
    let event = GameEvent::new(
        DECLARE_EVENT,
        serde_json::to_value(DeclareEvent {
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
pub fn resolve_stage_weather(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    command: ResolveWeatherCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    validate_before(store, a)?;
    let order = store
        .store()
        .state()
        .order
        .ok_or_else(|| invariant("weather requires declaration".into()))?;
    let event = stage_weather::weather_event(&a.weather(order).map_err(invariant)?, command)
        .map_err(invariant)?;
    store.transact(
        request,
        version,
        vec![event],
        |s, e| reduce(s, e, a),
        |s| s.validate(a),
    )
}
pub fn organise_assigned(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    command: OrganisationCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    validate_before(store, a)?;
    let event = GameEvent::new(
        stage_organisation::ORGANISE_EVENT,
        serde_json::to_value(OrganisationEvent {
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
fn joint_command<T: Serialize>(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    event_type: &str,
    command: T,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    validate_before(store, a)?;
    let event = GameEvent::new(
        event_type,
        serde_json::to_value(JointEvent {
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
pub fn finish_organisation_segment(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    command: FinishSegmentCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    joint_command(
        store,
        a,
        request,
        version,
        stage_joint_c::FINISH_SEGMENT_EVENT,
        command,
    )
}
pub fn declare_training(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    command: TrainingCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    joint_command(
        store,
        a,
        request,
        version,
        stage_joint_c::TRAINING_EVENT,
        command,
    )
}
pub fn apply_reinforcement_arrival(
    store: &mut DurableEventStore<StageCursor>,
    a: &VerifiedStageEntry,
    request: impl Into<String>,
    version: u64,
    command: ArrivalCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    joint_command(
        store,
        a,
        request,
        version,
        stage_arrival::ARRIVAL_EVENT,
        command,
    )
}
pub fn load_stage_cursor(
    json: &str,
    bundle: &BundleIdentity,
    a: &VerifiedStageEntry,
) -> Result<EventStore<StageCursor>, EventLogError> {
    let mut first = true;
    let store = EventStore::load_json(
        json,
        bundle,
        &MigrationRegistry::new(),
        |s, e| reduce(s, e, a),
        |s| {
            if first {
                first = false;
                if *s != StageCursor::new(a) {
                    return Err("forged initial stage cursor".into());
                }
            }
            s.validate(a)
        },
    )?;
    // One transition per transaction, including on adversarial restore.
    let expected = match store.version() {
        0 => StagePhase::ADeclaration,
        1 => StagePhase::BWeather,
        2 => StagePhase::COrganisation,
        3.. if a.organisation.is_some() => {
            if a.joint.is_some() && store.state().phase == StagePhase::DConvoyArrival {
                StagePhase::DConvoyArrival
            } else {
                StagePhase::COrganisation
            }
        }
        _ => {
            return Err(EventLogError::InvariantRejected(
                "unexpected cursor version".into(),
            ));
        }
    };
    if store.state().phase != expected || store.transactions().iter().any(|r| r.events.len() != 1) {
        return Err(EventLogError::InvariantRejected(
            "unexpected cursor transaction structure".into(),
        ));
    }
    Ok(store)
}
