//! Generic cumulative placement validation over the durable event stream.
//!
//! The caller supplies opaque IDs, each item's contribution, a shared scope,
//! and the scope limit. This module does not choose destinations or derive
//! contributions or limits from game rules.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use cna_clock::entities::{LocationNodeId, RuntimeUnitId, SideId};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize};

use crate::{
    DurableCommandError, DurableEventStore, DurableTransactionReceipt, FileSaveRepository,
};

pub const CUMULATIVE_PLACEMENT_EVENT: &str = "placement.cumulative";

/// Caller-defined identity for a set of placements that share one limit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlacementScopeId(String);

impl PlacementScopeId {
    pub fn new(value: impl Into<String>) -> Result<Self, String> {
        let value = value.into();
        validate_identifier(&value, "placement scope ID")?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One caller-authorized contribution to a shared placement scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementContribution {
    unit_id: RuntimeUnitId,
    side_id: SideId,
    location_id: LocationNodeId,
    scope_id: PlacementScopeId,
    contribution: u32,
    maximum: u32,
}

impl PlacementContribution {
    pub fn new(
        unit_id: RuntimeUnitId,
        side_id: SideId,
        location_id: LocationNodeId,
        scope_id: PlacementScopeId,
        contribution: u32,
        maximum: u32,
    ) -> Result<Self, String> {
        let placement = Self {
            unit_id,
            side_id,
            location_id,
            scope_id,
            contribution,
            maximum,
        };
        validate_contribution(&placement)?;
        Ok(placement)
    }

    pub fn unit_id(&self) -> &RuntimeUnitId {
        &self.unit_id
    }

    pub fn side_id(&self) -> &SideId {
        &self.side_id
    }

    pub fn location_id(&self) -> &LocationNodeId {
        &self.location_id
    }

    pub fn scope_id(&self) -> &PlacementScopeId {
        &self.scope_id
    }

    pub const fn contribution(&self) -> u32 {
        self.contribution
    }

    pub const fn maximum(&self) -> u32 {
        self.maximum
    }
}

/// Event-sourced placements keyed by globally unique runtime unit identity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulativePlacementState {
    placements: BTreeMap<RuntimeUnitId, PlacementContribution>,
}

impl CumulativePlacementState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn placements(&self) -> &BTreeMap<RuntimeUnitId, PlacementContribution> {
        &self.placements
    }

    /// Sum the caller-supplied contributions for a validated scope.
    pub fn scope_total(&self, scope_id: &PlacementScopeId) -> Option<u32> {
        let mut found = false;
        let mut total = 0_u32;
        for placement in self
            .placements
            .values()
            .filter(|placement| &placement.scope_id == scope_id)
        {
            found = true;
            total = total.checked_add(placement.contribution)?;
        }
        found.then_some(total)
    }
}

/// Record one placement atomically through the existing durable transaction.
pub fn apply_placement(
    store: &mut DurableEventStore<CumulativePlacementState>,
    request_id: impl Into<String>,
    expected_version: u64,
    placement: PlacementContribution,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let payload = serde_json::to_value(placement).map_err(|error| {
        DurableCommandError::Event(EventLogError::Serialization(error.to_string()))
    })?;
    store.transact(
        request_id,
        expected_version,
        vec![GameEvent::new(CUMULATIVE_PLACEMENT_EVENT, payload)],
        reduce_cumulative_placement_event,
        validate_cumulative_placement_state,
    )
}

/// Replay-safe reducer; invalid or duplicate placements cannot be committed.
pub fn reduce_cumulative_placement_event(
    state: &mut CumulativePlacementState,
    event: &LoggedEvent,
) -> Result<(), String> {
    if event.event_type != CUMULATIVE_PLACEMENT_EVENT {
        return Err("unsupported cumulative placement event type".to_owned());
    }
    let placement: PlacementContribution = serde_json::from_value(event.payload.clone())
        .map_err(|error| format!("invalid cumulative placement: {error}"))?;
    validate_contribution(&placement)?;

    if state.placements.contains_key(&placement.unit_id) {
        return Err("runtime unit already has a recorded placement".to_owned());
    }

    let mut scope_total = 0_u32;
    for existing in state
        .placements
        .values()
        .filter(|existing| existing.scope_id == placement.scope_id)
    {
        if existing.location_id != placement.location_id
            || existing.side_id != placement.side_id
            || existing.maximum != placement.maximum
        {
            return Err("shared placement scope has inconsistent destination or limit".to_owned());
        }
        scope_total = scope_total
            .checked_add(existing.contribution)
            .ok_or_else(|| "shared placement contribution overflowed".to_owned())?;
    }
    let new_total = scope_total
        .checked_add(placement.contribution)
        .ok_or_else(|| "shared placement contribution overflowed".to_owned())?;
    if new_total > placement.maximum {
        return Err("cumulative placement exceeds the caller-supplied limit".to_owned());
    }

    state
        .placements
        .insert(placement.unit_id.clone(), placement);
    Ok(())
}

/// Revalidate all saved placements and recompute each shared total.
pub fn validate_cumulative_placement_state(state: &CumulativePlacementState) -> Result<(), String> {
    let mut scopes: BTreeMap<&PlacementScopeId, (&LocationNodeId, &SideId, u32, u32)> =
        BTreeMap::new();
    for (unit_id, placement) in &state.placements {
        validate_contribution(placement)?;
        if unit_id != &placement.unit_id {
            return Err("placement map key conflicts with its runtime unit ID".to_owned());
        }
        match scopes.get_mut(&placement.scope_id) {
            Some((location, side, total, maximum)) => {
                if *location != &placement.location_id
                    || *side != &placement.side_id
                    || *maximum != placement.maximum
                {
                    return Err(
                        "shared placement scope has inconsistent destination or limit".to_owned(),
                    );
                }
                *total = (*total)
                    .checked_add(placement.contribution)
                    .ok_or_else(|| "shared placement contribution overflowed".to_owned())?;
                if *total > *maximum {
                    return Err("cumulative placement exceeds the caller-supplied limit".to_owned());
                }
            }
            None => {
                scopes.insert(
                    &placement.scope_id,
                    (
                        &placement.location_id,
                        &placement.side_id,
                        placement.contribution,
                        placement.maximum,
                    ),
                );
            }
        }
    }
    Ok(())
}

/// Load and replay a placement-only stream.
pub fn load_cumulative_placement_state(
    json: &str,
    expected_bundle: &BundleIdentity,
) -> Result<EventStore<CumulativePlacementState>, EventLogError> {
    EventStore::load_json(
        json,
        expected_bundle,
        &MigrationRegistry::new(),
        reduce_cumulative_placement_event,
        validate_cumulative_placement_state,
    )
}

fn validate_contribution(placement: &PlacementContribution) -> Result<(), String> {
    validate_identifier(placement.scope_id.as_str(), "placement scope ID")?;
    if placement.maximum == 0 {
        return Err("placement scope limit must be positive".to_owned());
    }
    if placement.contribution > placement.maximum {
        return Err("single placement exceeds the caller-supplied limit".to_owned());
    }
    Ok(())
}

fn validate_identifier(value: &str, label: &'static str) -> Result<(), String> {
    if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        return Err(format!(
            "{label} must be non-empty, trimmed, and contain no controls"
        ));
    }
    Ok(())
}

/// Exercise the compiled durable path with only synthetic identities and limits.
pub(crate) fn run_headless_synthetic_self_test(
    root: &Path,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    let placement_root = root.join("cumulative-placement");
    fs::create_dir(&placement_root)?;
    let repository = FileSaveRepository::new(&placement_root)?;
    let initial_store = EventStore::new(CumulativePlacementState::new(), bundle.clone())?;
    repository.commit_json(0, &initial_store.save_json()?)?;
    let mut durable = DurableEventStore::new(repository.clone(), initial_store)?;

    let scope = PlacementScopeId::new("scope:synthetic:shared-destination")?;
    let destination = LocationNodeId::new("location:synthetic:shared")?;
    let side = SideId::new("side:synthetic")?;
    let make = |id: &str, contribution| -> Result<_, Box<dyn Error>> {
        Ok(PlacementContribution::new(
            RuntimeUnitId::new(id.to_owned())?,
            side.clone(),
            destination.clone(),
            scope.clone(),
            contribution,
            6,
        )
        .map_err(std::io::Error::other)?)
    };
    apply_placement(
        &mut durable,
        "synthetic-placement-one",
        0,
        make("unit:synthetic:one", 2)?,
    )?;
    apply_placement(
        &mut durable,
        "synthetic-placement-two",
        1,
        make("unit:synthetic:two", 3)?,
    )?;

    let accepted = repository.load_latest_json()?;
    let reopened = load_cumulative_placement_state(accepted.json(), bundle)?;
    if reopened.state() != durable.store().state()
        || reopened.save_json()? != accepted.json()
        || reopened.state().scope_total(&scope) != Some(5)
        || reopened.state().placements().len() != 2
    {
        return Err("synthetic cumulative placements did not reopen identically".into());
    }

    let before_json = accepted.json().to_owned();
    let before_state = durable.store().state().clone();
    let before_generation_count = || -> Result<usize, std::io::Error> {
        Ok(fs::read_dir(&placement_root)?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("save-"))
            .count())
    };
    let generations = before_generation_count()?;
    let overflow = apply_placement(
        &mut durable,
        "synthetic-placement-overflow",
        2,
        make("unit:synthetic:three", 2)?,
    );
    if !matches!(
        overflow,
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ) || durable.store().version() != 2
        || durable.store().state() != &before_state
        || repository.load_latest_json()?.json() != before_json
        || before_generation_count()? != generations
    {
        return Err("cumulative overflow changed authoritative or durable placement state".into());
    }

    let duplicate = apply_placement(
        &mut durable,
        "synthetic-placement-duplicate-unit",
        2,
        make("unit:synthetic:two", 1)?,
    );
    if !matches!(
        duplicate,
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ) || durable.store().version() != 2
        || durable.store().state() != &before_state
        || repository.load_latest_json()?.json() != before_json
        || before_generation_count()? != generations
    {
        return Err("duplicate placement changed authoritative or durable state".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recomputes_shared_totals_and_rejects_duplicate_id() {
        let scope = PlacementScopeId::new("scope:test").unwrap();
        let side = SideId::new("side:test").unwrap();
        let location = LocationNodeId::new("location:test").unwrap();
        let first = PlacementContribution::new(
            RuntimeUnitId::new("unit:test:first").unwrap(),
            side.clone(),
            location.clone(),
            scope.clone(),
            2,
            5,
        )
        .unwrap();
        let second = PlacementContribution::new(
            RuntimeUnitId::new("unit:test:second").unwrap(),
            side,
            location,
            scope,
            3,
            5,
        )
        .unwrap();
        let mut state = CumulativePlacementState::new();
        let first_event = LoggedEvent {
            sequence: 1,
            event_type: CUMULATIVE_PLACEMENT_EVENT.to_owned(),
            payload: serde_json::to_value(first).unwrap(),
        };
        reduce_cumulative_placement_event(&mut state, &first_event).unwrap();
        let second_event = LoggedEvent {
            sequence: 2,
            event_type: CUMULATIVE_PLACEMENT_EVENT.to_owned(),
            payload: serde_json::to_value(second).unwrap(),
        };
        reduce_cumulative_placement_event(&mut state, &second_event).unwrap();
        assert_eq!(
            state.scope_total(&PlacementScopeId::new("scope:test").unwrap()),
            Some(5)
        );
    }
}
