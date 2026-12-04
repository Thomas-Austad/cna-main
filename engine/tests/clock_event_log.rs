use cna_clock::TimePoint;
use cna_clock::clock_state::{
    TurnClockSnapshot, advance_clock_event, reduce_clock_event, validate_clock_state,
};
use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
};
use serde_json::{Value, json};

fn synthetic_bundle() -> BundleIdentity {
    BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))
        .expect("synthetic bundle identity")
}

fn initial_clock() -> TurnClockSnapshot {
    TurnClockSnapshot::new(
        "scenario:synthetic",
        TimePoint::new(1, 1).unwrap(),
        TimePoint::new(1, 3).unwrap(),
        Some(TimePoint::new(1, 1).unwrap()),
    )
    .unwrap()
}

fn reduce(state: &mut TurnClockSnapshot, event: &LoggedEvent) -> Result<(), String> {
    reduce_clock_event(state, event)
}

fn check(state: &TurnClockSnapshot) -> Result<(), String> {
    validate_clock_state(state)
}

#[test]
fn clock_transition_replays_with_the_same_bundle_identity() {
    let mut store = EventStore::new(initial_clock(), synthetic_bundle()).unwrap();
    store
        .transact("advance-1", 0, vec![advance_clock_event()], reduce, check)
        .unwrap();
    assert_eq!(store.state().current_position().unwrap().opstage(), 2);

    let save = store.save_json().unwrap();
    let loaded = EventStore::<TurnClockSnapshot>::load_json(
        &save,
        &synthetic_bundle(),
        &MigrationRegistry::new(),
        reduce,
        check,
    )
    .unwrap();

    assert_eq!(loaded.state(), store.state());
    assert_eq!(loaded.transactions(), store.transactions());
    assert_eq!(loaded.bundle_identity(), &synthetic_bundle());
    assert_eq!(loaded.save_json().unwrap(), save);
}

#[test]
fn finished_clock_payload_and_invalid_restored_state_fail_closed() {
    let mut store = EventStore::new(initial_clock(), synthetic_bundle()).unwrap();
    let finish = vec![
        advance_clock_event(),
        advance_clock_event(),
        advance_clock_event(),
    ];
    store.transact("finish", 0, finish, reduce, check).unwrap();
    assert!(store.state().current_position().is_none());
    assert!(matches!(
        store.transact(
            "advance-finished",
            1,
            vec![advance_clock_event()],
            reduce,
            check
        ),
        Err(EventLogError::ReducerRejected { .. })
    ));

    let mut payload_store = EventStore::new(initial_clock(), synthetic_bundle()).unwrap();
    let invalid_payload = GameEvent::new("clock.advance", json!({"unexpected": true}));
    assert!(matches!(
        payload_store.transact("bad-payload", 0, vec![invalid_payload], reduce, check),
        Err(EventLogError::ReducerRejected { .. })
    ));
    assert_eq!(payload_store.version(), 0);
    assert!(payload_store.transactions().is_empty());

    let save = EventStore::new(initial_clock(), synthetic_bundle())
        .unwrap()
        .save_json()
        .unwrap();
    let mut invalid_state: Value = serde_json::from_str(&save).unwrap();
    invalid_state["initial_state"]["current"]["opstage"] = json!(4);
    assert!(matches!(
        EventStore::<TurnClockSnapshot>::load_json(
            &invalid_state.to_string(),
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::InvalidSave(_))
    ));
}

#[test]
fn tampered_clock_event_is_rejected_during_replay() {
    let mut store = EventStore::new(initial_clock(), synthetic_bundle()).unwrap();
    store
        .transact("advance-1", 0, vec![advance_clock_event()], reduce, check)
        .unwrap();
    let mut tampered: Value = serde_json::from_str(&store.save_json().unwrap()).unwrap();
    tampered["transactions"][0]["events"][0]["payload"] = json!({"skip": true});

    assert!(matches!(
        EventStore::<TurnClockSnapshot>::load_json(
            &tampered.to_string(),
            &synthetic_bundle(),
            &MigrationRegistry::new(),
            reduce,
            check
        ),
        Err(EventLogError::InvalidSave(_))
    ));
}
