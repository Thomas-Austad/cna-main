use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use cna_clock::event_log::{
    BundleIdentity, EventLogError, EventStore, GameEvent, LoggedEvent, MigrationRegistry,
    SAVE_SCHEMA_VERSION,
};
use cna_runtime::{
    FileSaveRepository, SaveMigrationError, publish_migrated_save, read_legacy_save,
    validate_legacy_save,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SCHEMA_ONE_SAVE: &str =
    include_str!("../../engine/tests/fixtures/save-schema-v1-counter.json");
static NEXT_TEMP_DIRECTORY: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CounterState {
    value: i64,
}

struct TempDirectory(std::path::PathBuf);

impl TempDirectory {
    fn new() -> Self {
        let sequence = NEXT_TEMP_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cna-save-migration-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create isolated migration test directory");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn synthetic_bundle() -> BundleIdentity {
    BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))
        .expect("valid synthetic bundle identity")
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
    Ok(())
}

fn check(state: &CounterState) -> Result<(), String> {
    if state.value < 0 {
        Err("counter must be nonnegative".to_owned())
    } else {
        Ok(())
    }
}

fn migrations() -> MigrationRegistry {
    let mut registry = MigrationRegistry::new();
    registry.register(1, migrate_v1_to_v2).unwrap();
    registry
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

fn apply_migration(input: &str, bundle: &BundleIdentity) -> cna_runtime::ValidatedLegacySave {
    validate_legacy_save::<CounterState, _, _>(
        read_legacy_save(input).unwrap(),
        bundle,
        &migrations(),
        reduce,
        check,
    )
    .unwrap()
}

fn generation_count(root: &std::path::Path) -> usize {
    fs::read_dir(root)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("save-"))
        .count()
}

#[test]
fn file_migration_reads_validates_then_publishes_without_replacing_source() {
    let temp = TempDirectory::new();
    let source_path = temp.path().join("legacy-save.json");
    let repository_path = temp.path().join("repository");
    fs::create_dir(&repository_path).unwrap();
    fs::write(&source_path, SCHEMA_ONE_SAVE).unwrap();
    let original_source = fs::read(&source_path).unwrap();

    let repository = FileSaveRepository::new(&repository_path).unwrap();
    let migrated = apply_migration(source_path.to_str().unwrap(), &synthetic_bundle());
    assert_eq!(migrated.version(), 2);
    assert_eq!(migrated.report().source_schema_version(), 1);
    assert_eq!(
        migrated.report().target_schema_version(),
        SAVE_SCHEMA_VERSION
    );
    assert_eq!(migrated.report().event_version(), 2);
    assert_eq!(
        migrated.report().source_save_digest(),
        "sha256:a6669ac09160800652a15c9970510783395d3f39520a1697f618825f1c702e53"
    );

    let published = publish_migrated_save(&repository, migrated).unwrap();
    assert_eq!(published.commit().snapshot().version(), 2);
    assert_eq!(
        published.report().migrated_save_digest(),
        published.commit().snapshot().digest()
    );
    assert_eq!(fs::read(&source_path).unwrap(), original_source);
    assert_eq!(generation_count(&repository_path), 1);

    let latest = repository.load_latest_json().unwrap();
    assert_eq!(latest, *published.commit().snapshot());
    let reopened = EventStore::<CounterState>::load_json(
        latest.json(),
        &synthetic_bundle(),
        &MigrationRegistry::new(),
        reduce,
        check,
    )
    .unwrap();
    assert_eq!(reopened.state().value, 6);
    assert_eq!(reopened.version(), 2);
    assert_eq!(reopened.transactions().len(), 2);

    let valid_snapshot = latest;
    let mut corrupt: Value = serde_json::from_str(SCHEMA_ONE_SAVE).unwrap();
    corrupt["transactions"][1]["events"][0]["payload"]["amount"] = json!(40);
    let corrupt_json = serde_json::to_string(&corrupt).unwrap();
    fs::write(&source_path, &corrupt_json).unwrap();
    let corrupt_bytes = fs::read(&source_path).unwrap();
    let invalid = validate_legacy_save::<CounterState, _, _>(
        read_legacy_save(&source_path).unwrap(),
        &synthetic_bundle(),
        &migrations(),
        reduce,
        check,
    );
    assert!(matches!(
        invalid,
        Err(SaveMigrationError::Event(EventLogError::InvalidSave(_)))
    ));
    assert_eq!(fs::read(&source_path).unwrap(), corrupt_bytes);
    assert_eq!(repository.load_latest_json().unwrap(), valid_snapshot);
    assert_eq!(generation_count(&repository_path), 1);

    let mut future: Value = serde_json::from_str(SCHEMA_ONE_SAVE).unwrap();
    future["schema_version"] = json!(SAVE_SCHEMA_VERSION + 1);
    let future_json = serde_json::to_string(&future).unwrap();
    fs::write(&source_path, &future_json).unwrap();
    let future_bytes = fs::read(&source_path).unwrap();
    let unsupported = validate_legacy_save::<CounterState, _, _>(
        read_legacy_save(&source_path).unwrap(),
        &synthetic_bundle(),
        &migrations(),
        reduce,
        check,
    );
    assert!(matches!(
        unsupported,
        Err(SaveMigrationError::Event(EventLogError::FutureSchema(_)))
    ));
    assert_eq!(fs::read(&source_path).unwrap(), future_bytes);
    assert_eq!(repository.load_latest_json().unwrap(), valid_snapshot);
    assert_eq!(generation_count(&repository_path), 1);

    fs::write(&source_path, SCHEMA_ONE_SAVE).unwrap();
    let missing_migration = validate_legacy_save::<CounterState, _, _>(
        read_legacy_save(&source_path).unwrap(),
        &synthetic_bundle(),
        &MigrationRegistry::new(),
        reduce,
        check,
    );
    assert!(matches!(
        missing_migration,
        Err(SaveMigrationError::Event(EventLogError::MissingMigration(
            1
        )))
    ));
    assert_eq!(fs::read(&source_path).unwrap(), SCHEMA_ONE_SAVE.as_bytes());
    assert_eq!(repository.load_latest_json().unwrap(), valid_snapshot);
    assert_eq!(generation_count(&repository_path), 1);
}

#[test]
fn migration_publication_rejects_divergent_or_newer_repository_versions() {
    let bundle = synthetic_bundle();
    let temp = TempDirectory::new();
    let source_path = temp.path().join("legacy-save.json");
    fs::write(&source_path, SCHEMA_ONE_SAVE).unwrap();

    let conflict_path = temp.path().join("conflict-repository");
    fs::create_dir(&conflict_path).unwrap();
    let conflict_repository = FileSaveRepository::new(&conflict_path).unwrap();
    let mut divergent = EventStore::new(CounterState { value: 0 }, bundle.clone()).unwrap();
    divergent
        .transact(
            "other-a",
            0,
            vec![GameEvent::new("add", json!({"amount": 1}))],
            reduce,
            check,
        )
        .unwrap();
    divergent
        .transact(
            "other-b",
            1,
            vec![GameEvent::new("add", json!({"amount": 4}))],
            reduce,
            check,
        )
        .unwrap();
    let prior = conflict_repository
        .commit_json(divergent.version(), &divergent.save_json().unwrap())
        .unwrap()
        .snapshot()
        .clone();
    let migrated = apply_migration(source_path.to_str().unwrap(), &bundle);
    assert!(matches!(
        publish_migrated_save(&conflict_repository, migrated),
        Err(SaveMigrationError::ExistingVersionConflict { version: 2 })
    ));
    assert_eq!(conflict_repository.load_latest_json().unwrap(), prior);
    assert_eq!(generation_count(&conflict_path), 1);

    let newer_path = temp.path().join("newer-repository");
    fs::create_dir(&newer_path).unwrap();
    let newer_repository = FileSaveRepository::new(&newer_path).unwrap();
    let mut newer = EventStore::new(CounterState { value: 0 }, bundle.clone()).unwrap();
    for index in 0..3 {
        newer
            .transact(
                format!("newer-{index}"),
                newer.version(),
                vec![GameEvent::new("add", json!({"amount": 1}))],
                reduce,
                check,
            )
            .unwrap();
    }
    let newer_prior = newer_repository
        .commit_json(newer.version(), &newer.save_json().unwrap())
        .unwrap()
        .snapshot()
        .clone();
    let migrated = apply_migration(source_path.to_str().unwrap(), &bundle);
    assert!(matches!(
        publish_migrated_save(&newer_repository, migrated),
        Err(SaveMigrationError::StaleRepositoryVersion {
            existing: 3,
            migrated: 2
        })
    ));
    assert_eq!(newer_repository.load_latest_json().unwrap(), newer_prior);
    assert_eq!(generation_count(&newer_path), 1);
}

#[test]
fn legacy_reader_rejects_symlink_and_directory_sources() {
    let temp = TempDirectory::new();
    let directory_path = temp.path().join("not-a-save");
    fs::create_dir(&directory_path).unwrap();
    assert!(matches!(
        read_legacy_save(&directory_path),
        Err(SaveMigrationError::Storage(_))
    ));

    #[cfg(unix)]
    {
        let target = temp.path().join("target.json");
        fs::write(&target, SCHEMA_ONE_SAVE).unwrap();
        let link = temp.path().join("link.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(matches!(
            read_legacy_save(link),
            Err(SaveMigrationError::Storage(_))
        ));
    }
}
