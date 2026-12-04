use std::error::Error;
use std::fs;
use std::path::PathBuf;

use cna_clock::TimePoint;
use cna_clock::clock_state::{
    TurnClockSnapshot, advance_clock_event, reduce_clock_event, validate_clock_state,
};
use cna_clock::event_log::{BundleIdentity, EventStore, MigrationRegistry};
use cna_runtime::FileSaveRepository;

fn main() -> Result<(), Box<dyn Error>> {
    let argument = std::env::args().nth(1);
    if argument.as_deref() != Some("--self-test") {
        eprintln!("usage: cna-headless --self-test");
        std::process::exit(2);
    }

    let root = self_test_directory();
    fs::create_dir(&root)?;
    let result = run_synthetic_round_trip(&root);
    let cleanup = fs::remove_dir_all(&root);
    result?;
    cleanup?;
    println!("headless synthetic save/replay passed");
    Ok(())
}

fn self_test_directory() -> PathBuf {
    std::env::temp_dir().join(format!("cna-headless-self-test-{}", std::process::id()))
}

fn run_synthetic_round_trip(root: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))?;
    let initial = TurnClockSnapshot::new(
        "scenario:headless-synthetic",
        TimePoint::new(1, 1)?,
        TimePoint::new(1, 3)?,
        Some(TimePoint::new(1, 1)?),
    )?;
    let mut store = EventStore::new(initial, bundle.clone())?;
    store.transact(
        "headless-advance",
        0,
        vec![advance_clock_event()],
        reduce_clock_event,
        validate_clock_state,
    )?;

    let repository = FileSaveRepository::new(root)?;
    let json = store.save_json()?;
    repository.commit_json(store.version(), &json)?;
    let snapshot = repository.load_latest_json()?;
    let recovered = EventStore::<TurnClockSnapshot>::load_json(
        snapshot.json(),
        &bundle,
        &MigrationRegistry::new(),
        reduce_clock_event,
        validate_clock_state,
    )?;
    if recovered.state() != store.state()
        || recovered.transactions() != store.transactions()
        || recovered.bundle_identity() != &bundle
    {
        return Err("headless save/replay diverged".into());
    }
    Ok(())
}
