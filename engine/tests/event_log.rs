use cna_clock::event_log::{
    EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry, SAVE_SCHEMA_VERSION,
    canonical_state_hash,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CounterState {
    value: i64,
}

fn reduce(state: &mut CounterState, event: &LoggedEvent) -> Result<(), String> {
    let amount = event
        .payload
        .get("amount")
        .and_then(Value::as_i64)
        .ok_or_else(|| "amount must be an integer".to_owned())?;
    state.value = state
        .value
        .checked_add(amount)
        .ok_or_else(|| "counter overflow".to_owned())?;
    if event.event_type == "reject_after_mutation" {
        return Err("synthetic reducer rejection".to_owned());
    }
    Ok(())
}

fn check(state: &CounterState) -> Result<(), String> {
    if state.value < 0 {
        Err("counter must be nonnegative".to_owned())
    } else {
        Ok(())
    }
}

fn add(amount: i64) -> GameEvent {
    GameEvent::new("add", json!({"amount": amount}))
}

fn populated_store() -> EventStore<CounterState> {
    let mut store = EventStore::new(CounterState { value: 0 });
    store
        .transact("request-a", 0, vec![add(3), add(-1)], reduce, check)
        .expect("first deterministic transaction");
    store
        .transact("request-b", 1, vec![add(4)], reduce, check)
        .expect("second deterministic transaction");
    store
}

#[test]
fn canonical_state_hash_sorts_object_keys_and_uses_sha256() {
    let first = json!({"b": 2, "a": 1});
    let second = json!({"a": 1, "b": 2});
    let expected = "sha256:43258cff783fe7036d8a43033f830adfc60ec037382473548ac742b888292777";

    assert_eq!(canonical_state_hash(&first).unwrap(), expected);
    assert_eq!(canonical_state_hash(&second).unwrap(), expected);
}

#[test]
fn transactions_have_stable_order_and_monotonic_sequences() {
    let mut store = EventStore::new(CounterState { value: 0 });
    let receipt = store
        .transact("request-a", 0, vec![add(2), add(5)], reduce, check)
        .unwrap();

    assert_eq!(receipt.version, 1);
    assert_eq!(receipt.first_event_sequence, 1);
    assert_eq!(receipt.last_event_sequence, 2);
    assert_eq!(store.next_event_sequence(), 3);
    assert_eq!(store.state().value, 7);
    assert_eq!(
        store.transactions()[0]
            .events
            .iter()
            .map(|event| event.sequence)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
}

#[test]
fn reducer_rejection_rolls_back_state_version_log_and_sequence() {
    let mut store = EventStore::new(CounterState { value: 0 });
    let result = store.transact(
        "request-a",
        0,
        vec![
            add(3),
            GameEvent::new("reject_after_mutation", json!({"amount": 8})),
        ],
        reduce,
        check,
    );

    assert!(matches!(
        result,
        Err(EventLogError::ReducerRejected { sequence: 2, .. })
    ));
    assert_eq!(store.state().value, 0);
    assert_eq!(store.version(), 0);
    assert!(store.transactions().is_empty());
    assert_eq!(store.next_event_sequence(), 1);
}

#[test]
fn invariant_rejection_is_atomic_and_retry_has_no_sequence_gap() {
    let mut store = EventStore::new(CounterState { value: 0 });
    assert!(matches!(
        store.transact("request-a", 0, vec![add(-1)], reduce, check),
        Err(EventLogError::InvariantRejected(_))
    ));
    assert_eq!(store.state().value, 0);
    assert_eq!(store.version(), 0);
    assert_eq!(store.next_event_sequence(), 1);

    let receipt = store
        .transact("request-b", 0, vec![add(2)], reduce, check)
        .unwrap();
    assert_eq!(receipt.first_event_sequence, 1);
    assert_eq!(store.state().value, 2);
}

#[test]
fn request_deduplication_is_idempotent_and_version_checks_reject_stale_writes() {
    let mut store = EventStore::new(CounterState { value: 0 });
    let first = store
        .transact("request-a", 0, vec![add(2)], reduce, check)
        .unwrap();
    let duplicate = store
        .transact("request-a", 0, vec![add(2)], reduce, check)
        .unwrap();
    assert!(!first.duplicate);
    assert!(duplicate.duplicate);
    assert_eq!(first.version, duplicate.version);
    assert_eq!(store.version(), 1);
    assert_eq!(store.state().value, 2);

    assert!(matches!(
        store.transact("request-a", 1, vec![add(3)], reduce, check),
        Err(EventLogError::RequestIdConflict(_))
    ));
    assert!(matches!(
        store.transact("request-b", 0, vec![add(1)], reduce, check),
        Err(EventLogError::VersionConflict {
            expected: 0,
            actual: 1
        })
    ));
    assert_eq!(store.version(), 1);
}

#[test]
fn save_load_replay_is_deterministic_and_rejects_tampering() {
    let store = populated_store();
    let save = store.save_json().unwrap();
    assert_eq!(save, populated_store().save_json().unwrap());

    let mut loaded =
        EventStore::<CounterState>::load_json(&save, &MigrationRegistry::new(), reduce, check)
            .unwrap();
    assert_eq!(loaded.state(), store.state());
    assert_eq!(loaded.version(), store.version());
    assert_eq!(loaded.transactions(), store.transactions());
    assert_eq!(loaded.state_hash().unwrap(), store.state_hash().unwrap());
    assert_eq!(loaded.save_json().unwrap(), save);
    let duplicate = loaded
        .transact("request-a", 0, vec![add(3), add(-1)], reduce, check)
        .unwrap();
    assert!(duplicate.duplicate);
    assert_eq!(loaded.version(), 2);
    assert_eq!(loaded.state().value, 6);

    let mut tampered: Value = serde_json::from_str(&save).unwrap();
    tampered["state"]["value"] = json!(999);
    let tampered = serde_json::to_string(&tampered).unwrap();
    assert!(matches!(
        EventStore::<CounterState>::load_json(&tampered, &MigrationRegistry::new(), reduce, check),
        Err(EventLogError::InvalidSave(_))
    ));
}

#[test]
fn replay_rejects_sequence_gaps_unknown_fields_and_missing_migrations() {
    let save = populated_store().save_json().unwrap();
    let mut sequence_gap: Value = serde_json::from_str(&save).unwrap();
    sequence_gap["transactions"][0]["events"][0]["sequence"] = json!(2);
    let sequence_gap = serde_json::to_string(&sequence_gap).unwrap();
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &sequence_gap,
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::InvalidSave(_))
    ));

    let mut unknown: Value = serde_json::from_str(&save).unwrap();
    unknown["unexpected"] = json!(true);
    let unknown = serde_json::to_string(&unknown).unwrap();
    assert!(matches!(
        EventStore::<CounterState>::load_json(&unknown, &MigrationRegistry::new(), reduce, check),
        Err(EventLogError::Serialization(_))
    ));

    let legacy = legacy_save();
    assert!(matches!(
        EventStore::<CounterState>::load_json(&legacy, &MigrationRegistry::new(), reduce, check),
        Err(EventLogError::MissingMigration(0))
    ));
}

#[test]
fn registered_schema_migration_loads_a_legacy_save() {
    let mut migrations = MigrationRegistry::new();
    migrations.register(0, migrate_v0_to_v1).unwrap();
    assert!(matches!(
        migrations.register(0, reject_migration),
        Err(EventLogError::DuplicateMigration(0))
    ));

    let loaded =
        EventStore::<CounterState>::load_json(&legacy_save(), &migrations, reduce, check).unwrap();
    assert_eq!(loaded.version(), 0);
    assert_eq!(loaded.state().value, 0);
    assert_eq!(loaded.next_event_sequence(), 1);
}

#[test]
fn invalid_request_ids_event_types_and_future_schemas_fail_closed() {
    let mut store = EventStore::new(CounterState { value: 0 });
    assert!(matches!(
        store.transact("  ", 0, vec![add(1)], reduce, check),
        Err(EventLogError::InvalidRequestId)
    ));
    assert!(matches!(
        store.transact(
            "request-a",
            0,
            vec![GameEvent::new(" ", json!({}))],
            reduce,
            check
        ),
        Err(EventLogError::InvalidEventType)
    ));
    assert!(matches!(
        store.transact("request-a", 0, Vec::new(), reduce, check),
        Err(EventLogError::EmptyTransaction)
    ));

    let future = r#"{"schema_version":2}"#;
    assert!(matches!(
        EventStore::<CounterState>::load_json(future, &MigrationRegistry::new(), reduce, check),
        Err(EventLogError::FutureSchema(2))
    ));
}

fn legacy_save() -> String {
    let state = CounterState { value: 0 };
    json!({
        "schema_version": 0,
        "version": 0,
        "initial_state": state,
        "state": state,
        "transactions": [],
        "state_hash": canonical_state_hash(&state).unwrap()
    })
    .to_string()
}

fn migrate_v0_to_v1(mut value: Value) -> Result<Value, String> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| "save root must be an object".to_owned())?;
    object.insert("schema_version".to_owned(), json!(SAVE_SCHEMA_VERSION));
    object.insert("next_event_sequence".to_owned(), json!(1));
    Ok(value)
}

fn reject_migration(_: Value) -> Result<Value, String> {
    Err("replacement migration should not be installed".to_owned())
}
