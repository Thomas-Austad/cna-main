//! Source-neutral setup, Start, and first-order choice handoff.
//!
//! The caller supplies an immutable, fingerprinted setup policy and the two
//! sides for a synthetic session. Start is accepted only when every declared
//! requirement has a validated, durable record. The designated side then
//! chooses whether it or the other side acts first. No game-specific setup
//! rules, phase sequence, or source values are defined here.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter};

use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
    canonical_state_hash,
};
use serde::{Deserialize, Serialize};

use crate::phase_command::{
    OpaquePhaseId, PhaseCommand, PhaseState, PhaseTransitionMachine, build_phase_transition_event,
    reduce_phase_transition_event,
};
use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};

const SETUP_PHASE: &str = "session.setup";
const FIRST_CHOICE_PHASE: &str = "session.first-choice";
const ACTIVE_PHASE: &str = "session.active";

const SETUP_RECORDED_EVENT: &str = "session.setup-recorded";
const SESSION_STARTED_EVENT: &str = "session.started";
const FIRST_ORDER_CHOSEN_EVENT: &str = "session.first-order-chosen";

/// An opaque ID for a side, setup requirement, or caller-defined setup value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionToken(String);

impl SessionToken {
    pub fn new(value: impl Into<String>) -> Result<Self, EventLogError> {
        let value = value.into();
        validate_token(&value).map_err(EventLogError::InvariantRejected)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for SessionToken {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// One required setup record, owned by a side and constrained to listed values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupRequirement {
    id: SessionToken,
    owner: SessionToken,
    allowed_values: Vec<SessionToken>,
}

impl SetupRequirement {
    pub fn new(id: SessionToken, owner: SessionToken, allowed_values: Vec<SessionToken>) -> Self {
        Self {
            id,
            owner,
            allowed_values,
        }
    }
}

/// Immutable session policy, serialized in the initial state and bound to the
/// save's bundle identity. It is repeated by the caller when reopening.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPolicy {
    sides: [SessionToken; 2],
    first_choice_side: SessionToken,
    requirements: Vec<SetupRequirement>,
}

impl SessionPolicy {
    pub fn new(
        sides: [SessionToken; 2],
        first_choice_side: SessionToken,
        mut requirements: Vec<SetupRequirement>,
    ) -> Result<Self, EventLogError> {
        for requirement in &mut requirements {
            requirement.allowed_values.sort();
        }
        requirements.sort_by(|left, right| left.id.cmp(&right.id));
        let policy = Self {
            sides,
            first_choice_side,
            requirements,
        };
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(policy)
    }

    pub fn sides(&self) -> &[SessionToken; 2] {
        &self.sides
    }

    pub fn first_choice_side(&self) -> &SessionToken {
        &self.first_choice_side
    }

    pub fn requirements(&self) -> &[SetupRequirement] {
        &self.requirements
    }

    pub fn fingerprint(&self) -> Result<String, EventLogError> {
        canonical_state_hash(self)
    }

    /// The synthetic identity deliberately uses zero source pins. It must not
    /// be mistaken for a validated CNA content bundle.
    pub fn bundle_identity(&self) -> Result<BundleIdentity, EventLogError> {
        let fingerprint = self.fingerprint()?;
        let content_digest = fingerprint.strip_prefix("sha256:").ok_or_else(|| {
            EventLogError::InvariantRejected("policy hash lacks SHA-256 prefix".to_owned())
        })?;
        BundleIdentity::from_components(1, content_digest, "0".repeat(40), "0".repeat(40))
    }

    fn validate(&self) -> Result<(), String> {
        for side in &self.sides {
            validate_token(side.as_str())?;
        }
        if self.sides[0] == self.sides[1] {
            return Err("session policy must declare two distinct sides".to_owned());
        }
        if !self.sides.contains(&self.first_choice_side) {
            return Err("first-choice side must be one of the declared sides".to_owned());
        }
        if self.requirements.is_empty() {
            return Err("session policy must declare at least one setup requirement".to_owned());
        }

        let mut requirement_ids = BTreeSet::new();
        for requirement in &self.requirements {
            validate_token(requirement.id.as_str())?;
            validate_token(requirement.owner.as_str())?;
            if !self.sides.contains(&requirement.owner) {
                return Err(format!(
                    "setup requirement {} has an undeclared owner",
                    requirement.id
                ));
            }
            if !requirement_ids.insert(requirement.id.clone()) {
                return Err(format!("duplicate setup requirement {}", requirement.id));
            }
            if requirement.allowed_values.is_empty() {
                return Err(format!(
                    "setup requirement {} has no allowed values",
                    requirement.id
                ));
            }
            let mut values = BTreeSet::new();
            for value in &requirement.allowed_values {
                validate_token(value.as_str())?;
                if !values.insert(value.clone()) {
                    return Err(format!(
                        "setup requirement {} has duplicate allowed value {}",
                        requirement.id, value
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct SessionMachine {
    identity: String,
}

impl SessionMachine {
    fn new(policy: &SessionPolicy) -> Result<Self, EventLogError> {
        policy
            .validate()
            .map_err(EventLogError::InvariantRejected)?;
        Ok(Self {
            identity: format!("session-handoff/v1/{}", policy.fingerprint()?),
        })
    }
}

impl PhaseTransitionMachine for SessionMachine {
    fn identity(&self) -> &str {
        &self.identity
    }

    fn contains_phase(&self, phase: &OpaquePhaseId) -> bool {
        matches!(
            phase.as_str(),
            SETUP_PHASE | FIRST_CHOICE_PHASE | ACTIVE_PHASE
        )
    }

    fn allows_transition(&self, from: &OpaquePhaseId, to: &OpaquePhaseId) -> bool {
        matches!(
            (from.as_str(), to.as_str()),
            (SETUP_PHASE, FIRST_CHOICE_PHASE) | (FIRST_CHOICE_PHASE, ACTIVE_PHASE)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstOrderChoice {
    First,
    Second,
}

impl FirstOrderChoice {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Second => "second",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordedSetupChoice {
    actor: SessionToken,
    value: SessionToken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstOrderResult {
    actor: SessionToken,
    choice: FirstOrderChoice,
    acting_order: [SessionToken; 2],
}

/// Persisted setup requirements/records and the Start/first-choice state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionState {
    policy: SessionPolicy,
    phase: PhaseState,
    records: BTreeMap<SessionToken, RecordedSetupChoice>,
    started: bool,
    first_order: Option<FirstOrderResult>,
}

impl SessionState {
    pub fn new(policy: SessionPolicy) -> Result<Self, EventLogError> {
        let machine = SessionMachine::new(&policy)?;
        let state = Self {
            policy,
            phase: PhaseState::new(&machine, phase_id(SETUP_PHASE)?)?,
            records: BTreeMap::new(),
            started: false,
            first_order: None,
        };
        validate_session_state(&state, &state.policy, &machine)
            .map_err(EventLogError::InvariantRejected)?;
        Ok(state)
    }

    pub fn policy(&self) -> &SessionPolicy {
        &self.policy
    }

    pub fn phase(&self) -> &OpaquePhaseId {
        self.phase.current()
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn missing_requirements(&self) -> Vec<SessionToken> {
        missing_requirements(self, &self.policy)
    }

    pub fn recorded_value(&self, requirement: &SessionToken) -> Option<&SessionToken> {
        self.records.get(requirement).map(|record| &record.value)
    }

    pub fn first_order_choice(&self) -> Option<&FirstOrderChoice> {
        self.first_order.as_ref().map(|result| &result.choice)
    }

    pub fn acting_order(&self) -> Option<&[SessionToken; 2]> {
        self.first_order.as_ref().map(|result| &result.acting_order)
    }
}

#[derive(Debug)]
pub enum SessionCommandError {
    Rejected(String),
    Durable(DurableCommandError),
}

impl Display for SessionCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(reason) => write!(formatter, "command rejected: {reason}"),
            Self::Durable(error) => Display::fmt(error, formatter),
        }
    }
}

impl Error for SessionCommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Rejected(_) => None,
            Self::Durable(error) => Some(error),
        }
    }
}

pub fn apply_setup_record(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    actor: SessionToken,
    requirement: SessionToken,
    value: SessionToken,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    let event = setup_record_event(actor, requirement, value)?;
    transact_session(store, policy, request_id, expected_version, vec![event])
}

pub fn apply_start(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    let state = store.store().state();
    if state.phase.current().as_str() != SETUP_PHASE {
        return Err(SessionCommandError::Rejected(
            "Start has already been accepted or setup is no longer active".to_owned(),
        ));
    }
    let fingerprint = policy
        .fingerprint()
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    let started = serde_json::to_value(StartedPayload {
        policy_fingerprint: fingerprint,
    })
    .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    let events = vec![
        GameEvent::new(SESSION_STARTED_EVENT, started),
        build_phase_transition_event(PhaseCommand::new(
            phase_id(SETUP_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
            phase_id(FIRST_CHOICE_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
        ))
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
    ];
    transact_session(store, policy, request_id, expected_version, events)
}

pub fn apply_first_order_choice(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    actor: SessionToken,
    choice: FirstOrderChoice,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    ensure_policy(store.store().state(), policy)?;
    ensure_unused_request_id(store, request_id)?;
    let state = store.store().state();
    if state.phase.current().as_str() != FIRST_CHOICE_PHASE {
        let reason = if state.first_order.is_some() {
            "first-order choice has already been recorded"
        } else {
            "first-order choice is available only after Start"
        };
        return Err(SessionCommandError::Rejected(reason.to_owned()));
    }
    if actor != policy.first_choice_side {
        return Err(SessionCommandError::Rejected(format!(
            "only designated side {} may choose the first acting order",
            policy.first_choice_side
        )));
    }
    if state.first_order.is_some() {
        return Err(SessionCommandError::Rejected(
            "first-order choice has already been recorded".to_owned(),
        ));
    }

    let choice_event = serde_json::to_value(FirstOrderPayload { actor, choice })
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    let events = vec![
        GameEvent::new(FIRST_ORDER_CHOSEN_EVENT, choice_event),
        build_phase_transition_event(PhaseCommand::new(
            phase_id(FIRST_CHOICE_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
            phase_id(ACTIVE_PHASE)
                .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
        ))
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?,
    ];
    transact_session(store, policy, request_id, expected_version, events)
}

pub fn load_session_state(
    json: &str,
    expected_bundle: &BundleIdentity,
    policy: &SessionPolicy,
) -> Result<EventStore<SessionState>, EventLogError> {
    policy
        .validate()
        .map_err(EventLogError::InvariantRejected)?;
    let machine = SessionMachine::new(policy)?;
    EventStore::load_json(
        json,
        expected_bundle,
        &MigrationRegistry::new(),
        |state, event| reduce_session_event(state, event, policy, &machine),
        |state| validate_session_state(state, policy, &machine),
    )
}

fn transact_session(
    store: &mut DurableEventStore<SessionState>,
    policy: &SessionPolicy,
    request_id: &str,
    expected_version: u64,
    events: Vec<GameEvent>,
) -> Result<DurableTransactionReceipt, SessionCommandError> {
    let machine = SessionMachine::new(policy)
        .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    store
        .transact(
            request_id.to_owned(),
            expected_version,
            events,
            |state, event| reduce_session_event(state, event, policy, &machine),
            |state| validate_session_state(state, policy, &machine),
        )
        .map_err(SessionCommandError::Durable)
}

fn reduce_session_event(
    state: &mut SessionState,
    event: &LoggedEvent,
    policy: &SessionPolicy,
    machine: &SessionMachine,
) -> Result<(), String> {
    if &state.policy != policy {
        return Err("saved setup policy differs from the requested immutable policy".to_owned());
    }
    match event.event_type.as_str() {
        SETUP_RECORDED_EVENT => {
            if state.phase.current().as_str() != SETUP_PHASE || state.started {
                return Err("setup records are accepted only before Start".to_owned());
            }
            let payload: SetupRecordPayload = serde_json::from_value(event.payload.clone())
                .map_err(|error| format!("invalid setup record payload: {error}"))?;
            let requirement = policy
                .requirements
                .iter()
                .find(|candidate| candidate.id == payload.requirement)
                .ok_or_else(|| format!("unknown setup requirement {}", payload.requirement))?;
            if payload.actor != requirement.owner {
                return Err(format!(
                    "side {} does not own setup requirement {}",
                    payload.actor, requirement.id
                ));
            }
            if !requirement.allowed_values.contains(&payload.value) {
                return Err(format!(
                    "value {} is not allowed for setup requirement {}",
                    payload.value, requirement.id
                ));
            }
            if state.records.contains_key(&payload.requirement) {
                return Err(format!(
                    "setup requirement {} already has a record",
                    payload.requirement
                ));
            }
            state.records.insert(
                payload.requirement,
                RecordedSetupChoice {
                    actor: payload.actor,
                    value: payload.value,
                },
            );
            Ok(())
        }
        SESSION_STARTED_EVENT => {
            if state.phase.current().as_str() != SETUP_PHASE || state.started {
                return Err("session cannot Start again".to_owned());
            }
            let payload: StartedPayload = serde_json::from_value(event.payload.clone())
                .map_err(|error| format!("invalid Start payload: {error}"))?;
            if payload.policy_fingerprint != policy.fingerprint().map_err(|e| e.to_string())? {
                return Err("Start payload does not match immutable setup policy".to_owned());
            }
            let missing = missing_requirements(state, policy);
            if !missing.is_empty() {
                return Err(format!(
                    "setup incomplete; missing required records: {}",
                    join_tokens(&missing)
                ));
            }
            state.started = true;
            Ok(())
        }
        FIRST_ORDER_CHOSEN_EVENT => {
            if !state.started || state.phase.current().as_str() != FIRST_CHOICE_PHASE {
                return Err("first-order choice is available only after Start".to_owned());
            }
            if state.first_order.is_some() {
                return Err("first-order choice has already been recorded".to_owned());
            }
            let payload: FirstOrderPayload = serde_json::from_value(event.payload.clone())
                .map_err(|error| format!("invalid first-order choice payload: {error}"))?;
            if payload.actor != policy.first_choice_side {
                return Err(format!(
                    "only designated side {} may choose the first acting order",
                    policy.first_choice_side
                ));
            }
            let other = if payload.actor == policy.sides[0] {
                policy.sides[1].clone()
            } else {
                policy.sides[0].clone()
            };
            let acting_order = match payload.choice {
                FirstOrderChoice::First => [payload.actor.clone(), other],
                FirstOrderChoice::Second => [other, payload.actor.clone()],
            };
            state.first_order = Some(FirstOrderResult {
                actor: payload.actor,
                choice: payload.choice,
                acting_order,
            });
            Ok(())
        }
        crate::phase_command::PHASE_TRANSITION_EVENT => {
            match state.phase.current().as_str() {
                SETUP_PHASE => {
                    if !state.started || !missing_requirements(state, policy).is_empty() {
                        return Err(
                            "Start phase transition lacks complete validated setup".to_owned()
                        );
                    }
                }
                FIRST_CHOICE_PHASE => {
                    if !state.started || state.first_order.is_none() {
                        return Err(
                            "active phase transition requires the first-order choice".to_owned()
                        );
                    }
                }
                _ => return Err("no further phase transition is allowed".to_owned()),
            }
            reduce_phase_transition_event(&mut state.phase, event, machine)
        }
        other => Err(format!("unsupported session event type {other:?}")),
    }
}

fn validate_session_state(
    state: &SessionState,
    policy: &SessionPolicy,
    machine: &SessionMachine,
) -> Result<(), String> {
    policy.validate()?;
    if &state.policy != policy {
        return Err("saved setup policy differs from the requested immutable policy".to_owned());
    }
    if state.phase.machine_identity() != machine.identity() {
        return Err("saved phase machine identity differs from the session policy".to_owned());
    }

    for (requirement_id, record) in &state.records {
        let requirement = policy
            .requirements
            .iter()
            .find(|candidate| &candidate.id == requirement_id)
            .ok_or_else(|| {
                format!("record references unknown setup requirement {requirement_id}")
            })?;
        if record.actor != requirement.owner {
            return Err(format!("record for {requirement_id} has the wrong owner"));
        }
        if !requirement.allowed_values.contains(&record.value) {
            return Err(format!(
                "record for {requirement_id} has a disallowed value"
            ));
        }
    }

    let current = state.phase.current().as_str();
    match current {
        SETUP_PHASE => {
            if state.started || state.first_order.is_some() {
                return Err("setup phase has contradictory Start or choice state".to_owned());
            }
        }
        FIRST_CHOICE_PHASE => {
            if !state.started || state.first_order.is_some() {
                return Err("first-choice phase has contradictory session state".to_owned());
            }
            let missing = missing_requirements(state, policy);
            if !missing.is_empty() {
                return Err(format!(
                    "first-choice phase has missing setup records: {}",
                    join_tokens(&missing)
                ));
            }
        }
        ACTIVE_PHASE => {
            if !state.started {
                return Err("active phase has no accepted Start".to_owned());
            }
            let missing = missing_requirements(state, policy);
            if !missing.is_empty() {
                return Err(format!(
                    "active phase has missing setup records: {}",
                    join_tokens(&missing)
                ));
            }
            let result = state
                .first_order
                .as_ref()
                .ok_or_else(|| "active phase has no first-order choice".to_owned())?;
            if result.actor != policy.first_choice_side {
                return Err("first-order choice actor differs from policy".to_owned());
            }
            let other = if result.actor == policy.sides[0] {
                policy.sides[1].clone()
            } else {
                policy.sides[0].clone()
            };
            let expected_order = match result.choice {
                FirstOrderChoice::First => [result.actor.clone(), other],
                FirstOrderChoice::Second => [other, result.actor.clone()],
            };
            if result.acting_order != expected_order {
                return Err(
                    "persisted acting order does not match the chosen preference".to_owned(),
                );
            }
        }
        _ => return Err("session phase is not recognized by the handoff machine".to_owned()),
    }
    Ok(())
}

fn missing_requirements(state: &SessionState, policy: &SessionPolicy) -> Vec<SessionToken> {
    policy
        .requirements
        .iter()
        .filter(|requirement| !state.records.contains_key(&requirement.id))
        .map(|requirement| requirement.id.clone())
        .collect()
}

fn ensure_policy(state: &SessionState, policy: &SessionPolicy) -> Result<(), SessionCommandError> {
    policy.validate().map_err(SessionCommandError::Rejected)?;
    if &state.policy != policy {
        return Err(SessionCommandError::Rejected(
            "supplied policy does not match the save's immutable setup policy".to_owned(),
        ));
    }
    Ok(())
}

fn ensure_unused_request_id(
    store: &DurableEventStore<SessionState>,
    request_id: &str,
) -> Result<(), SessionCommandError> {
    if store
        .store()
        .transactions()
        .iter()
        .any(|transaction| transaction.request_id == request_id)
    {
        return Err(SessionCommandError::Rejected(
            "request id has already been used".to_owned(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupRecordPayload {
    actor: SessionToken,
    requirement: SessionToken,
    value: SessionToken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StartedPayload {
    policy_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstOrderPayload {
    actor: SessionToken,
    choice: FirstOrderChoice,
}

fn setup_record_event(
    actor: SessionToken,
    requirement: SessionToken,
    value: SessionToken,
) -> Result<GameEvent, SessionCommandError> {
    let payload = serde_json::to_value(SetupRecordPayload {
        actor,
        requirement,
        value,
    })
    .map_err(|error| SessionCommandError::Rejected(error.to_string()))?;
    Ok(GameEvent::new(SETUP_RECORDED_EVENT, payload))
}

fn phase_id(value: &str) -> Result<OpaquePhaseId, EventLogError> {
    OpaquePhaseId::new(value)
}

fn validate_token(value: &str) -> Result<(), String> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err(
            "session identifiers must use ASCII letters, digits, '.', '_' or '-'".to_owned(),
        );
    }
    Ok(())
}

fn join_tokens(tokens: &[SessionToken]) -> String {
    tokens
        .iter()
        .map(SessionToken::as_str)
        .collect::<Vec<_>>()
        .join(",")
}

/// Construct an in-memory version-zero store for the caller's synthetic policy.
pub fn new_session_store(
    policy: &SessionPolicy,
) -> Result<EventStore<SessionState>, EventLogError> {
    EventStore::new(
        SessionState::new(policy.clone())?,
        policy.bundle_identity()?,
    )
}

/// Re-open the latest file-backed generation by replaying it under the same
/// immutable policy supplied at initialization.
pub fn load_session_store(
    repository: &crate::FileSaveRepository,
    policy: &SessionPolicy,
) -> Result<(DurableEventStore<SessionState>, crate::CommittedSnapshot), Box<dyn Error>> {
    let bundle = policy.bundle_identity()?;
    let snapshot = repository.load_latest_json()?;
    let event_store = load_session_state(snapshot.json(), &bundle, policy)?;
    let durable = DurableEventStore::new(repository.clone(), event_store)?;
    Ok((durable, snapshot))
}
