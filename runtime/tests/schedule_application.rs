use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use cna_clock::event_log::{BundleIdentity, EventLogError, EventStore};
use cna_runtime::schedule_application::{
    SchedulePosition, ScheduledEffect, ScheduledState, apply_scheduled_effect, load_scheduled_state,
};
use cna_runtime::{CommandPublication, DurableCommandError, DurableEventStore, FileSaveRepository};

static NEXT_DIRECTORY_ID: AtomicU64 = AtomicU64::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        for _ in 0..4096 {
            let id = NEXT_DIRECTORY_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "cna-schedule-application-{}-{id}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create test directory: {error}"),
            }
        }
        panic!("could not allocate a unique schedule test directory");
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn synthetic_bundle() -> BundleIdentity {
    BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))
        .expect("synthetic bundle identity")
}

fn effect(id: &str, due: SchedulePosition, entity: &str, delta: i64) -> ScheduledEffect {
    ScheduledEffect::new(id, due, entity, delta).expect("valid synthetic scheduled effect")
}

fn assert_unchanged(
    store: &DurableEventStore<ScheduledState>,
    repository: &FileSaveRepository,
    expected_state: &ScheduledState,
    expected_json: &str,
    expected_version: u64,
    expected_next_sequence: u64,
) {
    assert_eq!(store.store().state(), expected_state);
    assert_eq!(store.store().version(), expected_version);
    assert_eq!(store.store().next_event_sequence(), expected_next_sequence);
    assert_eq!(store.store().transactions().len(), 1);
    assert_eq!(store.store().save_json().unwrap(), expected_json);
    assert_eq!(repository.load_latest_json().unwrap().json(), expected_json);
}

#[test]
fn scheduled_effect_is_due_validated_exactly_once_and_replayable() {
    let temp = TestDirectory::new();
    let repository = FileSaveRepository::new(&temp.0).unwrap();
    let bundle = synthetic_bundle();
    let due = SchedulePosition::new(1, 1).unwrap();
    let initial =
        ScheduledState::new(due, BTreeMap::from([("synthetic-entity-a".to_owned(), 2)])).unwrap();
    let mut store = DurableEventStore::new(
        repository.clone(),
        EventStore::new(initial, bundle.clone()).unwrap(),
    )
    .unwrap();
    let scheduled = effect("synthetic-event-1", due, "synthetic-entity-a", 4);

    let first = apply_scheduled_effect(&mut store, &scheduled, 0).unwrap();
    assert_eq!(first.receipt.version, 1);
    assert!(!first.receipt.duplicate);
    assert!(matches!(
        first.publication,
        CommandPublication::Published(_)
    ));
    assert_eq!(
        store.store().state().entity_value("synthetic-entity-a"),
        Some(6)
    );
    assert!(store.store().state().was_applied("synthetic-event-1"));

    let committed_json = repository.load_latest_json().unwrap().json().to_owned();
    let replayed = load_scheduled_state(&committed_json, &bundle).unwrap();
    assert_eq!(replayed.state(), store.store().state());
    assert_eq!(replayed.transactions(), store.store().transactions());
    assert_eq!(replayed.version(), 1);
    assert_eq!(replayed.save_json().unwrap(), committed_json);

    let mut reopened = DurableEventStore::new(repository.clone(), replayed).unwrap();
    let duplicate = apply_scheduled_effect(&mut reopened, &scheduled, 1).unwrap();
    assert!(duplicate.receipt.duplicate);
    assert_eq!(duplicate.publication, CommandPublication::Duplicate);
    assert_eq!(
        reopened.store().state().entity_value("synthetic-entity-a"),
        Some(6)
    );

    let checkpoint = reopened.store().state().clone();
    let checkpoint_json = reopened.store().save_json().unwrap();
    assert_unchanged(&reopened, &repository, &checkpoint, &checkpoint_json, 1, 2);

    let conflicting_reuse = effect("synthetic-event-1", due, "synthetic-entity-a", 5);
    assert!(matches!(
        apply_scheduled_effect(&mut reopened, &conflicting_reuse, 1),
        Err(DurableCommandError::Event(
            EventLogError::RequestIdConflict(_)
        ))
    ));
    assert_unchanged(&reopened, &repository, &checkpoint, &checkpoint_json, 1, 2);

    let missing_entity = effect("synthetic-event-missing", due, "not-in-state", 1);
    assert!(matches!(
        apply_scheduled_effect(&mut reopened, &missing_entity, 1),
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ));
    assert_unchanged(&reopened, &repository, &checkpoint, &checkpoint_json, 1, 2);

    let wrong_time = effect(
        "synthetic-event-wrong-time",
        SchedulePosition::new(1, 2).unwrap(),
        "synthetic-entity-a",
        1,
    );
    assert!(matches!(
        apply_scheduled_effect(&mut reopened, &wrong_time, 1),
        Err(DurableCommandError::Event(
            EventLogError::ReducerRejected { .. }
        ))
    ));
    assert_unchanged(&reopened, &repository, &checkpoint, &checkpoint_json, 1, 2);

    let final_replay = load_scheduled_state(&checkpoint_json, &bundle).unwrap();
    assert_eq!(final_replay.state(), &checkpoint);
    assert_eq!(final_replay.transactions().len(), 1);
    assert_eq!(final_replay.version(), 1);
}
