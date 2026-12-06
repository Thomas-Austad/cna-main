//! Source-neutral validation and durable recording of one rooted formation.
//!
//! Callers supply opaque identities, exact expected membership/parentage, and
//! the aggregation policy allowed by their own rules or data. This module does
//! not infer formation membership or calculate a game's stacking rules.

use std::collections::{BTreeMap, BTreeSet};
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

pub const FORMATION_SNAPSHOT_EVENT: &str = "formation.snapshot";

/// Caller-supplied identity, side, location, and exact parentage expected for
/// one member. `current_parent_id` describes the rooted tree; it may differ
/// from the assigned parent when the caller's rules allow an attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationMemberExpectation {
    unit_id: RuntimeUnitId,
    assigned_parent_id: Option<RuntimeUnitId>,
    current_parent_id: Option<RuntimeUnitId>,
}

impl FormationMemberExpectation {
    pub fn new(
        unit_id: RuntimeUnitId,
        assigned_parent_id: Option<RuntimeUnitId>,
        current_parent_id: Option<RuntimeUnitId>,
    ) -> Self {
        Self {
            unit_id,
            assigned_parent_id,
            current_parent_id,
        }
    }

    pub fn unit_id(&self) -> &RuntimeUnitId {
        &self.unit_id
    }

    pub fn assigned_parent_id(&self) -> Option<&RuntimeUnitId> {
        self.assigned_parent_id.as_ref()
    }

    pub fn current_parent_id(&self) -> Option<&RuntimeUnitId> {
        self.current_parent_id.as_ref()
    }
}

/// The one counter and caller-authorized tally used for this formation.
/// The validator verifies the limit and root identity; it never calculates
/// `counted_value` from members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountedOnceAggregationPolicy {
    counter_unit_id: RuntimeUnitId,
    counted_value: u32,
    maximum_value: u32,
}

impl CountedOnceAggregationPolicy {
    pub fn new(counter_unit_id: RuntimeUnitId, counted_value: u32, maximum_value: u32) -> Self {
        Self {
            counter_unit_id,
            counted_value,
            maximum_value,
        }
    }

    pub fn counted_value(&self) -> u32 {
        self.counted_value
    }

    pub fn maximum_value(&self) -> u32 {
        self.maximum_value
    }

    pub fn counter_unit_id(&self) -> &RuntimeUnitId {
        &self.counter_unit_id
    }
}

/// Caller-defined contract for one formation snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationDefinition {
    root_unit_id: RuntimeUnitId,
    side_id: SideId,
    location_id: LocationNodeId,
    expected_members: Vec<FormationMemberExpectation>,
    aggregation: CountedOnceAggregationPolicy,
}

impl FormationDefinition {
    pub fn new(
        root_unit_id: RuntimeUnitId,
        side_id: SideId,
        location_id: LocationNodeId,
        expected_members: Vec<FormationMemberExpectation>,
        aggregation: CountedOnceAggregationPolicy,
    ) -> Self {
        Self {
            root_unit_id,
            side_id,
            location_id,
            expected_members,
            aggregation,
        }
    }

    pub fn root_unit_id(&self) -> &RuntimeUnitId {
        &self.root_unit_id
    }

    pub fn side_id(&self) -> &SideId {
        &self.side_id
    }

    pub fn location_id(&self) -> &LocationNodeId {
        &self.location_id
    }

    pub fn expected_members(&self) -> &[FormationMemberExpectation] {
        &self.expected_members
    }

    pub fn aggregation_policy(&self) -> &CountedOnceAggregationPolicy {
        &self.aggregation
    }
}

/// Caller-supplied current member state. IDs remain opaque to this module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationMemberState {
    unit_id: RuntimeUnitId,
    side_id: SideId,
    location_id: LocationNodeId,
    assigned_parent_id: Option<RuntimeUnitId>,
    current_parent_id: Option<RuntimeUnitId>,
}

impl FormationMemberState {
    pub fn new(
        unit_id: RuntimeUnitId,
        side_id: SideId,
        location_id: LocationNodeId,
        assigned_parent_id: Option<RuntimeUnitId>,
        current_parent_id: Option<RuntimeUnitId>,
    ) -> Self {
        Self {
            unit_id,
            side_id,
            location_id,
            assigned_parent_id,
            current_parent_id,
        }
    }

    pub fn unit_id(&self) -> &RuntimeUnitId {
        &self.unit_id
    }

    pub fn current_parent_id(&self) -> Option<&RuntimeUnitId> {
        self.current_parent_id.as_ref()
    }

    pub fn side_id(&self) -> &SideId {
        &self.side_id
    }

    pub fn location_id(&self) -> &LocationNodeId {
        &self.location_id
    }

    pub fn assigned_parent_id(&self) -> Option<&RuntimeUnitId> {
        self.assigned_parent_id.as_ref()
    }
}

/// A proposed complete formation snapshot. Structural validation occurs in
/// the event reducer so invalid commands cannot change state or be published.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationCommand {
    definition: FormationDefinition,
    members: Vec<FormationMemberState>,
}

impl FormationCommand {
    pub fn new(definition: FormationDefinition, members: Vec<FormationMemberState>) -> Self {
        Self {
            definition,
            members,
        }
    }

    pub fn definition(&self) -> &FormationDefinition {
        &self.definition
    }

    pub fn members(&self) -> &[FormationMemberState] {
        &self.members
    }
}

/// Canonically ordered, validated state for one formation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidatedFormation {
    definition: FormationDefinition,
    members: Vec<FormationMemberState>,
    on_map_counter_ids: Vec<RuntimeUnitId>,
    attached_only_unit_ids: Vec<RuntimeUnitId>,
}

impl ValidatedFormation {
    pub fn root_unit_id(&self) -> &RuntimeUnitId {
        &self.definition.root_unit_id
    }

    pub fn location_id(&self) -> &LocationNodeId {
        &self.definition.location_id
    }

    pub fn side_id(&self) -> &SideId {
        &self.definition.side_id
    }

    pub fn definition(&self) -> &FormationDefinition {
        &self.definition
    }

    pub fn members(&self) -> &[FormationMemberState] {
        &self.members
    }

    pub fn on_map_counter_ids(&self) -> &[RuntimeUnitId] {
        &self.on_map_counter_ids
    }

    pub fn attached_only_unit_ids(&self) -> &[RuntimeUnitId] {
        &self.attached_only_unit_ids
    }

    pub fn counted_value(&self) -> u32 {
        self.definition.aggregation.counted_value
    }

    pub fn maximum_value(&self) -> u32 {
        self.definition.aggregation.maximum_value
    }
}

/// Event-sourced collection of complete formation snapshots.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationSnapshotState {
    formations: BTreeMap<RuntimeUnitId, ValidatedFormation>,
}

impl FormationSnapshotState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn formations(&self) -> &BTreeMap<RuntimeUnitId, ValidatedFormation> {
        &self.formations
    }
}

/// Build the event used by callers that compose a formation snapshot with
/// other events in the runtime's existing transaction boundary.
pub fn build_formation_snapshot_event(
    command: FormationCommand,
) -> Result<GameEvent, EventLogError> {
    let command = canonicalize_command(command);
    let payload = serde_json::to_value(command)
        .map_err(|error| EventLogError::Serialization(error.to_string()))?;
    Ok(GameEvent::new(FORMATION_SNAPSHOT_EVENT, payload))
}

/// Apply a formation snapshot through the durable event store. The supplied
/// definition and aggregation policy are recorded in the event and rechecked
/// during both command application and save replay.
pub fn apply_formation_snapshot(
    store: &mut DurableEventStore<FormationSnapshotState>,
    request_id: impl Into<String>,
    expected_version: u64,
    command: FormationCommand,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let event = build_formation_snapshot_event(command).map_err(DurableCommandError::Event)?;
    store.transact(
        request_id,
        expected_version,
        vec![event],
        reduce_formation_snapshot_event,
        validate_formation_snapshot_state,
    )
}

/// Deterministic reducer. It validates exact membership and parentage before
/// replacing the root's prior snapshot in the candidate state.
pub fn reduce_formation_snapshot_event(
    state: &mut FormationSnapshotState,
    event: &LoggedEvent,
) -> Result<(), String> {
    if event.event_type != FORMATION_SNAPSHOT_EVENT {
        return Err("unsupported formation snapshot event type".to_owned());
    }
    let command: FormationCommand = serde_json::from_value(event.payload.clone())
        .map_err(|error| format!("invalid formation snapshot command: {error}"))?;
    let validated = validate_formation(&command)?;
    state
        .formations
        .insert(validated.root_unit_id().clone(), validated);
    Ok(())
}

/// Replay a formation-only stream using the same deterministic validator.
pub fn load_formation_snapshot_state(
    json: &str,
    expected_bundle: &BundleIdentity,
) -> Result<EventStore<FormationSnapshotState>, EventLogError> {
    EventStore::load_json(
        json,
        expected_bundle,
        &MigrationRegistry::new(),
        reduce_formation_snapshot_event,
        validate_formation_snapshot_state,
    )
}

/// Recheck stored snapshots as well as every event during save replay.
pub fn validate_formation_snapshot_state(state: &FormationSnapshotState) -> Result<(), String> {
    let mut seen_members = BTreeSet::new();
    for (root_id, snapshot) in &state.formations {
        if root_id != snapshot.root_unit_id() || validate_formation_snapshot(snapshot)? != *snapshot
        {
            return Err("formation snapshot state is inconsistent or non-canonical".to_owned());
        }
        for member in &snapshot.members {
            if !seen_members.insert(member.unit_id.clone()) {
                return Err(
                    "unit identity is counted in more than one formation snapshot".to_owned(),
                );
            }
        }
    }
    Ok(())
}

/// Validate one caller-defined formation without persistence. Membership,
/// parentage and aggregation are exactly the values supplied by the caller;
/// this function derives no game-rule facts.
pub fn validate_formation_command(
    command: &FormationCommand,
) -> Result<ValidatedFormation, String> {
    validate_formation(command)
}

fn validate_formation(command: &FormationCommand) -> Result<ValidatedFormation, String> {
    let definition = &command.definition;
    let policy = &definition.aggregation;
    if policy.counter_unit_id != definition.root_unit_id {
        return Err("counted-once counter must be the formation root".to_owned());
    }
    if policy.counted_value > policy.maximum_value {
        return Err("caller-supplied formation tally exceeds its permitted maximum".to_owned());
    }

    let mut expected = BTreeMap::new();
    for member in &definition.expected_members {
        if expected.insert(member.unit_id.clone(), member).is_some() {
            return Err("expected formation membership contains duplicate unit IDs".to_owned());
        }
    }
    if expected.is_empty() || !expected.contains_key(&definition.root_unit_id) {
        return Err("expected formation membership is empty or omits its root".to_owned());
    }

    let mut actual = BTreeMap::new();
    for member in &command.members {
        if actual.insert(member.unit_id.clone(), member).is_some() {
            return Err("formation snapshot contains duplicate unit IDs".to_owned());
        }
        if member.side_id != definition.side_id || member.location_id != definition.location_id {
            return Err("formation member has a conflicting side or location".to_owned());
        }
    }
    if actual.keys().ne(expected.keys()) {
        return Err("formation snapshot omits or adds expected members".to_owned());
    }

    for (unit_id, member) in &actual {
        let expectation = expected[unit_id];
        if member.assigned_parent_id != expectation.assigned_parent_id
            || member.current_parent_id != expectation.current_parent_id
        {
            return Err(format!(
                "formation member {unit_id:?} has conflicting parentage"
            ));
        }
    }
    let root = actual[&definition.root_unit_id];
    if root.assigned_parent_id.is_some() || root.current_parent_id.is_some() {
        return Err("formation root must have no assigned or current parent".to_owned());
    }

    let mut attached_only_unit_ids = Vec::new();
    for (unit_id, member) in &actual {
        if unit_id == &definition.root_unit_id {
            continue;
        }
        if member.assigned_parent_id != member.current_parent_id {
            attached_only_unit_ids.push(unit_id.clone());
        }
        let mut cursor = Some(unit_id.clone());
        let mut visited = BTreeSet::new();
        let mut reached_root = false;
        while let Some(current_id) = cursor {
            if !visited.insert(current_id.clone()) {
                return Err("formation current-parent tree contains a cycle".to_owned());
            }
            if current_id == definition.root_unit_id {
                reached_root = true;
                break;
            }
            let current = actual
                .get(&current_id)
                .ok_or_else(|| "formation current-parent reference is missing".to_owned())?;
            let parent_id = current
                .current_parent_id
                .as_ref()
                .ok_or_else(|| "non-root formation member is detached from the tree".to_owned())?;
            if !actual.contains_key(parent_id) {
                return Err("formation current-parent reference is outside the roster".to_owned());
            }
            cursor = Some(parent_id.clone());
        }
        if !reached_root {
            return Err("formation member does not reach the declared root".to_owned());
        }
    }

    let members = actual.values().map(|member| (*member).clone()).collect();
    let mut canonical_definition = definition.clone();
    canonical_definition
        .expected_members
        .sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    Ok(ValidatedFormation {
        definition: canonical_definition,
        members,
        on_map_counter_ids: vec![definition.root_unit_id.clone()],
        attached_only_unit_ids,
    })
}

fn canonicalize_command(mut command: FormationCommand) -> FormationCommand {
    command
        .definition
        .expected_members
        .sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    command
        .members
        .sort_by(|left, right| left.unit_id.cmp(&right.unit_id));
    command
}

fn validate_formation_snapshot(
    snapshot: &ValidatedFormation,
) -> Result<ValidatedFormation, String> {
    validate_formation(&FormationCommand::new(
        snapshot.definition.clone(),
        snapshot.members.clone(),
    ))
}

/// Exercise the compiled headless path with synthetic identities. No scenario
/// IDs, source data, game rules, or private values are used here.
pub(crate) fn run_headless_synthetic_self_test(
    root: &Path,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    let formation_root = root.join("formation-snapshot");
    fs::create_dir(&formation_root)?;
    let repository = FileSaveRepository::new(&formation_root)?;
    let initial = FormationSnapshotState::new();
    let initial_store = EventStore::new(initial, bundle.clone())?;
    repository.commit_json(0, &initial_store.save_json()?)?;
    let mut durable = DurableEventStore::new(repository.clone(), initial_store)?;

    let root_id = RuntimeUnitId::new("unit:synthetic:root")?;
    let child_id = RuntimeUnitId::new("unit:synthetic:child")?;
    let attached_id = RuntimeUnitId::new("unit:synthetic:attached")?;
    let assigned_elsewhere = RuntimeUnitId::new("unit:synthetic:assigned-elsewhere")?;
    let side = SideId::new("side:synthetic")?;
    let location = LocationNodeId::new("location:synthetic")?;
    let definition = FormationDefinition::new(
        root_id.clone(),
        side.clone(),
        location.clone(),
        vec![
            FormationMemberExpectation::new(root_id.clone(), None, None),
            FormationMemberExpectation::new(
                child_id.clone(),
                Some(root_id.clone()),
                Some(root_id.clone()),
            ),
            FormationMemberExpectation::new(
                attached_id.clone(),
                Some(assigned_elsewhere),
                Some(child_id.clone()),
            ),
        ],
        CountedOnceAggregationPolicy::new(root_id.clone(), 11, 29),
    );
    let members = vec![
        FormationMemberState::new(root_id.clone(), side.clone(), location.clone(), None, None),
        FormationMemberState::new(
            child_id.clone(),
            side.clone(),
            location.clone(),
            Some(root_id.clone()),
            Some(root_id.clone()),
        ),
        FormationMemberState::new(
            attached_id.clone(),
            side.clone(),
            location.clone(),
            Some(RuntimeUnitId::new("unit:synthetic:assigned-elsewhere")?),
            Some(child_id.clone()),
        ),
    ];
    let valid_command = FormationCommand::new(definition.clone(), members.clone());
    apply_formation_snapshot(&mut durable, "synthetic-formation-valid", 0, valid_command)?;
    let accepted_snapshot = repository.load_latest_json()?;
    let reopened = load_formation_snapshot_state(accepted_snapshot.json(), bundle)?;
    if reopened.state() != durable.store().state()
        || reopened.save_json()? != accepted_snapshot.json()
    {
        return Err("formation state did not reopen to its exact canonical save".into());
    }
    let accepted = reopened
        .state()
        .formations()
        .get(&root_id)
        .ok_or("synthetic formation was not recorded")?;
    if accepted.members().len() != 3
        || accepted.on_map_counter_ids() != [root_id.clone()]
        || accepted.attached_only_unit_ids() != [attached_id.clone()]
        || accepted.counted_value() != 11
        || accepted.maximum_value() != 29
    {
        return Err("synthetic formation output is not a stable counted-once snapshot".into());
    }

    let rejected_unchanged = |before_json: &str,
                              durable: &DurableEventStore<FormationSnapshotState>,
                              repo: &FileSaveRepository| {
        durable.store().version() == 1
            && durable.store().save_json().as_deref() == Ok(before_json)
            && repo
                .load_latest_json()
                .is_ok_and(|snapshot| snapshot.json() == before_json)
    };
    let before_json = accepted_snapshot.json().to_owned();
    let missing_member = FormationCommand::new(definition.clone(), members[..2].to_vec());
    let missing_result = apply_formation_snapshot(
        &mut durable,
        "synthetic-formation-missing-member",
        1,
        missing_member,
    );
    if !matches!(
        missing_result,
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ) || !rejected_unchanged(&before_json, &durable, &repository)
    {
        return Err("missing formation member changed state or durable save".into());
    }

    let mut conflicting_members = members;
    conflicting_members[2].current_parent_id = Some(root_id);
    let conflicting_parent = FormationCommand::new(definition, conflicting_members);
    let parent_result = apply_formation_snapshot(
        &mut durable,
        "synthetic-formation-conflicting-parent",
        1,
        conflicting_parent,
    );
    if !matches!(
        parent_result,
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ) || !rejected_unchanged(&before_json, &durable, &repository)
    {
        return Err("conflicting formation parent changed state or durable save".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> FormationCommand {
        let root = RuntimeUnitId::new("unit:test:root").unwrap();
        let child = RuntimeUnitId::new("unit:test:child").unwrap();
        let attached = RuntimeUnitId::new("unit:test:attached").unwrap();
        let assigned_elsewhere = RuntimeUnitId::new("unit:test:other").unwrap();
        let side = SideId::new("side:test").unwrap();
        let location = LocationNodeId::new("location:test").unwrap();
        FormationCommand::new(
            FormationDefinition::new(
                root.clone(),
                side.clone(),
                location.clone(),
                vec![
                    FormationMemberExpectation::new(root.clone(), None, None),
                    FormationMemberExpectation::new(
                        child.clone(),
                        Some(root.clone()),
                        Some(root.clone()),
                    ),
                    FormationMemberExpectation::new(
                        attached.clone(),
                        Some(assigned_elsewhere.clone()),
                        Some(child.clone()),
                    ),
                ],
                CountedOnceAggregationPolicy::new(root.clone(), 13, 31),
            ),
            vec![
                FormationMemberState::new(root, side.clone(), location.clone(), None, None),
                FormationMemberState::new(
                    child.clone(),
                    side.clone(),
                    location.clone(),
                    Some(RuntimeUnitId::new("unit:test:root").unwrap()),
                    Some(RuntimeUnitId::new("unit:test:root").unwrap()),
                ),
                FormationMemberState::new(
                    attached,
                    side,
                    location,
                    Some(assigned_elsewhere),
                    Some(child),
                ),
            ],
        )
    }

    #[test]
    fn validates_exact_tree_and_canonical_count_once_output() {
        let snapshot = validate_formation(&fixture()).unwrap();
        assert_eq!(snapshot.members.len(), 3);
        assert_eq!(snapshot.on_map_counter_ids.len(), 1);
        assert_eq!(
            snapshot.on_map_counter_ids[0],
            snapshot.definition.root_unit_id
        );
        assert_eq!(snapshot.attached_only_unit_ids.len(), 1);
        assert_eq!(snapshot.counted_value(), 13);
        assert_eq!(snapshot.maximum_value(), 31);
    }

    #[test]
    fn equivalent_input_order_produces_identical_canonical_state_and_event() {
        let command = fixture();
        let canonical = validate_formation(&command).unwrap();
        let mut reordered_definition = command.definition.clone();
        reordered_definition.expected_members.reverse();
        let mut reordered_members = command.members.clone();
        reordered_members.reverse();
        let reordered = FormationCommand::new(reordered_definition, reordered_members);
        assert_eq!(validate_formation(&reordered).unwrap(), canonical);
        assert_eq!(
            build_formation_snapshot_event(reordered).unwrap(),
            build_formation_snapshot_event(command).unwrap()
        );
    }

    #[test]
    fn rejects_missing_extra_and_duplicate_members() {
        let command = fixture();
        let missing =
            FormationCommand::new(command.definition.clone(), command.members[..2].to_vec());
        assert!(validate_formation(&missing).unwrap_err().contains("omits"));

        let mut extra = command.members.clone();
        extra.push(FormationMemberState::new(
            RuntimeUnitId::new("unit:test:extra").unwrap(),
            SideId::new("side:test").unwrap(),
            LocationNodeId::new("location:test").unwrap(),
            None,
            None,
        ));
        assert!(
            validate_formation(&FormationCommand::new(command.definition.clone(), extra))
                .unwrap_err()
                .contains("omits or adds")
        );

        let mut duplicate = command.members.clone();
        duplicate.push(command.members[1].clone());
        assert!(
            validate_formation(&FormationCommand::new(command.definition, duplicate))
                .unwrap_err()
                .contains("duplicate")
        );
    }

    #[test]
    fn rejects_parent_conflicts_cycles_and_dangling_parents() {
        let command = fixture();
        let mut wrong_parent = command.members.clone();
        wrong_parent[2].current_parent_id = Some(command.definition.root_unit_id.clone());
        assert!(
            validate_formation(&FormationCommand::new(
                command.definition.clone(),
                wrong_parent
            ))
            .unwrap_err()
            .contains("parentage")
        );

        let mut cyclic_definition = command.definition.clone();
        cyclic_definition.expected_members[1].current_parent_id =
            Some(RuntimeUnitId::new("unit:test:attached").unwrap());
        let mut cyclic_members = command.members.clone();
        cyclic_members[1].current_parent_id =
            Some(RuntimeUnitId::new("unit:test:attached").unwrap());
        assert!(
            validate_formation(&FormationCommand::new(cyclic_definition, cyclic_members))
                .unwrap_err()
                .contains("cycle")
        );

        let mut dangling_definition = command.definition.clone();
        dangling_definition.expected_members[2].current_parent_id =
            Some(RuntimeUnitId::new("unit:test:missing").unwrap());
        let mut dangling_members = command.members;
        dangling_members[2].current_parent_id =
            Some(RuntimeUnitId::new("unit:test:missing").unwrap());
        assert!(
            validate_formation(&FormationCommand::new(
                dangling_definition,
                dangling_members
            ))
            .unwrap_err()
            .contains("outside the roster")
        );
    }

    #[test]
    fn rejects_duplicate_expected_ids_wrong_location_and_invalid_policy() {
        let command = fixture();
        let mut duplicate_definition = command.definition.clone();
        duplicate_definition
            .expected_members
            .push(duplicate_definition.expected_members[1].clone());
        assert!(
            validate_formation(&FormationCommand::new(
                duplicate_definition,
                command.members.clone()
            ))
            .unwrap_err()
            .contains("duplicate")
        );

        let mut wrong_location = command.members.clone();
        wrong_location[1].location_id = LocationNodeId::new("location:other").unwrap();
        assert!(
            validate_formation(&FormationCommand::new(
                command.definition.clone(),
                wrong_location
            ))
            .unwrap_err()
            .contains("side or location")
        );

        let mut wrong_counter = command.definition.clone();
        wrong_counter.aggregation.counter_unit_id = RuntimeUnitId::new("unit:test:child").unwrap();
        assert!(
            validate_formation(&FormationCommand::new(
                wrong_counter,
                command.members.clone()
            ))
            .unwrap_err()
            .contains("counter must be the formation root")
        );

        let mut over_limit = command.definition;
        over_limit.aggregation.counted_value = 32;
        assert!(
            validate_formation(&FormationCommand::new(over_limit, command.members))
                .unwrap_err()
                .contains("maximum")
        );
    }

    #[test]
    fn state_rejects_a_member_counted_in_multiple_formation_trees() {
        let first = validate_formation(&fixture()).unwrap();
        let shared_child = first.members[1].unit_id.clone();
        let second_root = RuntimeUnitId::new("unit:test:second-root").unwrap();
        let side = SideId::new("side:test").unwrap();
        let location = LocationNodeId::new("location:test").unwrap();
        let second = validate_formation(&FormationCommand::new(
            FormationDefinition::new(
                second_root.clone(),
                side.clone(),
                location.clone(),
                vec![
                    FormationMemberExpectation::new(second_root.clone(), None, None),
                    FormationMemberExpectation::new(
                        shared_child.clone(),
                        Some(second_root.clone()),
                        Some(second_root.clone()),
                    ),
                ],
                CountedOnceAggregationPolicy::new(second_root.clone(), 8, 31),
            ),
            vec![
                FormationMemberState::new(
                    second_root.clone(),
                    side.clone(),
                    location.clone(),
                    None,
                    None,
                ),
                FormationMemberState::new(
                    shared_child,
                    side,
                    location,
                    Some(second_root.clone()),
                    Some(second_root.clone()),
                ),
            ],
        ))
        .unwrap();
        let state = FormationSnapshotState {
            formations: [(first.root_unit_id().clone(), first), (second_root, second)]
                .into_iter()
                .collect(),
        };
        assert!(
            validate_formation_snapshot_state(&state)
                .unwrap_err()
                .contains("more than one")
        );
    }
}
