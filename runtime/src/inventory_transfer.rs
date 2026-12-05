//! Generic, policy-injected inventory transfers over the durable event stream.
//!
//! This module defines no game resources, locations, capacity rules, or player
//! permissions. Callers provide opaque identifiers and deterministic policy.

use std::collections::BTreeSet;

use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde::{Deserialize, Serialize};

use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};

pub const INVENTORY_TRANSFER_EVENT: &str = "inventory.transfer";

macro_rules! opaque_id {
    ($name:ident, $label:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, String> {
                let value = value.into();
                validate_identifier(&value, $label)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

opaque_id!(OpaqueActorId, "actor id");
opaque_id!(OpaqueInventoryId, "inventory id");
opaque_id!(OpaqueResourceId, "resource id");

/// One positive quantity moved between distinct caller-defined inventories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryTransferLine {
    source: OpaqueInventoryId,
    destination: OpaqueInventoryId,
    resource: OpaqueResourceId,
    quantity: u64,
}

impl InventoryTransferLine {
    pub fn new(
        source: OpaqueInventoryId,
        destination: OpaqueInventoryId,
        resource: OpaqueResourceId,
        quantity: u64,
    ) -> Result<Self, String> {
        let line = Self {
            source,
            destination,
            resource,
            quantity,
        };
        validate_line(&line)?;
        Ok(line)
    }
}

/// A player- or system-issued batch. All lines publish as one event transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryTransferCommand {
    actor: OpaqueActorId,
    lines: Vec<InventoryTransferLine>,
}

impl InventoryTransferCommand {
    pub fn new(actor: OpaqueActorId, lines: Vec<InventoryTransferLine>) -> Result<Self, String> {
        let command = Self { actor, lines };
        validate_command(&command)?;
        Ok(command)
    }
}

/// Caller-defined authorization, balances, and destination capacity.
///
/// The identity must change when policy semantics change so replay can reject
/// a save made under a different policy. Balance lookups return `None` for an
/// unknown inventory/resource pair; callers must explicitly represent zero.
pub trait InventoryTransferPolicy<S> {
    fn identity(&self) -> &str;

    fn authorize(
        &self,
        state: &S,
        actor: &OpaqueActorId,
        source: &OpaqueInventoryId,
        destination: &OpaqueInventoryId,
    ) -> Result<(), String>;

    fn balance(
        &self,
        state: &S,
        inventory: &OpaqueInventoryId,
        resource: &OpaqueResourceId,
    ) -> Option<u64>;

    fn destination_capacity(
        &self,
        state: &S,
        destination: &OpaqueInventoryId,
        resource: &OpaqueResourceId,
    ) -> Option<u64>;

    fn set_balance(
        &self,
        state: &mut S,
        inventory: &OpaqueInventoryId,
        resource: &OpaqueResourceId,
        balance: u64,
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct InventoryTransferEvent {
    policy_identity: String,
    command: InventoryTransferCommand,
}

/// Apply a validated inventory transfer through the runtime's durable command
/// coordinator. Caller invariants run before publication as part of the same
/// event-store transaction.
pub fn apply_inventory_transfer<S, P, Check>(
    store: &mut DurableEventStore<S>,
    policy: &P,
    request_id: impl Into<String>,
    expected_version: u64,
    command: InventoryTransferCommand,
    check: Check,
) -> Result<DurableTransactionReceipt, DurableCommandError>
where
    S: Clone + Serialize,
    P: InventoryTransferPolicy<S>,
    Check: FnMut(&S) -> Result<(), String>,
{
    let event = build_inventory_transfer_event(policy, command)
        .map_err(|message| DurableCommandError::Event(EventLogError::InvariantRejected(message)))?;
    store.transact(
        request_id,
        expected_version,
        vec![event],
        |state, logged| reduce_inventory_transfer_event(state, logged, policy),
        check,
    )
}

/// Deterministic reducer for callers composing this event with other runtime
/// event types. A rejected batch leaves `state` unchanged, including when a
/// later line in the batch fails.
pub fn reduce_inventory_transfer_event<S, P>(
    state: &mut S,
    event: &LoggedEvent,
    policy: &P,
) -> Result<(), String>
where
    S: Clone,
    P: InventoryTransferPolicy<S>,
{
    if event.event_type != INVENTORY_TRANSFER_EVENT {
        return Err("unsupported inventory transfer event type".to_owned());
    }
    validate_identifier(policy.identity(), "transfer policy identity")?;
    let decoded: InventoryTransferEvent = serde_json::from_value(event.payload.clone())
        .map_err(|error| format!("invalid inventory transfer payload: {error}"))?;
    validate_identifier(&decoded.policy_identity, "transfer policy identity")?;
    if decoded.policy_identity != policy.identity() {
        return Err("inventory transfer policy identity does not match the event".to_owned());
    }
    validate_command(&decoded.command)?;

    let mut candidate = state.clone();
    let mut seen = BTreeSet::new();
    for line in &decoded.command.lines {
        let key = (
            line.source.clone(),
            line.destination.clone(),
            line.resource.clone(),
        );
        if !seen.insert(key) {
            return Err("inventory transfer contains a duplicate line".to_owned());
        }

        policy.authorize(
            &candidate,
            &decoded.command.actor,
            &line.source,
            &line.destination,
        )?;
        let source_balance = policy
            .balance(&candidate, &line.source, &line.resource)
            .ok_or_else(|| "source inventory/resource pair is unknown".to_owned())?;
        let destination_balance = policy
            .balance(&candidate, &line.destination, &line.resource)
            .ok_or_else(|| "destination inventory/resource pair is unknown".to_owned())?;
        let capacity = policy
            .destination_capacity(&candidate, &line.destination, &line.resource)
            .ok_or_else(|| "destination capacity is unknown".to_owned())?;
        let next_source = source_balance
            .checked_sub(line.quantity)
            .ok_or_else(|| "source inventory has insufficient balance".to_owned())?;
        let next_destination = destination_balance
            .checked_add(line.quantity)
            .ok_or_else(|| "destination balance overflow".to_owned())?;
        if next_destination > capacity {
            return Err("transfer exceeds destination capacity".to_owned());
        }

        policy.set_balance(&mut candidate, &line.source, &line.resource, next_source)?;
        policy.set_balance(
            &mut candidate,
            &line.destination,
            &line.resource,
            next_destination,
        )?;
        if policy.balance(&candidate, &line.source, &line.resource) != Some(next_source)
            || policy.balance(&candidate, &line.destination, &line.resource)
                != Some(next_destination)
        {
            return Err("inventory policy did not store the requested balances".to_owned());
        }
    }
    *state = candidate;
    Ok(())
}

/// Build an inventory event for composing with other commands in one event-
/// store transaction. The policy identity is embedded for deterministic replay.
pub fn build_inventory_transfer_event<S, P>(
    policy: &P,
    command: InventoryTransferCommand,
) -> Result<GameEvent, String>
where
    P: InventoryTransferPolicy<S>,
{
    validate_identifier(policy.identity(), "transfer policy identity")?;
    validate_command(&command)?;
    let payload = serde_json::to_value(InventoryTransferEvent {
        policy_identity: policy.identity().to_owned(),
        command,
    })
    .map_err(|error| format!("could not encode inventory transfer: {error}"))?;
    Ok(GameEvent::new(INVENTORY_TRANSFER_EVENT, payload))
}

fn validate_command(command: &InventoryTransferCommand) -> Result<(), String> {
    validate_identifier(command.actor.as_str(), "actor id")?;
    if command.lines.is_empty() {
        return Err("inventory transfer must contain at least one line".to_owned());
    }
    for line in &command.lines {
        validate_line(line)?;
    }
    Ok(())
}

fn validate_line(line: &InventoryTransferLine) -> Result<(), String> {
    validate_identifier(line.source.as_str(), "source inventory id")?;
    validate_identifier(line.destination.as_str(), "destination inventory id")?;
    validate_identifier(line.resource.as_str(), "resource id")?;
    if line.source == line.destination {
        return Err("source and destination inventories must differ".to_owned());
    }
    if line.quantity == 0 {
        return Err("inventory transfer quantity must be positive".to_owned());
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

pub(crate) fn run_headless_self_test(
    root: &std::path::Path,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeMap;
    use std::fs;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct TestState {
        balances: BTreeMap<OpaqueInventoryId, BTreeMap<OpaqueResourceId, u64>>,
        capacities: BTreeMap<OpaqueInventoryId, BTreeMap<OpaqueResourceId, u64>>,
    }

    #[derive(Debug, Clone)]
    struct TestPolicy {
        identity: String,
        allowed_actor: OpaqueActorId,
        source: OpaqueInventoryId,
        destination: OpaqueInventoryId,
    }

    impl InventoryTransferPolicy<TestState> for TestPolicy {
        fn identity(&self) -> &str {
            &self.identity
        }

        fn authorize(
            &self,
            _state: &TestState,
            actor: &OpaqueActorId,
            source: &OpaqueInventoryId,
            destination: &OpaqueInventoryId,
        ) -> Result<(), String> {
            if actor == &self.allowed_actor
                && source == &self.source
                && destination == &self.destination
            {
                Ok(())
            } else {
                Err("test policy denied transfer".to_owned())
            }
        }

        fn balance(
            &self,
            state: &TestState,
            inventory: &OpaqueInventoryId,
            resource: &OpaqueResourceId,
        ) -> Option<u64> {
            state
                .balances
                .get(inventory)
                .and_then(|balances| balances.get(resource))
                .copied()
        }

        fn destination_capacity(
            &self,
            state: &TestState,
            destination: &OpaqueInventoryId,
            resource: &OpaqueResourceId,
        ) -> Option<u64> {
            state
                .capacities
                .get(destination)
                .and_then(|capacities| capacities.get(resource))
                .copied()
        }

        fn set_balance(
            &self,
            state: &mut TestState,
            inventory: &OpaqueInventoryId,
            resource: &OpaqueResourceId,
            balance: u64,
        ) -> Result<(), String> {
            let entry = state
                .balances
                .get_mut(inventory)
                .and_then(|balances| balances.get_mut(resource))
                .ok_or_else(|| "test balance key is missing".to_owned())?;
            *entry = balance;
            Ok(())
        }
    }

    fn id<T>(value: &str, build: impl FnOnce(String) -> Result<T, String>) -> T {
        build(value.to_owned()).expect("synthetic identifier is valid")
    }

    let root = root.join("inventory-transfer");
    fs::create_dir(&root)?;
    let actor = id("actor:synthetic", OpaqueActorId::new);
    let source = id("inventory:source", OpaqueInventoryId::new);
    let destination = id("inventory:destination", OpaqueInventoryId::new);
    let resource = id("resource:token", OpaqueResourceId::new);
    let state = TestState {
        balances: [
            (
                source.clone(),
                [(resource.clone(), 9)].into_iter().collect(),
            ),
            (
                destination.clone(),
                [(resource.clone(), 1)].into_iter().collect(),
            ),
        ]
        .into_iter()
        .collect(),
        capacities: [(
            destination.clone(),
            [(resource.clone(), 4)].into_iter().collect(),
        )]
        .into_iter()
        .collect(),
    };
    let policy = TestPolicy {
        identity: "policy:synthetic-transfer-v1".to_owned(),
        allowed_actor: actor.clone(),
        source: source.clone(),
        destination: destination.clone(),
    };
    let repository = crate::FileSaveRepository::new(&root)?;
    let mut durable =
        crate::DurableEventStore::new(repository.clone(), EventStore::new(state, bundle.clone())?)?;
    let command = || {
        InventoryTransferCommand::new(
            actor.clone(),
            vec![InventoryTransferLine::new(
                source.clone(),
                destination.clone(),
                resource.clone(),
                3,
            )?],
        )
    };
    let valid = command()?;
    let result = apply_inventory_transfer(
        &mut durable,
        &policy,
        "synthetic-transfer-1",
        0,
        valid.clone(),
        |_| Ok(()),
    )?;
    if !matches!(result.publication, crate::CommandPublication::Published(_))
        || durable.store().version() != 1
        || policy.balance(durable.store().state(), &source, &resource) != Some(6)
        || policy.balance(durable.store().state(), &destination, &resource) != Some(4)
    {
        return Err("synthetic inventory transfer did not publish expected balances".into());
    }
    let total_after = policy
        .balance(durable.store().state(), &source, &resource)
        .unwrap()
        + policy
            .balance(durable.store().state(), &destination, &resource)
            .unwrap();
    if total_after != 10 {
        return Err("synthetic inventory transfer did not conserve the resource total".into());
    }

    let committed_before_rejections = repository.load_latest_json()?;
    let generations_before = fs::read_dir(&root)?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("save-"))
        .count();
    let over_capacity = InventoryTransferCommand::new(
        actor.clone(),
        vec![InventoryTransferLine::new(
            source.clone(),
            destination.clone(),
            resource.clone(),
            1,
        )?],
    )?;
    let failed = apply_inventory_transfer(
        &mut durable,
        &policy,
        "synthetic-transfer-over-capacity",
        1,
        over_capacity,
        |_| Ok(()),
    );
    if failed.is_ok() || durable.store().version() != 1 {
        return Err("over-capacity transfer was not rejected atomically".into());
    }
    let committed_after_rejection = repository.load_latest_json()?;
    let generations_after = fs::read_dir(&root)?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("save-"))
        .count();
    if committed_after_rejection.json() != committed_before_rejections.json()
        || generations_after != generations_before
    {
        return Err("rejected transfer published a save generation".into());
    }

    let duplicate = apply_inventory_transfer(
        &mut durable,
        &policy,
        "synthetic-transfer-1",
        0,
        valid,
        |_| Ok(()),
    )?;
    if !duplicate.receipt.duplicate || generations_after != generations_before {
        return Err("duplicate transfer was not idempotent".into());
    }

    let replayed = EventStore::<TestState>::load_json(
        committed_after_rejection.json(),
        bundle,
        &MigrationRegistry::new(),
        |state, event| reduce_inventory_transfer_event(state, event, &policy),
        |_| Ok(()),
    )?;
    if replayed.state() != durable.store().state()
        || replayed.transactions() != durable.store().transactions()
        || replayed.save_json()? != committed_after_rejection.json()
    {
        return Err("synthetic inventory transfer did not replay to exact balances".into());
    }

    let changed_policy = TestPolicy {
        identity: "policy:synthetic-transfer-v2".to_owned(),
        ..policy
    };
    if !matches!(
        EventStore::<TestState>::load_json(
            committed_after_rejection.json(),
            bundle,
            &MigrationRegistry::new(),
            |state, event| reduce_inventory_transfer_event(state, event, &changed_policy),
            |_| Ok(()),
        ),
        Err(EventLogError::InvalidSave(_))
    ) {
        return Err("replay accepted a different transfer policy identity".into());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct SyntheticState {
        balances: BTreeMap<OpaqueInventoryId, BTreeMap<OpaqueResourceId, u64>>,
        capacities: BTreeMap<OpaqueInventoryId, BTreeMap<OpaqueResourceId, u64>>,
    }

    #[derive(Debug, Clone)]
    struct SyntheticPolicy {
        identity: String,
        grants: BTreeSet<(OpaqueActorId, OpaqueInventoryId, OpaqueInventoryId)>,
    }

    impl InventoryTransferPolicy<SyntheticState> for SyntheticPolicy {
        fn identity(&self) -> &str {
            &self.identity
        }

        fn authorize(
            &self,
            _state: &SyntheticState,
            actor: &OpaqueActorId,
            source: &OpaqueInventoryId,
            destination: &OpaqueInventoryId,
        ) -> Result<(), String> {
            if self
                .grants
                .contains(&(actor.clone(), source.clone(), destination.clone()))
            {
                Ok(())
            } else {
                Err("synthetic policy denied transfer".to_owned())
            }
        }

        fn balance(
            &self,
            state: &SyntheticState,
            inventory: &OpaqueInventoryId,
            resource: &OpaqueResourceId,
        ) -> Option<u64> {
            state
                .balances
                .get(inventory)
                .and_then(|balances| balances.get(resource))
                .copied()
        }

        fn destination_capacity(
            &self,
            state: &SyntheticState,
            destination: &OpaqueInventoryId,
            resource: &OpaqueResourceId,
        ) -> Option<u64> {
            state
                .capacities
                .get(destination)
                .and_then(|capacities| capacities.get(resource))
                .copied()
        }

        fn set_balance(
            &self,
            state: &mut SyntheticState,
            inventory: &OpaqueInventoryId,
            resource: &OpaqueResourceId,
            balance: u64,
        ) -> Result<(), String> {
            let entry = state
                .balances
                .get_mut(inventory)
                .and_then(|balances| balances.get_mut(resource))
                .ok_or_else(|| "synthetic balance key is missing".to_owned())?;
            *entry = balance;
            Ok(())
        }
    }

    fn id<T>(value: &str, build: impl FnOnce(String) -> Result<T, String>) -> T {
        build(value.to_owned()).expect("synthetic identifier is valid")
    }

    #[test]
    fn rejected_late_line_does_not_mutate_state() {
        let actor = id("actor:one", OpaqueActorId::new);
        let a = id("inventory:a", OpaqueInventoryId::new);
        let b = id("inventory:b", OpaqueInventoryId::new);
        let c = id("inventory:c", OpaqueInventoryId::new);
        let resource = id("resource:one", OpaqueResourceId::new);
        let policy = SyntheticPolicy {
            identity: "policy:test-v1".to_owned(),
            grants: [(actor.clone(), a.clone(), b.clone())]
                .into_iter()
                .collect(),
        };
        let mut state = SyntheticState {
            balances: [
                (a.clone(), [(resource.clone(), 8)].into_iter().collect()),
                (b.clone(), [(resource.clone(), 0)].into_iter().collect()),
                (c.clone(), [(resource.clone(), 0)].into_iter().collect()),
            ]
            .into_iter()
            .collect(),
            capacities: [
                (b.clone(), [(resource.clone(), 8)].into_iter().collect()),
                (c.clone(), [(resource.clone(), 8)].into_iter().collect()),
            ]
            .into_iter()
            .collect(),
        };
        let before = state.clone();
        let command = InventoryTransferCommand::new(
            actor,
            vec![
                InventoryTransferLine::new(a.clone(), b, resource.clone(), 3).unwrap(),
                InventoryTransferLine::new(a, c, resource, 2).unwrap(),
            ],
        )
        .unwrap();
        let event = LoggedEvent {
            sequence: 1,
            event_type: INVENTORY_TRANSFER_EVENT.to_owned(),
            payload: serde_json::to_value(InventoryTransferEvent {
                policy_identity: policy.identity.clone(),
                command,
            })
            .unwrap(),
        };
        assert!(reduce_inventory_transfer_event(&mut state, &event, &policy).is_err());
        assert_eq!(state, before);
    }
}
