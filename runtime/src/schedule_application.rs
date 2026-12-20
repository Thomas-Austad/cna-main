//! Source-neutral scheduled-effect boundary.
//!
//! This module binds a stable schedule identity to one validated turn/stage,
//! checks its target against the current entity map, and commits the effect
//! through the durable event store. Callers supply the catalog and rule effect;
//! this module does not read game data or choose game-specific values.

use std::collections::{BTreeMap, BTreeSet};

use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use cna_clock::{ClockError, TimePoint};
use serde::{Deserialize, Serialize};

use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};

const SCHEDULED_EFFECT_EVENT: &str = "schedule.effect";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchedulePosition {
    game_turn: u64,
    opstage: u64,
}

impl SchedulePosition {
    pub fn new(game_turn: u64, opstage: u64) -> Result<Self, ClockError> {
        TimePoint::new(game_turn, opstage)?;
        Ok(Self { game_turn, opstage })
    }

    pub const fn game_turn(self) -> u64 {
        self.game_turn
    }

    pub const fn opstage(self) -> u64 {
        self.opstage
    }

    fn to_time_point(self) -> Result<TimePoint, ClockError> {
        TimePoint::new(self.game_turn, self.opstage)
    }
}

/// A caller-defined event at an exact turn/stage and entity.
///
/// `delta` is deliberately a neutral synthetic effect slot. The game adapter
/// must provide its own source-backed effect and rules outside this module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduledEffect {
    schedule_id: String,
    due_at: SchedulePosition,
    entity_id: String,
    delta: i64,
}

impl ScheduledEffect {
    pub fn new(
        schedule_id: impl Into<String>,
        due_at: SchedulePosition,
        entity_id: impl Into<String>,
        delta: i64,
    ) -> Result<Self, EventLogError> {
        let schedule_id = schedule_id.into();
        let entity_id = entity_id.into();
        if schedule_id.trim().is_empty() || schedule_id.trim() != schedule_id {
            return Err(EventLogError::InvalidRequestId);
        }
        if entity_id.trim().is_empty() || entity_id.trim() != entity_id {
            return Err(EventLogError::InvariantRejected(
                "scheduled effect entity id must be non-empty and canonical".to_owned(),
            ));
        }
        due_at
            .to_time_point()
            .map_err(|error| EventLogError::InvalidSave(error.to_string()))?;
        Ok(Self {
            schedule_id,
            due_at,
            entity_id,
            delta,
        })
    }

    /// Build a durable receipt-only event with no entity delta.
    ///
    /// The event still uses the canonical schedule ID and exact due position,
    /// so a repeat after reload is recognized as the same transaction. A
    /// caller must establish the source-backed reason for a no-op before
    /// constructing it.
    pub fn no_op(
        schedule_id: impl Into<String>,
        due_at: SchedulePosition,
        entity_id: impl Into<String>,
    ) -> Result<Self, EventLogError> {
        Self::new(schedule_id, due_at, entity_id, 0)
    }

    pub fn schedule_id(&self) -> &str {
        &self.schedule_id
    }

    pub const fn due_at(&self) -> SchedulePosition {
        self.due_at
    }

    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub const fn delta(&self) -> i64 {
        self.delta
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduledState {
    current: SchedulePosition,
    entities: BTreeMap<String, i64>,
    applied_schedule_ids: BTreeSet<String>,
}

impl ScheduledState {
    pub fn new(
        current: SchedulePosition,
        entities: BTreeMap<String, i64>,
    ) -> Result<Self, EventLogError> {
        let state = Self {
            current,
            entities,
            applied_schedule_ids: BTreeSet::new(),
        };
        validate_scheduled_state(&state).map_err(EventLogError::InvariantRejected)?;
        Ok(state)
    }

    pub const fn current(&self) -> SchedulePosition {
        self.current
    }

    pub fn entity_value(&self, entity_id: &str) -> Option<i64> {
        self.entities.get(entity_id).copied()
    }

    pub fn was_applied(&self, schedule_id: &str) -> bool {
        self.applied_schedule_ids.contains(schedule_id)
    }
}

/// Apply one scheduled event at the exact current position.
///
/// The stable schedule ID is also the durable request ID. Re-delivery with the
/// same payload is idempotent across save/reload; reusing the ID for a different
/// payload fails as a request conflict.
pub fn apply_scheduled_effect(
    store: &mut DurableEventStore<ScheduledState>,
    effect: &ScheduledEffect,
    expected_version: u64,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let payload = serde_json::to_value(effect).map_err(|error| {
        DurableCommandError::Event(EventLogError::Serialization(error.to_string()))
    })?;
    store.transact(
        format!("schedule:{}", effect.schedule_id),
        expected_version,
        vec![GameEvent::new(SCHEDULED_EFFECT_EVENT, payload)],
        reduce_scheduled_effect,
        validate_scheduled_state,
    )
}

/// Load and replay a scheduled-effect save with the same reducer and checks.
pub fn load_scheduled_state(
    json: &str,
    expected_bundle: &BundleIdentity,
) -> Result<EventStore<ScheduledState>, EventLogError> {
    EventStore::load_json(
        json,
        expected_bundle,
        &MigrationRegistry::new(),
        reduce_scheduled_effect,
        validate_scheduled_state,
    )
}

fn reduce_scheduled_effect(state: &mut ScheduledState, event: &LoggedEvent) -> Result<(), String> {
    if event.event_type != SCHEDULED_EFFECT_EVENT {
        return Err("unsupported scheduled-effect event type".to_owned());
    }
    let effect: ScheduledEffect = serde_json::from_value(event.payload.clone())
        .map_err(|_| "invalid scheduled-effect payload".to_owned())?;
    if effect.schedule_id.trim().is_empty() || effect.schedule_id.trim() != effect.schedule_id {
        return Err("scheduled-effect identity is invalid".to_owned());
    }
    if state.applied_schedule_ids.contains(&effect.schedule_id) {
        return Err("scheduled effect was already applied".to_owned());
    }
    let current = state
        .current
        .to_time_point()
        .map_err(|error| error.to_string())?;
    let due_at = effect
        .due_at
        .to_time_point()
        .map_err(|error| error.to_string())?;
    if due_at != current {
        return Err("scheduled effect is not due at the current turn and stage".to_owned());
    }
    if effect.entity_id.trim().is_empty() || effect.entity_id.trim() != effect.entity_id {
        return Err("scheduled effect entity id is invalid".to_owned());
    }
    let value = state
        .entities
        .get_mut(&effect.entity_id)
        .ok_or_else(|| "scheduled effect references an unknown entity".to_owned())?;
    *value = value
        .checked_add(effect.delta)
        .ok_or_else(|| "scheduled effect overflows the entity value".to_owned())?;
    state.applied_schedule_ids.insert(effect.schedule_id);
    Ok(())
}

fn validate_scheduled_state(state: &ScheduledState) -> Result<(), String> {
    state
        .current
        .to_time_point()
        .map_err(|error| error.to_string())?;
    if state
        .entities
        .keys()
        .any(|id| id.trim().is_empty() || id.trim() != id)
    {
        return Err("scheduled state contains an invalid entity ID".to_owned());
    }
    if state
        .applied_schedule_ids
        .iter()
        .any(|id| id.trim().is_empty() || id.trim() != id)
    {
        return Err("scheduled state contains an invalid applied-event ID".to_owned());
    }
    Ok(())
}
