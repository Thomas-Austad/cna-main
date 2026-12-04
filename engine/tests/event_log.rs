use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
    SAVE_SCHEMA_VERSION, canonical_state_hash,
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

fn synthetic_bundle() -> BundleIdentity {
    BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))
        .expect("synthetic bundle identity")
}

fn add(amount: i64) -> GameEvent {
    GameEvent::new("add", json!({"amount": amount}))
}

fn populated_store() -> EventStore<CounterState> {
    let mut store = EventStore::new(CounterState { value: 0 }, synthetic_bundle()).unwrap();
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
    let mut store = EventStore::new(CounterState { value: 0 }, synthetic_bundle()).unwrap();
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
    let mut store = EventStore::new(CounterState { value: 0 }, synthetic_bundle()).unwrap();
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
    let mut store = EventStore::new(CounterState { value: 0 }, synthetic_bundle()).unwrap();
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
    let mut store = EventStore::new(CounterState { value: 0 }, synthetic_bundle()).unwrap();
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

    let mut loaded = EventStore::<CounterState>::load_json(
        &save,
        &synthetic_bundle(),
        &MigrationRegistry::new(),
        reduce,
        check,
    )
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
        EventStore::<CounterState>::load_json(
            &tampered,
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::InvalidSave(_))
    ));
}

#[test]
fn bundle_identity_is_recomputed_from_manifest_fields() {
    let identity = synthetic_bundle();
    let manifest = json!({
        "bundle_schema_version": identity.bundle_schema_version(),
        "content_sha256": identity.content_sha256(),
        "source_pin": {
            "commit": identity.source_commit(),
            "tree": identity.source_tree()
        },
        "bundle_id": identity.bundle_id(),
        "files": [],
        "summary": {"file_count": 0, "total_bytes": 0}
    });
    let parsed = BundleIdentity::from_manifest_json(&manifest.to_string()).unwrap();
    assert_eq!(parsed, identity);

    let mut tampered_id = manifest.clone();
    tampered_id["bundle_id"] =
        json!("sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff");
    assert!(matches!(
        BundleIdentity::from_manifest_json(&tampered_id.to_string()),
        Err(EventLogError::InvalidBundleIdentity(_))
    ));

    let mut tampered_content = manifest;
    tampered_content["content_sha256"] = json!("d".repeat(64));
    assert!(matches!(
        BundleIdentity::from_manifest_json(&tampered_content.to_string()),
        Err(EventLogError::InvalidBundleIdentity(_))
    ));
}

#[test]
fn loading_requires_the_same_verified_bundle_identity() {
    let save = populated_store().save_json().unwrap();
    let different_bundle =
        BundleIdentity::from_components(1, "d".repeat(64), "b".repeat(40), "c".repeat(40)).unwrap();

    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &save,
            &different_bundle,
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::BundleIdentityMismatch { .. })
    ));

    let mut invalid_identity: Value = serde_json::from_str(&save).unwrap();
    invalid_identity["bundle_identity"]["bundle_id"] =
        json!("sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff");
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &invalid_identity.to_string(),
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::Serialization(_)) | Err(EventLogError::InvalidBundleIdentity(_))
    ));

    let mut missing_identity: Value = serde_json::from_str(&save).unwrap();
    missing_identity
        .as_object_mut()
        .unwrap()
        .remove("bundle_identity");
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &missing_identity.to_string(),
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::Serialization(_))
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
            &synthetic_bundle(),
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
        EventStore::<CounterState>::load_json(
            &unknown,
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::Serialization(_))
    ));

    let legacy = legacy_save();
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &legacy,
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::MissingMigration(0))
    ));
}

#[test]
fn registered_schema_migration_loads_a_legacy_save() {
    let mut migrations = MigrationRegistry::new();
    migrations.register(0, migrate_v0_to_v1).unwrap();
    migrations.register(1, migrate_v1_to_v2).unwrap();
    assert!(matches!(
        migrations.register(0, reject_migration),
        Err(EventLogError::DuplicateMigration(0))
    ));

    let loaded = EventStore::<CounterState>::load_json(
        &legacy_save(),
        &synthetic_bundle(),
        &migrations,
        reduce,
        check,
    )
    .unwrap();
    assert_eq!(loaded.version(), 0);
    assert_eq!(loaded.state().value, 0);
    assert_eq!(loaded.next_event_sequence(), 1);
}

#[test]
fn prior_public_schema_one_writer_save_migrates_and_replays() {
    // This fixture was emitted by the public schema-1 writer at
    // 98cf7145d06702ca87856d93060049a7a9f03f56. It contains only a synthetic
    // counter state; it is not a historical or user-created game save.
    let legacy = include_str!("fixtures/save-schema-v1-counter.json");
    let legacy_before_read = legacy.to_owned();
    let mut migrations = MigrationRegistry::new();
    migrations.register(1, migrate_v1_to_v2).unwrap();

    let loaded = EventStore::<CounterState>::load_json(
        legacy,
        &synthetic_bundle(),
        &migrations,
        reduce,
        check,
    )
    .unwrap();
    let expected = populated_store();
    assert_eq!(loaded.state(), expected.state());
    assert_eq!(loaded.version(), expected.version());
    assert_eq!(loaded.next_event_sequence(), expected.next_event_sequence());
    assert_eq!(loaded.transactions(), expected.transactions());
    assert_eq!(loaded.state_hash().unwrap(), expected.state_hash().unwrap());

    // The in-memory migration emits the same deterministic schema-2 save as a
    // current writer, and that output opens again without migration.
    let current_save = loaded.save_json().unwrap();
    assert_eq!(current_save, expected.save_json().unwrap());
    let reopened = EventStore::<CounterState>::load_json(
        &current_save,
        &synthetic_bundle(),
        &MigrationRegistry::new(),
        reduce,
        check,
    )
    .unwrap();
    assert_eq!(reopened.state(), expected.state());
    assert_eq!(reopened.version(), expected.version());
    assert_eq!(reopened.transactions(), expected.transactions());
    assert_eq!(
        reopened.state_hash().unwrap(),
        expected.state_hash().unwrap()
    );

    // Loading is a read-only string API: rejected inputs cannot rewrite the
    // original schema-1 fixture.
    let mut tampered: Value = serde_json::from_str(legacy).unwrap();
    tampered["transactions"][1]["events"][0]["payload"]["amount"] = json!(40);
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &tampered.to_string(),
            &synthetic_bundle(),
            &migrations,
            reduce,
            check
        ),
        Err(EventLogError::InvalidSave(_))
    ));

    let mut future: Value = serde_json::from_str(legacy).unwrap();
    future["schema_version"] = json!(SAVE_SCHEMA_VERSION + 1);
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            &future.to_string(),
            &synthetic_bundle(),
            &migrations,
            reduce,
            check
        ),
        Err(EventLogError::FutureSchema(version)) if version == SAVE_SCHEMA_VERSION + 1
    ));
    assert_eq!(legacy, legacy_before_read);
}

#[test]
fn invalid_request_ids_event_types_and_future_schemas_fail_closed() {
    let mut store = EventStore::new(CounterState { value: 0 }, synthetic_bundle()).unwrap();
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

    let future = r#"{"schema_version":3}"#;
    assert!(matches!(
        EventStore::<CounterState>::load_json(
            future,
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::FutureSchema(3))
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

fn migrate_v0_to_v1(mut value: Value, _: &BundleIdentity) -> Result<Value, String> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| "save root must be an object".to_owned())?;
    object.insert("schema_version".to_owned(), json!(1));
    object.insert("next_event_sequence".to_owned(), json!(1));
    Ok(value)
}

fn migrate_v1_to_v2(mut value: Value, identity: &BundleIdentity) -> Result<Value, String> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| "save root must be an object".to_owned())?;
    object.insert(
        "bundle_identity".to_owned(),
        serde_json::to_value(identity).map_err(|error| error.to_string())?,
    );
    object.insert("schema_version".to_owned(), json!(SAVE_SCHEMA_VERSION));
    Ok(value)
}

fn reject_migration(_: Value, _: &BundleIdentity) -> Result<Value, String> {
    Err("replacement migration should not be installed".to_owned())
}
