//! File-backed save boundary outside the deterministic engine.
//!
//! Saves are immutable generations. A complete generation is published by
//! renaming a fully synced staging directory to a previously unused name.
//! Incomplete staging directories are ignored by readers; earlier generations
//! remain available after an interrupted write.

pub mod abstract_fuel;
pub mod cumulative_placement;
pub mod foot_movement;
pub mod formation_validation;
pub mod inventory_transfer;
pub mod map_geometry;
pub mod motorisation_planning;
pub mod naval_supply_planning;
mod opening_conditional_defense;
pub mod opening_stacking;
pub mod opening_supply;
pub mod opening_supply_trace;
pub mod phase_command;
pub mod schedule_application;
pub mod session_handoff;
pub mod source_scheduled_arrival;
pub mod source_setup_contract;
pub mod stage_arrival;
pub mod stage_cursor;
pub mod stage_joint_c;
pub mod stage_organisation;
pub mod stage_weather;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter};
#[cfg(unix)]
use std::fs::File;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::inventory_transfer::InventoryTransferPolicy;
use crate::phase_command::PhaseTransitionMachine;
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, LoggedEvent, MigrationRegistry, TransactionReceipt,
    canonical_state_hash,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

static NEXT_STAGING_ID: AtomicU64 = AtomicU64::new(0);

const SNAPSHOT_TEMP: &str = "snapshot.pending";
const SNAPSHOT_FILE: &str = "snapshot.json";
const COMMIT_TEMP: &str = "commit.pending";
const COMMIT_FILE: &str = "COMMITTED";
const COMMIT_FORMAT_VERSION: u32 = 1;

#[derive(Debug)]
pub enum SaveStoreError {
    Io {
        operation: &'static str,
        source: io::Error,
    },
    InvalidSnapshot(&'static str),
    NoCommittedSnapshot,
    AmbiguousLatestVersion(u64),
    CorruptCommittedSnapshot(&'static str),
}

impl Display for SaveStoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { operation, .. } => {
                write!(formatter, "save storage failed while {operation}")
            }
            Self::InvalidSnapshot(reason) => write!(formatter, "invalid save snapshot: {reason}"),
            Self::NoCommittedSnapshot => write!(formatter, "no committed save snapshot exists"),
            Self::AmbiguousLatestVersion(version) => {
                write!(
                    formatter,
                    "multiple committed snapshots have version {version}"
                )
            }
            Self::CorruptCommittedSnapshot(reason) => {
                write!(formatter, "committed save snapshot is corrupt: {reason}")
            }
        }
    }
}

impl Error for SaveStoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedSnapshot {
    version: u64,
    digest: String,
    json: String,
    directory: PathBuf,
}

impl CommittedSnapshot {
    pub const fn version(&self) -> u64 {
        self.version
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn json(&self) -> &str {
        &self.json
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }
}

/// What the save directory reported after its publication commit point.
/// `NotObserved` is used for a generation found on disk, where this process
/// cannot know how its parent directory was synced when it was first written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectorySyncStatus {
    Synced,
    Unsupported,
    Failed(String),
    NotObserved,
}

/// Result of publishing a fully staged save generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveCommit {
    snapshot: CommittedSnapshot,
    directory_sync: DirectorySyncStatus,
    post_publish_failure: Option<String>,
}

impl SaveCommit {
    pub fn snapshot(&self) -> &CommittedSnapshot {
        &self.snapshot
    }

    pub fn directory_sync(&self) -> &DirectorySyncStatus {
        &self.directory_sync
    }

    /// A failure observed after the generation was already published.
    /// Callers must treat the snapshot as committed even when this is set.
    pub fn post_publish_failure(&self) -> Option<&str> {
        self.post_publish_failure.as_deref()
    }
}

#[derive(Debug)]
pub enum DurableCommandError {
    Event(EventLogError),
    Storage(SaveStoreError),
    StaleSaveVersion { memory: u64, disk: u64 },
    MissingSaveVersion { memory: u64 },
    DivergentSaveVersion { version: u64 },
}

impl Display for DurableCommandError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Event(error) => Display::fmt(error, formatter),
            Self::Storage(error) => Display::fmt(error, formatter),
            Self::StaleSaveVersion { memory, disk } => write!(
                formatter,
                "stale in-memory save version {memory}; disk has version {disk}"
            ),
            Self::MissingSaveVersion { memory } => write!(
                formatter,
                "in-memory save version {memory} has no committed disk generation"
            ),
            Self::DivergentSaveVersion { version } => write!(
                formatter,
                "in-memory and disk snapshots differ at version {version}"
            ),
        }
    }
}

impl Error for DurableCommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Event(error) => Some(error),
            Self::Storage(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPublication {
    Duplicate,
    Published(SaveCommit),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurableTransactionReceipt {
    pub receipt: TransactionReceipt,
    pub publication: CommandPublication,
}

struct PublicationCheckpoints<Before, After> {
    before_publish: Before,
    after_publish: After,
}

/// A single-writer command boundary that publishes a candidate save before it
/// replaces authoritative in-memory state. The successful rename of the
/// staged generation to its unique `save-*` name is the commit point.
#[derive(Debug, Clone)]
pub struct DurableEventStore<S> {
    repository: FileSaveRepository,
    store: EventStore<S>,
}

impl<S> DurableEventStore<S>
where
    S: Clone + serde::Serialize,
{
    pub fn new(
        repository: FileSaveRepository,
        store: EventStore<S>,
    ) -> Result<Self, DurableCommandError> {
        let durable = Self { repository, store };
        durable.ensure_disk_matches_memory()?;
        Ok(durable)
    }

    pub fn store(&self) -> &EventStore<S> {
        &self.store
    }

    pub fn transact<Apply, Check>(
        &mut self,
        request_id: impl Into<String>,
        expected_version: u64,
        events: Vec<cna_clock::event_log::GameEvent>,
        apply: Apply,
        check: Check,
    ) -> Result<DurableTransactionReceipt, DurableCommandError>
    where
        Apply: FnMut(&mut S, &cna_clock::event_log::LoggedEvent) -> Result<(), String>,
        Check: FnMut(&S) -> Result<(), String>,
    {
        self.transact_with_checkpoints(
            request_id,
            expected_version,
            events,
            apply,
            check,
            PublicationCheckpoints {
                before_publish: || Ok(()),
                after_publish: || Ok(()),
            },
        )
    }

    fn transact_with_checkpoints<Apply, Check, Before, After>(
        &mut self,
        request_id: impl Into<String>,
        expected_version: u64,
        events: Vec<cna_clock::event_log::GameEvent>,
        apply: Apply,
        check: Check,
        checkpoints: PublicationCheckpoints<Before, After>,
    ) -> Result<DurableTransactionReceipt, DurableCommandError>
    where
        Apply: FnMut(&mut S, &cna_clock::event_log::LoggedEvent) -> Result<(), String>,
        Check: FnMut(&S) -> Result<(), String>,
        Before: FnOnce() -> io::Result<()>,
        After: FnOnce() -> io::Result<()>,
    {
        self.ensure_disk_matches_memory()?;

        // EventStore itself stages a transaction atomically. Cloning here
        // extends that guarantee across the filesystem publication boundary.
        let mut candidate = self.store.clone();
        let receipt = candidate
            .transact(request_id, expected_version, events, apply, check)
            .map_err(DurableCommandError::Event)?;
        if receipt.duplicate {
            return Ok(DurableTransactionReceipt {
                receipt,
                publication: CommandPublication::Duplicate,
            });
        }

        let json = candidate.save_json().map_err(DurableCommandError::Event)?;
        let published = self
            .repository
            .commit_json_with_checkpoints(
                candidate.version(),
                &json,
                checkpoints.before_publish,
                checkpoints.after_publish,
            )
            .map_err(DurableCommandError::Storage)?;

        // Rename succeeded, so publication has committed even if directory
        // metadata sync or a later checkpoint reported a problem.
        self.store = candidate;
        Ok(DurableTransactionReceipt {
            receipt,
            publication: CommandPublication::Published(published),
        })
    }

    fn ensure_disk_matches_memory(&self) -> Result<(), DurableCommandError> {
        match self.repository.load_latest_json() {
            Ok(snapshot) => {
                if snapshot.version() != self.store.version() {
                    return Err(DurableCommandError::StaleSaveVersion {
                        memory: self.store.version(),
                        disk: snapshot.version(),
                    });
                }
                let memory_json = self.store.save_json().map_err(DurableCommandError::Event)?;
                if memory_json != snapshot.json() {
                    return Err(DurableCommandError::DivergentSaveVersion {
                        version: self.store.version(),
                    });
                }
                Ok(())
            }
            Err(SaveStoreError::NoCommittedSnapshot) if self.store.version() == 0 => Ok(()),
            Err(SaveStoreError::NoCommittedSnapshot) => {
                Err(DurableCommandError::MissingSaveVersion {
                    memory: self.store.version(),
                })
            }
            Err(error) => Err(DurableCommandError::Storage(error)),
        }
    }
}

#[derive(Debug)]
struct SyntheticPhaseMachine {
    identity: String,
    phases: std::collections::BTreeSet<phase_command::OpaquePhaseId>,
    transitions:
        std::collections::BTreeSet<(phase_command::OpaquePhaseId, phase_command::OpaquePhaseId)>,
}

impl SyntheticPhaseMachine {
    fn new(
        identity: impl Into<String>,
        phases: impl IntoIterator<Item = phase_command::OpaquePhaseId>,
        transitions: impl IntoIterator<
            Item = (phase_command::OpaquePhaseId, phase_command::OpaquePhaseId),
        >,
    ) -> Self {
        Self {
            identity: identity.into(),
            phases: phases.into_iter().collect(),
            transitions: transitions.into_iter().collect(),
        }
    }
}

impl phase_command::PhaseTransitionMachine for SyntheticPhaseMachine {
    fn identity(&self) -> &str {
        &self.identity
    }

    fn contains_phase(&self, phase: &phase_command::OpaquePhaseId) -> bool {
        self.phases.contains(phase)
    }

    fn allows_transition(
        &self,
        from: &phase_command::OpaquePhaseId,
        to: &phase_command::OpaquePhaseId,
    ) -> bool {
        self.transitions.contains(&(from.clone(), to.clone()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CrossSystemSnapshot {
    phase: phase_command::PhaseState,
    balances: BTreeMap<
        inventory_transfer::OpaqueInventoryId,
        BTreeMap<inventory_transfer::OpaqueResourceId, u64>,
    >,
    capacities: BTreeMap<
        inventory_transfer::OpaqueInventoryId,
        BTreeMap<inventory_transfer::OpaqueResourceId, u64>,
    >,
}

struct CrossSystemTransferPolicy {
    identity: String,
    actor: inventory_transfer::OpaqueActorId,
    source: inventory_transfer::OpaqueInventoryId,
    destination: inventory_transfer::OpaqueInventoryId,
}

impl inventory_transfer::InventoryTransferPolicy<CrossSystemSnapshot>
    for CrossSystemTransferPolicy
{
    fn identity(&self) -> &str {
        &self.identity
    }

    fn authorize(
        &self,
        _state: &CrossSystemSnapshot,
        actor: &inventory_transfer::OpaqueActorId,
        source: &inventory_transfer::OpaqueInventoryId,
        destination: &inventory_transfer::OpaqueInventoryId,
    ) -> Result<(), String> {
        if actor == &self.actor && source == &self.source && destination == &self.destination {
            Ok(())
        } else {
            Err("synthetic cross-system policy denied transfer".to_owned())
        }
    }

    fn balance(
        &self,
        state: &CrossSystemSnapshot,
        inventory: &inventory_transfer::OpaqueInventoryId,
        resource: &inventory_transfer::OpaqueResourceId,
    ) -> Option<u64> {
        state
            .balances
            .get(inventory)
            .and_then(|items| items.get(resource))
            .copied()
    }

    fn destination_capacity(
        &self,
        state: &CrossSystemSnapshot,
        destination: &inventory_transfer::OpaqueInventoryId,
        resource: &inventory_transfer::OpaqueResourceId,
    ) -> Option<u64> {
        state
            .capacities
            .get(destination)
            .and_then(|items| items.get(resource))
            .copied()
    }

    fn set_balance(
        &self,
        state: &mut CrossSystemSnapshot,
        inventory: &inventory_transfer::OpaqueInventoryId,
        resource: &inventory_transfer::OpaqueResourceId,
        balance: u64,
    ) -> Result<(), String> {
        let entry = state
            .balances
            .get_mut(inventory)
            .and_then(|items| items.get_mut(resource))
            .ok_or_else(|| "synthetic cross-system balance is missing".to_owned())?;
        *entry = balance;
        Ok(())
    }
}

fn reduce_cross_system_event(
    state: &mut CrossSystemSnapshot,
    event: &LoggedEvent,
    policy: &CrossSystemTransferPolicy,
    machine: &SyntheticPhaseMachine,
) -> Result<(), String> {
    match event.event_type.as_str() {
        inventory_transfer::INVENTORY_TRANSFER_EVENT => {
            inventory_transfer::reduce_inventory_transfer_event(state, event, policy)
        }
        phase_command::PHASE_TRANSITION_EVENT => {
            phase_command::reduce_phase_transition_event(&mut state.phase, event, machine)
        }
        _ => Err("unsupported synthetic cross-system event type".to_owned()),
    }
}

fn validate_cross_system_snapshot(
    state: &CrossSystemSnapshot,
    policy: &CrossSystemTransferPolicy,
    machine: &SyntheticPhaseMachine,
) -> Result<(), String> {
    if state.phase.machine_identity() != machine.identity()
        || !machine.contains_phase(state.phase.current())
    {
        return Err("synthetic cross-system phase identity is invalid".to_owned());
    }
    let resource = inventory_transfer::OpaqueResourceId::new("resource:token".to_owned())?;
    let source = inventory_transfer::InventoryTransferPolicy::balance(
        policy,
        state,
        &policy.source,
        &resource,
    )
    .ok_or_else(|| "synthetic cross-system source is missing".to_owned())?;
    let destination = inventory_transfer::InventoryTransferPolicy::balance(
        policy,
        state,
        &policy.destination,
        &resource,
    )
    .ok_or_else(|| "synthetic cross-system destination is missing".to_owned())?;
    let capacity = inventory_transfer::InventoryTransferPolicy::destination_capacity(
        policy,
        state,
        &policy.destination,
        &resource,
    )
    .ok_or_else(|| "synthetic cross-system capacity is missing".to_owned())?;
    if source + destination != 10 || destination > capacity {
        return Err("synthetic cross-system resource invariant failed".to_owned());
    }
    Ok(())
}

/// Exercise the real file-backed command boundary with synthetic clock and
/// phase events.
/// This is the headless executable's deterministic self-test entrypoint; it
/// deliberately injects process-level failures around the publication rename.
pub fn run_headless_transaction_self_test(root: &Path) -> Result<(), Box<dyn Error>> {
    use cna_clock::TimePoint;
    use cna_clock::clock_state::{
        TurnClockSnapshot, advance_clock_event, reduce_clock_event, validate_clock_state,
    };
    use cna_clock::event_log::{BundleIdentity, EventStore, GameEvent, MigrationRegistry};
    use serde_json::json;

    fn require(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
        if condition {
            Ok(())
        } else {
            Err(message.into())
        }
    }

    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))?;
    let initial = TurnClockSnapshot::new(
        "scenario:headless-synthetic",
        TimePoint::new(1, 1)?,
        TimePoint::new(2, 3)?,
        Some(TimePoint::new(1, 1)?),
    )?;
    let repository = FileSaveRepository::new(root)?;
    let mut durable = DurableEventStore::new(
        repository.clone(),
        EventStore::new(initial.clone(), bundle.clone())?,
    )?;

    let first = durable.transact(
        "headless-advance-1",
        0,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
    )?;
    require(
        matches!(first.publication, CommandPublication::Published(_))
            && durable.store().version() == 1,
        "first command was not published",
    )?;

    let before = repository.load_latest_json()?;
    let failed_before_publish = durable.transact_with_checkpoints(
        "headless-advance-2",
        1,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
        PublicationCheckpoints {
            before_publish: || {
                Err(io::Error::other(
                    "synthetic interruption before publication",
                ))
            },
            after_publish: || Ok(()),
        },
    );
    require(
        matches!(
            failed_before_publish,
            Err(DurableCommandError::Storage(SaveStoreError::Io { .. }))
        ) && durable.store().version() == 1,
        "pre-publication failure advanced authoritative state",
    )?;
    let preserved = repository.load_latest_json()?;
    let preserved_replay = EventStore::<TurnClockSnapshot>::load_json(
        preserved.json(),
        &bundle,
        &MigrationRegistry::new(),
        reduce_clock_event,
        validate_clock_state,
    )?;
    require(
        preserved.version() == before.version()
            && preserved_replay.state() == durable.store().state(),
        "pre-publication failure damaged the prior committed save",
    )?;

    let retried = durable.transact(
        "headless-advance-2",
        1,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
    )?;
    require(
        matches!(retried.publication, CommandPublication::Published(_))
            && durable.store().version() == 2,
        "retry after pre-publication failure did not commit",
    )?;

    let generation_count = || -> Result<usize, io::Error> {
        Ok(fs::read_dir(root)?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("save-"))
            .count())
    };
    let generations_before_duplicate = generation_count()?;
    let duplicate = durable.transact(
        "headless-advance-2",
        1,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
    )?;
    require(
        duplicate.receipt.duplicate
            && duplicate.publication == CommandPublication::Duplicate
            && generation_count()? == generations_before_duplicate,
        "duplicate request wrote a new save generation",
    )?;

    let conflicting_duplicate = durable.transact(
        "headless-advance-2",
        2,
        vec![GameEvent::new("clock.advance", json!({"different": true}))],
        reduce_clock_event,
        validate_clock_state,
    );
    require(
        matches!(
            conflicting_duplicate,
            Err(DurableCommandError::Event(
                EventLogError::RequestIdConflict(_)
            ))
        ) && durable.store().version() == 2
            && generation_count()? == generations_before_duplicate,
        "conflicting duplicate request changed authoritative or durable state",
    )?;

    let rejected = durable.transact(
        "headless-rejected-command",
        2,
        vec![GameEvent::new("clock.advance", json!({"invalid": true}))],
        reduce_clock_event,
        validate_clock_state,
    );
    require(
        matches!(
            rejected,
            Err(DurableCommandError::Event(
                EventLogError::ReducerRejected { .. }
            ))
        ) && durable.store().version() == 2
            && generation_count()? == generations_before_duplicate,
        "rejected command changed authoritative or durable state",
    )?;

    let post_publish = durable.transact_with_checkpoints(
        "headless-advance-3",
        2,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
        PublicationCheckpoints {
            before_publish: || Ok(()),
            after_publish: || Err(io::Error::other("synthetic interruption after publication")),
        },
    )?;
    let CommandPublication::Published(commit) = post_publish.publication else {
        return Err("new command was unexpectedly treated as a duplicate".into());
    };
    require(
        commit.post_publish_failure().is_some() && durable.store().version() == 3,
        "post-publication failure was reported as an uncommitted command",
    )?;

    let committed = repository.load_latest_json()?;
    let recovered = EventStore::<TurnClockSnapshot>::load_json(
        committed.json(),
        &bundle,
        &MigrationRegistry::new(),
        reduce_clock_event,
        validate_clock_state,
    )?;
    require(
        committed.version() == 3
            && recovered.state() == durable.store().state()
            && recovered.transactions() == durable.store().transactions(),
        "published command did not reload and replay to authoritative state",
    )?;

    let stale_expected_version = durable.transact(
        "headless-stale-expected-version",
        2,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
    );
    require(
        matches!(
            stale_expected_version,
            Err(DurableCommandError::Event(EventLogError::VersionConflict {
                expected: 2,
                actual: 3
            }))
        ) && durable.store().version() == 3,
        "stale command version was not rejected without mutation",
    )?;

    let stale_root = root.join("stale-writer");
    fs::create_dir(&stale_root)?;
    let stale_repository = FileSaveRepository::new(&stale_root)?;
    let mut stale_writer = DurableEventStore::new(
        stale_repository.clone(),
        EventStore::new(initial.clone(), bundle.clone())?,
    )?;
    let mut external = EventStore::new(initial, bundle.clone())?;
    for index in 0..2 {
        external.transact(
            format!("external-advance-{index}"),
            external.version(),
            vec![advance_clock_event()],
            reduce_clock_event,
            validate_clock_state,
        )?;
    }
    let external_json = external.save_json()?;
    stale_repository.commit_json(external.version(), &external_json)?;
    let stale_result = stale_writer.transact(
        "stale-writer-command",
        0,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
    );
    require(
        matches!(
            stale_result,
            Err(DurableCommandError::StaleSaveVersion { memory: 0, disk: 2 })
        ) && stale_writer.store().version() == 0,
        "stale in-memory writer was not rejected without mutation",
    )?;

    run_headless_phase_command_check(root, &bundle)?;
    inventory_transfer::run_headless_self_test(root, &bundle)?;
    cumulative_placement::run_headless_synthetic_self_test(root, &bundle)?;
    run_headless_cross_system_transaction_check(root, &bundle)?;
    formation_validation::run_headless_synthetic_self_test(root, &bundle)?;

    Ok(())
}

fn run_headless_cross_system_transaction_check(
    root: &Path,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    use inventory_transfer::{
        InventoryTransferCommand, InventoryTransferLine, OpaqueActorId, OpaqueInventoryId,
        OpaqueResourceId, build_inventory_transfer_event,
    };
    use phase_command::{OpaquePhaseId, PhaseCommand, PhaseState, build_phase_transition_event};

    fn require(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
        if condition {
            Ok(())
        } else {
            Err(message.into())
        }
    }

    let phase_start = OpaquePhaseId::new("synthetic.transaction.start")?;
    let phase_middle = OpaquePhaseId::new("synthetic.transaction.middle")?;
    let phase_end = OpaquePhaseId::new("synthetic.transaction.end")?;
    let machine = SyntheticPhaseMachine::new(
        "synthetic.transaction-machine.v1",
        [phase_start.clone(), phase_middle.clone(), phase_end.clone()],
        [
            (phase_start.clone(), phase_middle.clone()),
            (phase_middle.clone(), phase_end.clone()),
        ],
    );
    let actor = OpaqueActorId::new("actor:synthetic".to_owned())?;
    let source = OpaqueInventoryId::new("inventory:source".to_owned())?;
    let destination = OpaqueInventoryId::new("inventory:destination".to_owned())?;
    let resource = OpaqueResourceId::new("resource:token".to_owned())?;
    let policy = CrossSystemTransferPolicy {
        identity: "synthetic.transaction-transfer-policy.v1".to_owned(),
        actor: actor.clone(),
        source: source.clone(),
        destination: destination.clone(),
    };

    let root = root.join("cross-system-transaction");
    fs::create_dir(&root)?;
    let repository = FileSaveRepository::new(&root)?;
    let initial = CrossSystemSnapshot {
        phase: PhaseState::new(&machine, phase_start.clone())?,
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
            [(resource.clone(), 10)].into_iter().collect(),
        )]
        .into_iter()
        .collect(),
    };
    validate_cross_system_snapshot(&initial, &policy, &machine)
        .map_err(EventLogError::InvariantRejected)?;
    let mut durable = DurableEventStore::new(
        repository.clone(),
        EventStore::new(initial, bundle.clone())?,
    )?;

    let events = |quantity: u64, from: OpaquePhaseId, to: OpaquePhaseId| {
        let line = InventoryTransferLine::new(
            source.clone(),
            destination.clone(),
            resource.clone(),
            quantity,
        )
        .map_err(EventLogError::InvariantRejected)?;
        let command = InventoryTransferCommand::new(actor.clone(), vec![line])
            .map_err(EventLogError::InvariantRejected)?;
        let transfer = build_inventory_transfer_event(&policy, command)
            .map_err(EventLogError::InvariantRejected)?;
        let phase = build_phase_transition_event(PhaseCommand::new(from, to))?;
        Ok::<_, EventLogError>(vec![transfer, phase])
    };
    let first_events = events(3, phase_start.clone(), phase_middle.clone())?;
    let first = durable.transact(
        "cross-system-first",
        0,
        first_events.clone(),
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
    )?;
    require(
        matches!(first.publication, CommandPublication::Published(_))
            && first.receipt.version == 1
            && durable.store().next_event_sequence() == 3
            && durable.store().transactions()[0]
                .events
                .iter()
                .map(|event| event.event_type.as_str())
                .eq([
                    inventory_transfer::INVENTORY_TRANSFER_EVENT,
                    phase_command::PHASE_TRANSITION_EVENT,
                ])
            && durable.store().state().phase.current() == &phase_middle
            && policy.balance(durable.store().state(), &source, &resource) == Some(6)
            && policy.balance(durable.store().state(), &destination, &resource) == Some(4),
        "combined transaction did not persist the expected resource and phase state",
    )?;

    let generation_entries = || -> Result<Vec<String>, io::Error> {
        let mut entries = fs::read_dir(&root)?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("save-"))
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        entries.sort_unstable();
        Ok(entries)
    };
    let state_before_failure = durable.store().state().clone();
    let transactions_before_failure = durable.store().transactions().to_vec();
    let version_before_failure = durable.store().version();
    let sequence_before_failure = durable.store().next_event_sequence();
    let save_before_failure = repository.load_latest_json()?.json().to_owned();
    let generations_before_failure = generation_entries()?;
    let second_events = events(2, phase_middle.clone(), phase_end.clone())?;
    let interrupted = durable.transact_with_checkpoints(
        "cross-system-second",
        version_before_failure,
        second_events.clone(),
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
        PublicationCheckpoints {
            before_publish: || Err(io::Error::other("synthetic pre-publication interruption")),
            after_publish: || Ok(()),
        },
    );
    require(
        matches!(
            interrupted,
            Err(DurableCommandError::Storage(SaveStoreError::Io { .. }))
        ) && durable.store().state() == &state_before_failure
            && durable.store().transactions() == transactions_before_failure
            && durable.store().version() == version_before_failure
            && durable.store().next_event_sequence() == sequence_before_failure
            && durable.store().save_json()? == save_before_failure
            && repository.load_latest_json()?.json() == save_before_failure
            && generation_entries()? == generations_before_failure,
        "pre-publication interruption partially changed resource or phase state",
    )?;

    let retried = durable.transact(
        "cross-system-second",
        version_before_failure,
        second_events,
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
    )?;
    require(
        matches!(retried.publication, CommandPublication::Published(_))
            && durable.store().version() == 2
            && durable.store().state().phase.current() == &phase_end
            && policy.balance(durable.store().state(), &source, &resource) == Some(4)
            && policy.balance(durable.store().state(), &destination, &resource) == Some(6),
        "retry did not atomically deduct resources and advance the phase",
    )?;

    let state_before_rejection = durable.store().state().clone();
    let transactions_before_rejection = durable.store().transactions().to_vec();
    let save_before_rejection = repository.load_latest_json()?.json().to_owned();
    let generations_before_rejection = generation_entries()?;
    let invalid_phase_events = events(1, phase_end.clone(), phase_start.clone())?;
    let rejected = durable.transact(
        "cross-system-invalid-phase",
        2,
        invalid_phase_events,
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
    );
    require(
        matches!(
            rejected,
            Err(DurableCommandError::Event(
                EventLogError::ReducerRejected { .. }
            ))
        ) && durable.store().state() == &state_before_rejection
            && durable.store().transactions() == transactions_before_rejection
            && durable.store().version() == 2
            && durable.store().next_event_sequence() == 5
            && repository.load_latest_json()?.json() == save_before_rejection
            && generation_entries()? == generations_before_rejection,
        "later phase rejection partially committed the preceding resource event",
    )?;

    let duplicate = durable.transact(
        "cross-system-first",
        0,
        first_events,
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
    )?;
    require(
        duplicate.receipt.duplicate
            && duplicate.publication == CommandPublication::Duplicate
            && durable.store().version() == 2
            && generation_entries()? == generations_before_rejection,
        "combined request deduplication published another generation",
    )?;

    let stale_events = events(1, phase_end.clone(), phase_start.clone())?;
    let stale = durable.transact(
        "cross-system-stale",
        1,
        stale_events,
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
    );
    require(
        matches!(
            stale,
            Err(DurableCommandError::Event(EventLogError::VersionConflict {
                expected: 1,
                actual: 2
            }))
        ) && durable.store().state() == &state_before_rejection
            && repository.load_latest_json()?.json() == save_before_rejection
            && generation_entries()? == generations_before_rejection,
        "stale combined request changed the committed resource or phase state",
    )?;

    let committed = repository.load_latest_json()?;
    let replayed = EventStore::<CrossSystemSnapshot>::load_json(
        committed.json(),
        bundle,
        &MigrationRegistry::new(),
        |state, event| reduce_cross_system_event(state, event, &policy, &machine),
        |state| validate_cross_system_snapshot(state, &policy, &machine),
    )?;
    require(
        replayed.state() == durable.store().state()
            && replayed.transactions() == durable.store().transactions()
            && replayed.version() == durable.store().version()
            && replayed.next_event_sequence() == durable.store().next_event_sequence()
            && replayed.state_hash()? == durable.store().state_hash()?
            && replayed.save_json()? == committed.json(),
        "cross-system save/replay did not reconstruct identical resource and phase state",
    )?;
    Ok(())
}

fn run_headless_phase_command_check(
    root: &Path,
    bundle: &cna_clock::event_log::BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    use cna_clock::event_log::{EventLogError, EventStore};
    use phase_command::{
        OpaquePhaseId, PhaseCommand, PhaseState, apply_phase_command, load_phase_state,
    };

    let phase_start = OpaquePhaseId::new("synthetic.phase.start")?;
    let phase_middle = OpaquePhaseId::new("synthetic.phase.middle")?;
    let phase_end = OpaquePhaseId::new("synthetic.phase.end")?;
    let machine = SyntheticPhaseMachine::new(
        "synthetic.machine.v1",
        [phase_start.clone(), phase_middle.clone(), phase_end.clone()],
        [
            (phase_start.clone(), phase_middle.clone()),
            (phase_middle.clone(), phase_end.clone()),
        ],
    );

    let phase_root = root.join("synthetic-phase-stream");
    fs::create_dir(&phase_root)?;
    let repository = FileSaveRepository::new(&phase_root)?;
    let initial = PhaseState::new(&machine, phase_start.clone())?;
    let mut durable = DurableEventStore::new(
        repository.clone(),
        EventStore::new(initial, bundle.clone())?,
    )?;

    let first = apply_phase_command(
        &mut durable,
        &machine,
        "headless-phase-start-middle",
        0,
        PhaseCommand::new(phase_start.clone(), phase_middle.clone()),
    )?;
    if first.receipt.version != 1
        || !matches!(first.publication, CommandPublication::Published(_))
        || durable.store().state().current() != &phase_middle
    {
        return Err("synthetic phase transition was not durably published".into());
    }

    let state_before_rejection = durable.store().state().clone();
    let transactions_before_rejection = durable.store().transactions().to_vec();
    let version_before_rejection = durable.store().version();
    let sequence_before_rejection = durable.store().next_event_sequence();
    let save_before_rejection = repository.load_latest_json()?.json().to_owned();
    let directory_entries = || -> Result<Vec<String>, io::Error> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&phase_root)? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
        names.sort_unstable();
        Ok(names)
    };
    let directory_before_rejection = directory_entries()?;
    let invalid = apply_phase_command(
        &mut durable,
        &machine,
        "headless-phase-invalid-backward",
        version_before_rejection,
        PhaseCommand::new(phase_middle.clone(), phase_start.clone()),
    );
    let save_after_rejection = repository.load_latest_json()?.json().to_owned();
    if !matches!(
        invalid,
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ) || durable.store().state() != &state_before_rejection
        || durable.store().transactions() != transactions_before_rejection
        || durable.store().version() != version_before_rejection
        || durable.store().next_event_sequence() != sequence_before_rejection
        || durable.store().save_json()? != save_before_rejection
        || save_after_rejection != save_before_rejection
        || directory_entries()? != directory_before_rejection
    {
        return Err("rejected synthetic phase transition changed memory or save".into());
    }

    let second = apply_phase_command(
        &mut durable,
        &machine,
        "headless-phase-middle-end",
        version_before_rejection,
        PhaseCommand::new(phase_middle, phase_end.clone()),
    )?;
    if second.receipt.version != 2
        || !matches!(second.publication, CommandPublication::Published(_))
        || durable.store().state().current() != &phase_end
    {
        return Err("second synthetic phase transition was not durably published".into());
    }

    let committed = repository.load_latest_json()?;
    let replayed = load_phase_state(committed.json(), bundle, &machine)?;
    if replayed.state() != durable.store().state()
        || replayed.transactions() != durable.store().transactions()
        || replayed.version() != durable.store().version()
        || replayed.save_json()? != committed.json()
    {
        return Err("synthetic phase save did not replay exactly".into());
    }

    let incompatible_machine = SyntheticPhaseMachine::new(
        "synthetic.machine.v2",
        machine.phases.iter().cloned(),
        machine.transitions.iter().cloned(),
    );
    if !matches!(
        load_phase_state(committed.json(), bundle, &incompatible_machine),
        Err(EventLogError::InvalidSave(_))
    ) {
        return Err("phase replay accepted a mismatched injected machine identity".into());
    }

    Ok(())
}

#[derive(Debug, Clone)]
pub struct FileSaveRepository {
    root: PathBuf,
}

impl FileSaveRepository {
    /// Open an existing directory dedicated to one save stream.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, SaveStoreError> {
        let root = root.into();
        let metadata = fs::symlink_metadata(&root)
            .map_err(|error| io_error("opening save directory", error))?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(SaveStoreError::InvalidSnapshot(
                "save directory must be a real directory",
            ));
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Persist an event-store JSON envelope as an immutable generation.
    ///
    /// The caller supplies the event-store version so this boundary can stay
    /// independent of game-state types. Divergent saves with the same highest
    /// version are rejected by readers instead of choosing one arbitrarily.
    pub fn commit_json(&self, version: u64, json: &str) -> Result<SaveCommit, SaveStoreError> {
        self.commit_json_with_checkpoints(version, json, || Ok(()), || Ok(()))
    }

    /// Read the highest committed version. Incomplete staging directories are
    /// ignored. A corrupt highest committed version fails closed rather than
    /// silently rolling back to an older save.
    pub fn load_latest_json(&self) -> Result<CommittedSnapshot, SaveStoreError> {
        let mut candidates = Vec::new();
        let entries =
            fs::read_dir(&self.root).map_err(|error| io_error("listing save directory", error))?;
        for entry in entries {
            let entry = entry.map_err(|error| io_error("listing save directory", error))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !name.starts_with("save-") {
                continue;
            }
            let file_type = entry
                .file_type()
                .map_err(|error| io_error("inspecting save generation", error))?;
            if file_type.is_symlink() || !file_type.is_dir() {
                return Err(SaveStoreError::CorruptCommittedSnapshot(
                    "generation entry is not a real directory",
                ));
            }
            candidates.push(parse_generation_name(name)?);
        }

        let Some(latest_version) = candidates.iter().map(|item| item.version).max() else {
            return Err(SaveStoreError::NoCommittedSnapshot);
        };
        let latest = candidates
            .into_iter()
            .filter(|item| item.version == latest_version)
            .collect::<Vec<_>>();
        if latest.len() != 1 {
            return Err(SaveStoreError::AmbiguousLatestVersion(latest_version));
        }

        let candidate = &latest[0];
        let directory = self.root.join(&candidate.directory_name);
        read_committed_snapshot(&directory, candidate.version, &candidate.digest)
    }

    fn commit_json_with_checkpoints(
        &self,
        version: u64,
        json: &str,
        before_publish: impl FnOnce() -> io::Result<()>,
        after_publish: impl FnOnce() -> io::Result<()>,
    ) -> Result<SaveCommit, SaveStoreError> {
        let encoded_version = validate_snapshot_envelope(json)?;
        if encoded_version != version {
            return Err(SaveStoreError::InvalidSnapshot(
                "requested version does not match the save envelope",
            ));
        }

        let digest = snapshot_digest(json)?;
        let directory_name = generation_name(version, &digest)?;
        let final_directory = self.root.join(&directory_name);

        if let Some(existing) = read_if_present(&final_directory, version, &digest)? {
            if existing.json == json {
                return Ok(SaveCommit {
                    snapshot: existing,
                    directory_sync: DirectorySyncStatus::NotObserved,
                    post_publish_failure: None,
                });
            }
            return Err(SaveStoreError::CorruptCommittedSnapshot(
                "generation name already contains different data",
            ));
        }

        let staging_directory = create_staging_directory(&self.root)?;
        write_synced_file(
            &staging_directory.join(SNAPSHOT_TEMP),
            json.as_bytes(),
            "writing staged save",
        )?;
        fs::rename(
            staging_directory.join(SNAPSHOT_TEMP),
            staging_directory.join(SNAPSHOT_FILE),
        )
        .map_err(|error| io_error("finalizing staged save", error))?;
        sync_directory(&staging_directory)
            .map_err(|error| io_error("syncing staged save directory", error))?;

        let marker = commit_marker(version, &digest);
        write_synced_file(
            &staging_directory.join(COMMIT_TEMP),
            marker.as_bytes(),
            "writing commit marker",
        )?;
        fs::rename(
            staging_directory.join(COMMIT_TEMP),
            staging_directory.join(COMMIT_FILE),
        )
        .map_err(|error| io_error("finalizing commit marker", error))?;
        sync_directory(&staging_directory)
            .map_err(|error| io_error("syncing complete save directory", error))?;

        before_publish().map_err(|error| io_error("publishing complete save", error))?;

        let directory_sync = match fs::rename(&staging_directory, &final_directory) {
            Ok(()) => match sync_directory(&self.root) {
                Ok(status) => status,
                Err(error) => DirectorySyncStatus::Failed(error.to_string()),
            },
            Err(error) => {
                if let Some(existing) = read_if_present(&final_directory, version, &digest)? {
                    if existing.json == json {
                        return Ok(SaveCommit {
                            snapshot: existing,
                            directory_sync: DirectorySyncStatus::NotObserved,
                            post_publish_failure: None,
                        });
                    }
                    return Err(SaveStoreError::CorruptCommittedSnapshot(
                        "concurrent generation contains different data",
                    ));
                }
                return Err(io_error("publishing complete save", error));
            }
        };

        // The rename above is the commit point: the fully staged generation is
        // visible under its immutable final name. Failures after it cannot be
        // reported as an uncommitted transaction.
        let post_publish_failure = after_publish().err().map(|error| error.to_string());

        Ok(SaveCommit {
            snapshot: CommittedSnapshot {
                version,
                digest,
                json: json.to_owned(),
                directory: final_directory,
            },
            directory_sync,
            post_publish_failure,
        })
    }
}

/// Read-only bytes from a legacy save file. This type cannot publish or replace
/// a repository generation until validation has produced a
/// `ValidatedLegacySave`.
#[derive(Debug)]
pub struct LegacySaveInput {
    json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SaveMigrationReport {
    source_schema_version: u32,
    target_schema_version: u32,
    event_version: u64,
    source_save_digest: String,
    migrated_save_digest: String,
}

impl SaveMigrationReport {
    pub const fn source_schema_version(&self) -> u32 {
        self.source_schema_version
    }

    pub const fn target_schema_version(&self) -> u32 {
        self.target_schema_version
    }

    pub const fn event_version(&self) -> u64 {
        self.event_version
    }

    pub fn source_save_digest(&self) -> &str {
        &self.source_save_digest
    }

    pub fn migrated_save_digest(&self) -> &str {
        &self.migrated_save_digest
    }
}

/// A migrated event-store envelope that passed the supplied schema migration,
/// replay, invariants, expected-identity check, and canonical serialization.
/// This does not certify compatibility with an unidentified historical content
/// bundle. Fields are private so callers cannot construct one without running
/// validation.
#[derive(Debug)]
pub struct ValidatedLegacySave {
    version: u64,
    json: String,
    report: SaveMigrationReport,
}

impl ValidatedLegacySave {
    pub const fn version(&self) -> u64 {
        self.version
    }

    pub fn report(&self) -> &SaveMigrationReport {
        &self.report
    }
}

#[derive(Debug)]
pub enum SaveMigrationError {
    Storage(SaveStoreError),
    Event(EventLogError),
    StaleRepositoryVersion { existing: u64, migrated: u64 },
    ExistingVersionConflict { version: u64 },
}

impl Display for SaveMigrationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => Display::fmt(error, formatter),
            Self::Event(error) => Display::fmt(error, formatter),
            Self::StaleRepositoryVersion { existing, migrated } => write!(
                formatter,
                "repository already has version {existing}, newer than migrated version {migrated}"
            ),
            Self::ExistingVersionConflict { version } => write!(
                formatter,
                "repository already has different save data at version {version}"
            ),
        }
    }
}

impl Error for SaveMigrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            Self::Event(error) => Some(error),
            Self::StaleRepositoryVersion { .. } | Self::ExistingVersionConflict { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedSaveMigration {
    commit: SaveCommit,
    report: SaveMigrationReport,
}

impl PublishedSaveMigration {
    pub fn commit(&self) -> &SaveCommit {
        &self.commit
    }

    pub fn report(&self) -> &SaveMigrationReport {
        &self.report
    }
}

/// Read a legacy JSON save without changing it. Symlinks and non-regular files
/// are rejected before bytes are read.
pub fn read_legacy_save(path: impl AsRef<Path>) -> Result<LegacySaveInput, SaveMigrationError> {
    let path = path.as_ref();
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| SaveMigrationError::Storage(io_error("reading legacy save", error)))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(SaveMigrationError::Storage(
            SaveStoreError::InvalidSnapshot("legacy save must be a real file"),
        ));
    }
    let json = fs::read_to_string(path)
        .map_err(|error| SaveMigrationError::Storage(io_error("reading legacy save", error)))?;
    Ok(LegacySaveInput { json })
}

/// Migrate and replay a read-only legacy input in memory. The caller supplies
/// the explicit migration registry, expected bundle identity, reducer, and
/// invariant check; this function does not infer compatibility or publish
/// data. If the old envelope lacks a bundle identity, the supplied migration
/// cannot establish old/new content compatibility by itself. Only its
/// validated result can be passed to `publish_migrated_save`.
pub fn validate_legacy_save<S, Apply, Check>(
    input: LegacySaveInput,
    expected_bundle_identity: &BundleIdentity,
    migrations: &MigrationRegistry,
    apply: Apply,
    check: Check,
) -> Result<ValidatedLegacySave, SaveMigrationError>
where
    S: Clone + Serialize + DeserializeOwned,
    Apply: FnMut(&mut S, &cna_clock::event_log::LoggedEvent) -> Result<(), String>,
    Check: FnMut(&S) -> Result<(), String>,
{
    let source_value: Value = serde_json::from_str(&input.json).map_err(|error| {
        SaveMigrationError::Event(EventLogError::InvalidSave(format!(
            "legacy JSON could not be parsed for migration reporting: {error}"
        )))
    })?;
    let source_schema_version = schema_version(&source_value)?;
    let source_save_digest =
        canonical_state_hash(&source_value).map_err(SaveMigrationError::Event)?;

    let store = EventStore::<S>::load_json(
        &input.json,
        expected_bundle_identity,
        migrations,
        apply,
        check,
    )
    .map_err(SaveMigrationError::Event)?;
    let version = store.version();
    let json = store.save_json().map_err(SaveMigrationError::Event)?;
    let migrated_value: Value = serde_json::from_str(&json).map_err(|error| {
        SaveMigrationError::Event(EventLogError::InvalidSave(format!(
            "migrated JSON could not be parsed for reporting: {error}"
        )))
    })?;
    let report = SaveMigrationReport {
        source_schema_version,
        target_schema_version: schema_version(&migrated_value)?,
        event_version: version,
        source_save_digest,
        migrated_save_digest: canonical_state_hash(&migrated_value)
            .map_err(SaveMigrationError::Event)?,
    };

    Ok(ValidatedLegacySave {
        version,
        json,
        report,
    })
}

/// Publish a validated migration as a new immutable generation under the
/// repository's single-writer contract. The legacy source is not available to
/// this function, so publication cannot overwrite it. Newer repository saves
/// and divergent same-version saves fail closed.
pub fn publish_migrated_save(
    repository: &FileSaveRepository,
    migrated: ValidatedLegacySave,
) -> Result<PublishedSaveMigration, SaveMigrationError> {
    match repository.load_latest_json() {
        Ok(existing) if existing.version() > migrated.version => {
            return Err(SaveMigrationError::StaleRepositoryVersion {
                existing: existing.version(),
                migrated: migrated.version,
            });
        }
        Ok(existing)
            if existing.version() == migrated.version && existing.json() != migrated.json =>
        {
            return Err(SaveMigrationError::ExistingVersionConflict {
                version: migrated.version,
            });
        }
        Ok(_) | Err(SaveStoreError::NoCommittedSnapshot) => {}
        Err(error) => return Err(SaveMigrationError::Storage(error)),
    }

    let commit = repository
        .commit_json(migrated.version, &migrated.json)
        .map_err(SaveMigrationError::Storage)?;
    Ok(PublishedSaveMigration {
        commit,
        report: migrated.report,
    })
}

fn schema_version(value: &Value) -> Result<u32, SaveMigrationError> {
    value
        .get("schema_version")
        .and_then(Value::as_u64)
        .and_then(|version| u32::try_from(version).ok())
        .ok_or_else(|| {
            SaveMigrationError::Event(EventLogError::InvalidSave(
                "schema_version is missing or outside the supported range".to_owned(),
            ))
        })
}

#[derive(Debug)]
struct GenerationName {
    version: u64,
    digest: String,
    directory_name: String,
}

fn parse_generation_name(name: &str) -> Result<GenerationName, SaveStoreError> {
    let rest = name
        .strip_prefix("save-")
        .ok_or(SaveStoreError::CorruptCommittedSnapshot(
            "generation name has no prefix",
        ))?;
    let (encoded_version, digest) =
        rest.split_once('-')
            .ok_or(SaveStoreError::CorruptCommittedSnapshot(
                "generation name is malformed",
            ))?;
    if encoded_version.len() != 20
        || !encoded_version.bytes().all(|byte| byte.is_ascii_digit())
        || !is_lower_hex(digest, 64)
    {
        return Err(SaveStoreError::CorruptCommittedSnapshot(
            "generation name is malformed",
        ));
    }
    let version = encoded_version
        .parse::<u64>()
        .map_err(|_| SaveStoreError::CorruptCommittedSnapshot("generation version is invalid"))?;
    Ok(GenerationName {
        version,
        digest: format!("sha256:{digest}"),
        directory_name: name.to_owned(),
    })
}

fn generation_name(version: u64, digest: &str) -> Result<String, SaveStoreError> {
    let suffix = digest
        .strip_prefix("sha256:")
        .filter(|value| is_lower_hex(value, 64))
        .ok_or(SaveStoreError::InvalidSnapshot(
            "snapshot digest is invalid",
        ))?;
    Ok(format!("save-{version:020}-{suffix}"))
}

fn validate_snapshot_envelope(json: &str) -> Result<u64, SaveStoreError> {
    let value: Value = serde_json::from_str(json)
        .map_err(|_| SaveStoreError::InvalidSnapshot("JSON is malformed"))?;
    let object = value.as_object().ok_or(SaveStoreError::InvalidSnapshot(
        "save envelope must be an object",
    ))?;
    let _schema_version = object
        .get("schema_version")
        .and_then(Value::as_u64)
        .filter(|version| *version > 0)
        .ok_or(SaveStoreError::InvalidSnapshot(
            "schema_version must be a positive integer",
        ))?;
    let version =
        object
            .get("version")
            .and_then(Value::as_u64)
            .ok_or(SaveStoreError::InvalidSnapshot(
                "version must be a nonnegative integer",
            ))?;
    let has_bundle_id = object
        .get("bundle_identity")
        .and_then(Value::as_object)
        .and_then(|identity| identity.get("bundle_id"))
        .and_then(Value::as_str)
        .is_some_and(|bundle_id| !bundle_id.is_empty());
    if !has_bundle_id {
        return Err(SaveStoreError::InvalidSnapshot(
            "bundle identity is missing",
        ));
    }
    Ok(version)
}

fn snapshot_digest(json: &str) -> Result<String, SaveStoreError> {
    let value: Value = serde_json::from_str(json)
        .map_err(|_| SaveStoreError::InvalidSnapshot("JSON is malformed"))?;
    canonical_state_hash(&value)
        .map_err(|_| SaveStoreError::InvalidSnapshot("snapshot could not be hashed"))
}

fn commit_marker(version: u64, digest: &str) -> String {
    format!("format={COMMIT_FORMAT_VERSION}\nversion={version}\ndigest={digest}\n")
}

fn read_if_present(
    directory: &Path,
    version: u64,
    digest: &str,
) -> Result<Option<CommittedSnapshot>, SaveStoreError> {
    match fs::symlink_metadata(directory) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(SaveStoreError::CorruptCommittedSnapshot(
                    "generation path is not a real directory",
                ));
            }
            read_committed_snapshot(directory, version, digest).map(Some)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error("inspecting save generation", error)),
    }
}

fn read_committed_snapshot(
    directory: &Path,
    version: u64,
    digest: &str,
) -> Result<CommittedSnapshot, SaveStoreError> {
    let expected_marker = commit_marker(version, digest);
    let marker = read_generation_file(directory, COMMIT_FILE, "commit marker is missing")?;
    if marker != expected_marker {
        return Err(SaveStoreError::CorruptCommittedSnapshot(
            "commit marker does not match generation",
        ));
    }
    let json = read_generation_file(directory, SNAPSHOT_FILE, "snapshot is missing or not UTF-8")?;
    let actual_digest = snapshot_digest(&json).map_err(|_| {
        SaveStoreError::CorruptCommittedSnapshot("snapshot digest could not be validated")
    })?;
    if actual_digest != digest {
        return Err(SaveStoreError::CorruptCommittedSnapshot(
            "snapshot digest does not match commit marker",
        ));
    }
    let encoded_version = validate_snapshot_envelope(&json)
        .map_err(|_| SaveStoreError::CorruptCommittedSnapshot("snapshot envelope is invalid"))?;
    if encoded_version != version {
        return Err(SaveStoreError::CorruptCommittedSnapshot(
            "snapshot version does not match generation",
        ));
    }
    Ok(CommittedSnapshot {
        version,
        digest: digest.to_owned(),
        json,
        directory: directory.to_owned(),
    })
}

fn write_synced_file(
    path: &Path,
    contents: &[u8],
    operation: &'static str,
) -> Result<(), SaveStoreError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| io_error(operation, error))?;
    file.write_all(contents)
        .map_err(|error| io_error(operation, error))?;
    file.sync_all().map_err(|error| io_error(operation, error))
}

fn read_generation_file(
    directory: &Path,
    name: &str,
    missing_reason: &'static str,
) -> Result<String, SaveStoreError> {
    let path = directory.join(name);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|_| SaveStoreError::CorruptCommittedSnapshot(missing_reason))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(SaveStoreError::CorruptCommittedSnapshot(
            "generation member is not a regular file",
        ));
    }
    fs::read_to_string(path).map_err(|_| SaveStoreError::CorruptCommittedSnapshot(missing_reason))
}

fn create_staging_directory(root: &Path) -> Result<PathBuf, SaveStoreError> {
    for _ in 0..4096 {
        let id = NEXT_STAGING_ID.fetch_add(1, Ordering::Relaxed);
        let directory = root.join(format!(".pending-{}-{id}", std::process::id()));
        match fs::create_dir(&directory) {
            Ok(()) => return Ok(directory),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error("creating staging directory", error)),
        }
    }
    Err(io_error(
        "allocating staging directory",
        io::Error::other("staging directory names exhausted"),
    ))
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> io::Result<DirectorySyncStatus> {
    File::open(path)?.sync_all()?;
    Ok(DirectorySyncStatus::Synced)
}

#[cfg(windows)]
fn sync_directory(_path: &Path) -> io::Result<DirectorySyncStatus> {
    // Stable std APIs do not expose a portable Windows directory-handle flush.
    // The staged file contents are synced before publication.
    Ok(DirectorySyncStatus::Unsupported)
}

#[cfg(not(any(unix, windows)))]
fn sync_directory(_path: &Path) -> io::Result<DirectorySyncStatus> {
    Ok(DirectorySyncStatus::Unsupported)
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn io_error(operation: &'static str, source: io::Error) -> SaveStoreError {
    SaveStoreError::Io { operation, source }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cna_clock::TimePoint;
    use cna_clock::clock_state::{
        TurnClockSnapshot, advance_clock_event, reduce_clock_event, validate_clock_state,
    };
    use cna_clock::event_log::{BundleIdentity, EventLogError, EventStore, MigrationRegistry};
    use std::io::{BufRead, Read};
    use std::process::{Command, Stdio};

    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            for _ in 0..4096 {
                let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
                let path =
                    std::env::temp_dir().join(format!("cna-save-test-{}-{id}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("create test directory: {error}"),
                }
            }
            panic!("test directory names exhausted");
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn synthetic_bundle(marker: char) -> BundleIdentity {
        BundleIdentity::from_components(
            1,
            marker.to_string().repeat(64),
            "b".repeat(40),
            "c".repeat(40),
        )
        .expect("synthetic bundle identity")
    }

    fn synthetic_clock() -> TurnClockSnapshot {
        TurnClockSnapshot::new(
            "scenario:persistence-test",
            TimePoint::new(1, 1).unwrap(),
            TimePoint::new(1, 3).unwrap(),
            Some(TimePoint::new(1, 1).unwrap()),
        )
        .unwrap()
    }

    fn make_store(advances: usize, bundle: BundleIdentity) -> EventStore<TurnClockSnapshot> {
        let mut store = EventStore::new(synthetic_clock(), bundle).unwrap();
        for index in 0..advances {
            store
                .transact(
                    format!("synthetic-advance-{index}"),
                    store.version(),
                    vec![advance_clock_event()],
                    reduce_clock_event,
                    validate_clock_state,
                )
                .unwrap();
        }
        store
    }

    fn repository(root: &Path) -> FileSaveRepository {
        FileSaveRepository::new(root).unwrap()
    }

    fn save_store(
        repository: &FileSaveRepository,
        store: &EventStore<TurnClockSnapshot>,
    ) -> Result<SaveCommit, SaveStoreError> {
        let json = store
            .save_json()
            .map_err(|_| SaveStoreError::InvalidSnapshot("engine save serialization failed"))?;
        repository.commit_json(store.version(), &json)
    }

    fn load_clock(
        snapshot: &CommittedSnapshot,
        bundle: &BundleIdentity,
    ) -> Result<EventStore<TurnClockSnapshot>, EventLogError> {
        EventStore::load_json(
            snapshot.json(),
            bundle,
            &MigrationRegistry::new(),
            reduce_clock_event,
            validate_clock_state,
        )
    }

    #[test]
    fn complete_save_load_replays_clock_with_identity() {
        let temp = TestDirectory::new();
        let repo = repository(&temp.0);
        let bundle = synthetic_bundle('a');
        let store = make_store(1, bundle.clone());
        let saved = save_store(&repo, &store).unwrap();
        let loaded_snapshot = repo.load_latest_json().unwrap();
        let loaded = load_clock(&loaded_snapshot, &bundle).unwrap();

        assert_eq!(saved.snapshot().version(), loaded_snapshot.version());
        assert_eq!(loaded.state(), store.state());
        assert_eq!(loaded.transactions(), store.transactions());
        assert_eq!(loaded.bundle_identity(), &bundle);
    }

    #[test]
    fn interrupted_new_generation_keeps_old_save_recoverable() {
        let temp = TestDirectory::new();
        let repo = repository(&temp.0);
        let bundle = synthetic_bundle('a');
        let old_store = make_store(1, bundle.clone());
        save_store(&repo, &old_store).unwrap();

        let new_store = make_store(2, bundle.clone());
        let new_json = new_store.save_json().unwrap();
        let interrupted = repo.commit_json_with_checkpoints(
            new_store.version(),
            &new_json,
            || Err(io::Error::other("simulated pre-publication interruption")),
            || Ok(()),
        );
        assert!(matches!(interrupted, Err(SaveStoreError::Io { .. })));

        let recovered = repo.load_latest_json().unwrap();
        let recovered_store = load_clock(&recovered, &bundle).unwrap();
        assert_eq!(recovered.version(), old_store.version());
        assert_eq!(recovered_store.state(), old_store.state());

        repo.commit_json(new_store.version(), &new_json).unwrap();
        let advanced = repo.load_latest_json().unwrap();
        let advanced_store = load_clock(&advanced, &bundle).unwrap();
        assert_eq!(advanced.version(), new_store.version());
        assert_eq!(advanced_store.state(), new_store.state());
    }

    #[test]
    fn malformed_and_tampered_files_fail_closed() {
        let temp = TestDirectory::new();
        let repo = repository(&temp.0);
        assert!(matches!(
            repo.commit_json(0, "{"),
            Err(SaveStoreError::InvalidSnapshot(_))
        ));
        assert!(matches!(
            repo.load_latest_json(),
            Err(SaveStoreError::NoCommittedSnapshot)
        ));

        let store = make_store(1, synthetic_bundle('a'));
        let saved = save_store(&repo, &store).unwrap();
        fs::write(saved.snapshot().directory().join(SNAPSHOT_FILE), b"{").unwrap();
        assert!(matches!(
            repo.load_latest_json(),
            Err(SaveStoreError::CorruptCommittedSnapshot(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_generation_files_fail_closed() {
        use std::os::unix::fs::symlink;

        let temp = TestDirectory::new();
        let save_root = temp.0.join("saves");
        fs::create_dir(&save_root).unwrap();
        let repo = repository(&save_root);
        let store = make_store(1, synthetic_bundle('a'));
        let saved = save_store(&repo, &store).unwrap();
        let outside = temp.0.join("outside.json");
        fs::write(&outside, saved.snapshot().json()).unwrap();
        fs::remove_file(saved.snapshot().directory().join(SNAPSHOT_FILE)).unwrap();
        symlink(outside, saved.snapshot().directory().join(SNAPSHOT_FILE)).unwrap();

        assert!(matches!(
            repo.load_latest_json(),
            Err(SaveStoreError::CorruptCommittedSnapshot(_))
        ));
    }

    #[test]
    fn bundle_and_schema_mismatches_are_rejected_after_disk_load() {
        let bundle = synthetic_bundle('a');

        let temp = TestDirectory::new();
        let repo = repository(&temp.0);
        let foreign_store = make_store(1, synthetic_bundle('d'));
        save_store(&repo, &foreign_store).unwrap();
        let snapshot = repo.load_latest_json().unwrap();
        assert!(matches!(
            load_clock(&snapshot, &bundle),
            Err(EventLogError::BundleIdentityMismatch { .. })
        ));

        let other_temp = TestDirectory::new();
        let other_repo = repository(&other_temp.0);
        let store = make_store(1, bundle.clone());
        let mut future: Value = serde_json::from_str(&store.save_json().unwrap()).unwrap();
        future["schema_version"] = Value::from(3);
        let json = future.to_string();
        other_repo.commit_json(store.version(), &json).unwrap();
        let snapshot = other_repo.load_latest_json().unwrap();
        assert!(matches!(
            load_clock(&snapshot, &bundle),
            Err(EventLogError::FutureSchema(3))
        ));
    }

    #[test]
    fn divergent_same_version_is_reported_as_ambiguous() {
        let temp = TestDirectory::new();
        let repo = repository(&temp.0);
        save_store(&repo, &make_store(1, synthetic_bundle('a'))).unwrap();
        save_store(&repo, &make_store(1, synthetic_bundle('d'))).unwrap();
        assert!(matches!(
            repo.load_latest_json(),
            Err(SaveStoreError::AmbiguousLatestVersion(1))
        ));
    }

    const CROSS_SYSTEM_CHILD_ROOT: &str = "CNA_CROSS_SYSTEM_CHILD_ROOT";
    const CROSS_SYSTEM_CHILD_BOUNDARY: &str = "CNA_CROSS_SYSTEM_CHILD_BOUNDARY";
    const CROSS_SYSTEM_REQUEST: &str = "cross-system-process-transaction";

    struct CrossSystemProcessFixture {
        bundle: BundleIdentity,
        machine: SyntheticPhaseMachine,
        policy: CrossSystemTransferPolicy,
        initial: CrossSystemSnapshot,
        events: Vec<cna_clock::event_log::GameEvent>,
        source: crate::inventory_transfer::OpaqueInventoryId,
        destination: crate::inventory_transfer::OpaqueInventoryId,
        resource: crate::inventory_transfer::OpaqueResourceId,
        phase_start: crate::phase_command::OpaquePhaseId,
        phase_middle: crate::phase_command::OpaquePhaseId,
    }

    impl CrossSystemProcessFixture {
        fn new() -> Self {
            use crate::inventory_transfer::{
                InventoryTransferCommand, InventoryTransferLine, OpaqueActorId, OpaqueInventoryId,
                OpaqueResourceId, build_inventory_transfer_event,
            };
            use crate::phase_command::{
                OpaquePhaseId, PhaseCommand, PhaseState, build_phase_transition_event,
            };

            let phase_start = OpaquePhaseId::new("synthetic.transaction.start").unwrap();
            let phase_middle = OpaquePhaseId::new("synthetic.transaction.middle").unwrap();
            let machine = SyntheticPhaseMachine::new(
                "synthetic.transaction-machine.v1",
                [phase_start.clone(), phase_middle.clone()],
                [(phase_start.clone(), phase_middle.clone())],
            );
            let actor = OpaqueActorId::new("actor:synthetic".to_owned()).unwrap();
            let source = OpaqueInventoryId::new("inventory:source".to_owned()).unwrap();
            let destination = OpaqueInventoryId::new("inventory:destination".to_owned()).unwrap();
            let resource = OpaqueResourceId::new("resource:token".to_owned()).unwrap();
            let policy = CrossSystemTransferPolicy {
                identity: "synthetic.transaction-transfer-policy.v1".to_owned(),
                actor: actor.clone(),
                source: source.clone(),
                destination: destination.clone(),
            };
            let initial = CrossSystemSnapshot {
                phase: PhaseState::new(&machine, phase_start.clone()).unwrap(),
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
                    [(resource.clone(), 10)].into_iter().collect(),
                )]
                .into_iter()
                .collect(),
            };
            let transfer = build_inventory_transfer_event(
                &policy,
                InventoryTransferCommand::new(
                    actor,
                    vec![
                        InventoryTransferLine::new(
                            source.clone(),
                            destination.clone(),
                            resource.clone(),
                            3,
                        )
                        .unwrap(),
                    ],
                )
                .unwrap(),
            )
            .unwrap();
            let phase = build_phase_transition_event(PhaseCommand::new(
                phase_start.clone(),
                phase_middle.clone(),
            ))
            .unwrap();

            Self {
                bundle: synthetic_bundle('a'),
                machine,
                policy,
                initial,
                events: vec![transfer, phase],
                source,
                destination,
                resource,
                phase_start,
                phase_middle,
            }
        }

        fn open_store(&self, root: &Path) -> EventStore<CrossSystemSnapshot> {
            let snapshot = repository(root).load_latest_json().unwrap();
            EventStore::load_json(
                snapshot.json(),
                &self.bundle,
                &MigrationRegistry::new(),
                |state, event| reduce_cross_system_event(state, event, &self.policy, &self.machine),
                |state| validate_cross_system_snapshot(state, &self.policy, &self.machine),
            )
            .unwrap()
        }

        fn transact(
            &self,
            store: &mut DurableEventStore<CrossSystemSnapshot>,
        ) -> Result<DurableTransactionReceipt, DurableCommandError> {
            store.transact(
                CROSS_SYSTEM_REQUEST,
                0,
                self.events.clone(),
                |state, event| reduce_cross_system_event(state, event, &self.policy, &self.machine),
                |state| validate_cross_system_snapshot(state, &self.policy, &self.machine),
            )
        }

        fn assert_state(
            &self,
            store: &EventStore<CrossSystemSnapshot>,
            version: u64,
            source_balance: u64,
            destination_balance: u64,
            phase: &crate::phase_command::OpaquePhaseId,
        ) {
            assert_eq!(store.version(), version);
            assert_eq!(
                store.state().balances[&self.source][&self.resource],
                source_balance
            );
            assert_eq!(
                store.state().balances[&self.destination][&self.resource],
                destination_balance
            );
            assert_eq!(store.state().phase.current(), phase);
        }
    }

    fn announce_and_wait_for_parent_kill(boundary: &str) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        writeln!(stdout, "CNA_CROSS_SYSTEM_READY:{boundary}")?;
        stdout.flush()?;
        let mut byte = [0_u8; 1];
        io::stdin().read_exact(&mut byte)
    }

    #[test]
    fn cross_system_process_kill_recovers_old_or_new_transaction_and_retry_is_idempotent() {
        for (boundary, committed) in [("before_publish", false), ("after_publish", true)] {
            let temp = TestDirectory::new();
            let save_root = temp.0.join("save-root");
            fs::create_dir(&save_root).unwrap();
            let fixture = CrossSystemProcessFixture::new();
            let repo = repository(&save_root);
            let initial_store =
                EventStore::new(fixture.initial.clone(), fixture.bundle.clone()).unwrap();
            repo.commit_json(0, &initial_store.save_json().unwrap())
                .unwrap();

            kill_cross_system_child_at(&save_root, boundary);

            let recovered_snapshot = repo.load_latest_json().unwrap();
            let recovered_store = fixture.open_store(&save_root);
            if committed {
                fixture.assert_state(&recovered_store, 1, 6, 4, &fixture.phase_middle);
            } else {
                fixture.assert_state(&recovered_store, 0, 9, 1, &fixture.phase_start);
                assert_eq!(
                    recovered_snapshot.json(),
                    initial_store.save_json().unwrap()
                );
            }

            let mut resumed = DurableEventStore::new(repo.clone(), recovered_store).unwrap();
            let retry = fixture.transact(&mut resumed).unwrap();
            if committed {
                assert!(retry.receipt.duplicate);
                assert_eq!(retry.publication, CommandPublication::Duplicate);
            } else {
                assert!(!retry.receipt.duplicate);
                assert!(matches!(
                    retry.publication,
                    CommandPublication::Published(_)
                ));
            }
            fixture.assert_state(resumed.store(), 1, 6, 4, &fixture.phase_middle);

            let json_before_duplicate = repo.load_latest_json().unwrap().json().to_owned();
            let duplicate = fixture.transact(&mut resumed).unwrap();
            assert!(duplicate.receipt.duplicate);
            assert_eq!(duplicate.publication, CommandPublication::Duplicate);
            assert_eq!(
                repo.load_latest_json().unwrap().json(),
                json_before_duplicate
            );

            let replayed = fixture.open_store(&save_root);
            fixture.assert_state(&replayed, 1, 6, 4, &fixture.phase_middle);
            assert_eq!(replayed.transactions(), resumed.store().transactions());
            assert_eq!(
                replayed.next_event_sequence(),
                resumed.store().next_event_sequence()
            );
            assert_eq!(
                replayed.state_hash().unwrap(),
                resumed.store().state_hash().unwrap()
            );
            assert_eq!(replayed.save_json().unwrap(), json_before_duplicate);
        }
    }

    fn kill_cross_system_child_at(save_root: &Path, boundary: &str) {
        let executable = std::env::current_exe().unwrap();
        let mut child = Command::new(executable)
            .arg("--exact")
            .arg("tests::cross_system_process_child_waits_at_publication_boundary")
            .arg("--nocapture")
            .env(CROSS_SYSTEM_CHILD_ROOT, save_root)
            .env(CROSS_SYSTEM_CHILD_BOUNDARY, boundary)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn test-only transaction child");
        let mut stderr = child.stderr.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut stdout = io::BufReader::new(stdout);
        let marker = format!("CNA_CROSS_SYSTEM_READY:{boundary}");
        let mut seen = String::new();
        loop {
            let mut line = String::new();
            let count = stdout.read_line(&mut line).expect("read child handshake");
            if count == 0 {
                let status = child.wait().expect("wait for failed child");
                let mut error_output = String::new();
                stderr.read_to_string(&mut error_output).unwrap();
                panic!(
                    "child exited before reaching {boundary}: {status}; stdout={seen:?}; stderr={error_output:?}"
                );
            }
            seen.push_str(&line);
            if line.contains(&marker) {
                break;
            }
        }

        assert!(
            child.try_wait().unwrap().is_none(),
            "child exited instead of blocking at {boundary}: {seen:?}"
        );
        child
            .kill()
            .expect("terminate child at synchronized boundary");
        let status = child.wait().expect("reap terminated child");
        assert!(!status.success(), "child was not terminated at {boundary}");
    }

    #[test]
    fn cross_system_process_child_waits_at_publication_boundary() {
        let Ok(boundary) = std::env::var(CROSS_SYSTEM_CHILD_BOUNDARY) else {
            return;
        };
        let root = std::env::var(CROSS_SYSTEM_CHILD_ROOT).expect("child save-root variable");
        assert!(matches!(
            boundary.as_str(),
            "before_publish" | "after_publish"
        ));
        let fixture = CrossSystemProcessFixture::new();
        let store = fixture.open_store(Path::new(&root));
        let repo = repository(Path::new(&root));
        let mut durable = DurableEventStore::new(repo, store).unwrap();
        let before_boundary = boundary == "before_publish";
        let result = durable.transact_with_checkpoints(
            CROSS_SYSTEM_REQUEST,
            0,
            fixture.events.clone(),
            |state, event| {
                reduce_cross_system_event(state, event, &fixture.policy, &fixture.machine)
            },
            |state| validate_cross_system_snapshot(state, &fixture.policy, &fixture.machine),
            PublicationCheckpoints {
                before_publish: || {
                    if before_boundary {
                        announce_and_wait_for_parent_kill(&boundary)
                    } else {
                        Ok(())
                    }
                },
                after_publish: || {
                    if before_boundary {
                        Ok(())
                    } else {
                        announce_and_wait_for_parent_kill(&boundary)
                    }
                },
            },
        );
        panic!("child was not terminated at {boundary}: {result:?}");
    }
}
