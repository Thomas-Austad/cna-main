//! Generic phase-command persistence using caller-supplied opaque IDs.
//!
//! This module defines no phase sequence or game effect. A deterministic
//! caller-supplied machine decides which transitions are lawful; the reducer
//! applies only a transition that machine permits. The same machine identity
//! must be supplied when replaying a save.

use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize};

use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};

pub const PHASE_TRANSITION_EVENT: &str = "phase.transition";

/// An opaque, canonical identifier supplied by a phase machine's caller.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OpaquePhaseId(String);

impl OpaquePhaseId {
    pub fn new(value: impl Into<String>) -> Result<Self, EventLogError> {
        let value = value.into();
        validate_identifier(&value, "phase id").map_err(EventLogError::InvariantRejected)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A deterministic policy supplied by the engine or caller.
///
/// `identity` should identify the exact policy version used for replay.
/// Implementations must be deterministic and side-effect-free.
pub trait PhaseTransitionMachine {
    fn identity(&self) -> &str;
    fn contains_phase(&self, phase: &OpaquePhaseId) -> bool;
    fn allows_transition(&self, from: &OpaquePhaseId, to: &OpaquePhaseId) -> bool;
}

/// The single phase held by this runtime snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseState {
    machine_identity: String,
    current: OpaquePhaseId,
}

impl PhaseState {
    pub fn new<M: PhaseTransitionMachine + ?Sized>(
        machine: &M,
        current: OpaquePhaseId,
    ) -> Result<Self, EventLogError> {
        let state = Self {
            machine_identity: machine.identity().to_owned(),
            current,
        };
        validate_phase_state(&state, machine).map_err(EventLogError::InvariantRejected)?;
        Ok(state)
    }

    pub fn current(&self) -> &OpaquePhaseId {
        &self.current
    }

    pub fn machine_identity(&self) -> &str {
        &self.machine_identity
    }
}

/// A requested transition between opaque phase IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseCommand {
    from: OpaquePhaseId,
    to: OpaquePhaseId,
}

/// Build a phase event for composing with other commands in one event-store
/// transaction. Its transition is still validated by the injected machine.
pub fn build_phase_transition_event(command: PhaseCommand) -> Result<GameEvent, EventLogError> {
    let payload = serde_json::to_value(PhaseTransition {
        from: command.from,
        to: command.to,
    })
    .map_err(|error| EventLogError::Serialization(error.to_string()))?;
    Ok(GameEvent::new(PHASE_TRANSITION_EVENT, payload))
}

impl PhaseCommand {
    pub fn new(from: OpaquePhaseId, to: OpaquePhaseId) -> Self {
        Self { from, to }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PhaseTransition {
    from: OpaquePhaseId,
    to: OpaquePhaseId,
}

/// Validate and persist one phase transition through the existing durable
/// command coordinator. Rejected transitions leave memory and disk unchanged.
pub fn apply_phase_command<M: PhaseTransitionMachine + ?Sized>(
    store: &mut DurableEventStore<PhaseState>,
    machine: &M,
    request_id: impl Into<String>,
    expected_version: u64,
    command: PhaseCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let event = build_phase_transition_event(command).map_err(DurableCommandError::Event)?;

    store.transact(
        request_id,
        expected_version,
        vec![event],
        |state, event| reduce_phase_transition_event(state, event, machine),
        |state| validate_phase_state(state, machine),
    )
}

/// Load a phase save by replaying it through the same injected machine.
pub fn load_phase_state<M: PhaseTransitionMachine + ?Sized>(
    json: &str,
    expected_bundle: &BundleIdentity,
    machine: &M,
) -> Result<EventStore<PhaseState>, EventLogError> {
    EventStore::load_json(
        json,
        expected_bundle,
        &MigrationRegistry::new(),
        |state, event| reduce_phase_transition_event(state, event, machine),
        |state| validate_phase_state(state, machine),
    )
}

pub fn reduce_phase_transition_event<M: PhaseTransitionMachine + ?Sized>(
    state: &mut PhaseState,
    event: &LoggedEvent,
    machine: &M,
) -> Result<(), String> {
    if event.event_type != PHASE_TRANSITION_EVENT {
        return Err("unsupported phase event type".to_owned());
    }

    let transition: PhaseTransition = serde_json::from_value(event.payload.clone())
        .map_err(|error| format!("invalid phase transition payload: {error}"))?;
    validate_phase_state(state, machine)?;
    validate_identifier(transition.from.as_str(), "phase source")?;
    validate_identifier(transition.to.as_str(), "phase target")?;

    if transition.from != state.current {
        return Err("phase command source does not match the current phase".to_owned());
    }
    if !machine.contains_phase(&transition.to) {
        return Err("phase target is not present in the injected machine".to_owned());
    }
    if !machine.allows_transition(&transition.from, &transition.to) {
        return Err("injected machine rejected the phase transition".to_owned());
    }

    state.current = transition.to;
    Ok(())
}

fn validate_phase_state<M: PhaseTransitionMachine + ?Sized>(
    state: &PhaseState,
    machine: &M,
) -> Result<(), String> {
    validate_identifier(&state.machine_identity, "phase machine identity")?;
    if state.machine_identity != machine.identity() {
        return Err("phase state machine identity does not match the injected machine".to_owned());
    }
    validate_identifier(state.current.as_str(), "current phase")?;
    if !machine.contains_phase(&state.current) {
        return Err("current phase is not present in the injected machine".to_owned());
    }
    Ok(())
}

fn validate_identifier(value: &str, label: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.trim() != value {
        return Err(format!(
            "{label} must be non-empty and have no edge whitespace"
        ));
    }
    Ok(())
}
