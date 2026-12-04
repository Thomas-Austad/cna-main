//! File-backed save boundary outside the deterministic engine.
//!
//! Saves are immutable generations. A complete generation is published by
//! renaming a fully synced staging directory to a previously unused name.
//! Incomplete staging directories are ignored by readers; earlier generations
//! remain available after an interrupted write.

use std::error::Error;
use std::fmt::{Display, Formatter};
#[cfg(unix)]
use std::fs::File;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cna_clock::event_log::canonical_state_hash;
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
    pub fn commit_json(
        &self,
        version: u64,
        json: &str,
    ) -> Result<CommittedSnapshot, SaveStoreError> {
        self.commit_json_with_checkpoint(version, json, || Ok(()))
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

    fn commit_json_with_checkpoint(
        &self,
        version: u64,
        json: &str,
        before_publish: impl FnOnce() -> io::Result<()>,
    ) -> Result<CommittedSnapshot, SaveStoreError> {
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
                return Ok(existing);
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

        match fs::rename(&staging_directory, &final_directory) {
            Ok(()) => {
                sync_directory(&self.root)
                    .map_err(|error| io_error("syncing save directory entry", error))?;
            }
            Err(error) => {
                if let Some(existing) = read_if_present(&final_directory, version, &digest)? {
                    if existing.json == json {
                        return Ok(existing);
                    }
                    return Err(SaveStoreError::CorruptCommittedSnapshot(
                        "concurrent generation contains different data",
                    ));
                }
                return Err(io_error("publishing complete save", error));
            }
        }

        read_committed_snapshot(&final_directory, version, &digest)
    }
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
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(windows)]
fn sync_directory(_path: &Path) -> io::Result<()> {
    // Stable std APIs do not expose a portable Windows directory-handle flush.
    // The staged file contents are synced before publication.
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn sync_directory(_path: &Path) -> io::Result<()> {
    Ok(())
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
    ) -> Result<CommittedSnapshot, SaveStoreError> {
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

        assert_eq!(saved.version(), loaded_snapshot.version());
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
        let interrupted = repo.commit_json_with_checkpoint(new_store.version(), &new_json, || {
            Err(io::Error::other("simulated process interruption"))
        });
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
        fs::write(saved.directory().join(SNAPSHOT_FILE), b"{").unwrap();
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
        fs::write(&outside, saved.json()).unwrap();
        fs::remove_file(saved.directory().join(SNAPSHOT_FILE)).unwrap();
        symlink(outside, saved.directory().join(SNAPSHOT_FILE)).unwrap();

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
}
