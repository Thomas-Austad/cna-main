//! Deterministic, in-memory event transactions and save/replay primitives.
//!
//! This module is domain-neutral: callers supply their own initial state,
//! events, reducer, and invariant check. It performs no file, network, clock,
//! UI, or game-rule access. Persistence is exposed as a JSON string so that a
//! later storage layer can own filesystem policy.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter, Write as FmtWrite};
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const SAVE_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventLogError {
    InvalidRequestId,
    EmptyTransaction,
    InvalidEventType,
    RequestIdConflict(String),
    VersionConflict { expected: u64, actual: u64 },
    VersionOverflow,
    EventSequenceOverflow,
    ReducerRejected { sequence: u64, message: String },
    InvariantRejected(String),
    Serialization(String),
    InvalidSave(String),
    InvalidBundleIdentity(String),
    BundleIdentityMismatch { saved: String, expected: String },
    MissingMigration(u32),
    FutureSchema(u32),
    DuplicateMigration(u32),
}

impl Display for EventLogError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequestId => {
                write!(
                    formatter,
                    "request id must be non-empty and have no edge whitespace"
                )
            }
            Self::EmptyTransaction => {
                write!(formatter, "transaction must contain at least one event")
            }
            Self::InvalidEventType => {
                write!(
                    formatter,
                    "event type must be non-empty and have no edge whitespace"
                )
            }
            Self::RequestIdConflict(request_id) => {
                write!(
                    formatter,
                    "request id {request_id:?} was already used for different events"
                )
            }
            Self::VersionConflict { expected, actual } => write!(
                formatter,
                "stale expected version {expected}; current version is {actual}"
            ),
            Self::VersionOverflow => write!(formatter, "transaction version overflow"),
            Self::EventSequenceOverflow => write!(formatter, "event sequence overflow"),
            Self::ReducerRejected { sequence, message } => {
                write!(formatter, "reducer rejected event {sequence}: {message}")
            }
            Self::InvariantRejected(message) => {
                write!(formatter, "state invariant rejected transaction: {message}")
            }
            Self::Serialization(message) => write!(formatter, "serialization failed: {message}"),
            Self::InvalidSave(message) => write!(formatter, "invalid save: {message}"),
            Self::InvalidBundleIdentity(message) => {
                write!(formatter, "invalid content bundle identity: {message}")
            }
            Self::BundleIdentityMismatch { saved, expected } => write!(
                formatter,
                "save is bound to bundle {saved}, but the expected bundle is {expected}"
            ),
            Self::MissingMigration(version) => {
                write!(formatter, "no migration registered from schema {version}")
            }
            Self::FutureSchema(version) => write!(
                formatter,
                "save schema {version} is newer than supported schema {SAVE_SCHEMA_VERSION}"
            ),
            Self::DuplicateMigration(version) => {
                write!(
                    formatter,
                    "migration from schema {version} is already registered"
                )
            }
        }
    }
}

impl Error for EventLogError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameEvent {
    pub event_type: String,
    pub payload: Value,
}

impl GameEvent {
    pub fn new(event_type: impl Into<String>, payload: Value) -> Self {
        Self {
            event_type: event_type.into(),
            payload,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoggedEvent {
    pub sequence: u64,
    pub event_type: String,
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionRecord {
    pub version: u64,
    pub request_id: String,
    pub events: Vec<LoggedEvent>,
    pub state_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionReceipt {
    pub version: u64,
    pub first_event_sequence: u64,
    pub last_event_sequence: u64,
    pub state_hash: String,
    pub duplicate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleSourcePin {
    commit: String,
    tree: String,
}

#[derive(Debug, Serialize)]
struct BundleIdentityPayload {
    bundle_schema_version: u32,
    content_sha256: String,
    source_pin: BundleSourcePin,
}

#[derive(Debug, Deserialize)]
struct BundleManifestIdentity {
    bundle_schema_version: u32,
    content_sha256: String,
    source_pin: BundleSourcePin,
    bundle_id: String,
}

/// Self-consistent identity fields produced by the tracked content-bundle manifest.
/// The caller must pass a manifest after the source/bundle validator has succeeded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleIdentity {
    bundle_schema_version: u32,
    content_sha256: String,
    source_pin: BundleSourcePin,
    bundle_id: String,
}

impl BundleIdentity {
    pub fn from_components(
        bundle_schema_version: u32,
        content_sha256: impl Into<String>,
        source_commit: impl Into<String>,
        source_tree: impl Into<String>,
    ) -> Result<Self, EventLogError> {
        let content_sha256 = content_sha256.into();
        let source_pin = BundleSourcePin {
            commit: source_commit.into(),
            tree: source_tree.into(),
        };
        if bundle_schema_version == 0 {
            return Err(EventLogError::InvalidBundleIdentity(
                "bundle schema version must be positive".to_owned(),
            ));
        }
        if !is_lower_hex(&content_sha256, 64) {
            return Err(EventLogError::InvalidBundleIdentity(
                "content_sha256 must be 64 lowercase hexadecimal characters".to_owned(),
            ));
        }
        if !is_lower_hex(&source_pin.commit, 40) || !is_lower_hex(&source_pin.tree, 40) {
            return Err(EventLogError::InvalidBundleIdentity(
                "source pin commit and tree must each be 40 lowercase hexadecimal characters"
                    .to_owned(),
            ));
        }
        let payload = BundleIdentityPayload {
            bundle_schema_version,
            content_sha256: content_sha256.clone(),
            source_pin: source_pin.clone(),
        };
        let bundle_id = canonical_state_hash(&payload)?;
        Ok(Self {
            bundle_schema_version,
            content_sha256,
            source_pin,
            bundle_id,
        })
    }

    /// Extract and recalculate the identity fields from a content-bundle manifest.
    /// This does not validate the manifest's file list; run the tracked content-bundle
    /// validator before supplying the manifest to the engine.
    pub fn from_manifest_json(input: &str) -> Result<Self, EventLogError> {
        let manifest: BundleManifestIdentity =
            serde_json::from_str(input).map_err(serialization_error)?;
        let identity = Self::from_components(
            manifest.bundle_schema_version,
            manifest.content_sha256,
            manifest.source_pin.commit,
            manifest.source_pin.tree,
        )?;
        if manifest.bundle_id != identity.bundle_id {
            return Err(EventLogError::InvalidBundleIdentity(
                "bundle_id does not match canonical identity fields".to_owned(),
            ));
        }
        Ok(identity)
    }

    pub fn validate(&self) -> Result<(), EventLogError> {
        let expected = Self::from_components(
            self.bundle_schema_version,
            self.content_sha256.clone(),
            self.source_pin.commit.clone(),
            self.source_pin.tree.clone(),
        )?;
        if expected != *self {
            return Err(EventLogError::InvalidBundleIdentity(
                "bundle_id does not match canonical identity fields".to_owned(),
            ));
        }
        Ok(())
    }

    pub const fn bundle_schema_version(&self) -> u32 {
        self.bundle_schema_version
    }

    pub fn content_sha256(&self) -> &str {
        &self.content_sha256
    }

    pub fn source_commit(&self) -> &str {
        &self.source_pin.commit
    }

    pub fn source_tree(&self) -> &str {
        &self.source_pin.tree
    }

    pub fn bundle_id(&self) -> &str {
        &self.bundle_id
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveFile {
    schema_version: u32,
    bundle_identity: BundleIdentity,
    version: u64,
    next_event_sequence: u64,
    initial_state: Value,
    state: Value,
    transactions: Vec<TransactionRecord>,
    state_hash: String,
}

#[derive(Debug, Clone)]
pub struct EventStore<S> {
    bundle_identity: BundleIdentity,
    initial_state: S,
    state: S,
    transactions: Vec<TransactionRecord>,
    version: u64,
    next_event_sequence: u64,
    request_versions: BTreeMap<String, usize>,
}

impl<S> EventStore<S>
where
    S: Clone + Serialize,
{
    pub fn new(initial_state: S, bundle_identity: BundleIdentity) -> Result<Self, EventLogError> {
        bundle_identity.validate()?;
        Ok(Self {
            bundle_identity,
            initial_state: initial_state.clone(),
            state: initial_state,
            transactions: Vec::new(),
            version: 0,
            next_event_sequence: 1,
            request_versions: BTreeMap::new(),
        })
    }

    pub fn bundle_identity(&self) -> &BundleIdentity {
        &self.bundle_identity
    }

    pub fn state(&self) -> &S {
        &self.state
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn next_event_sequence(&self) -> u64 {
        self.next_event_sequence
    }

    pub fn transactions(&self) -> &[TransactionRecord] {
        &self.transactions
    }

    pub fn state_hash(&self) -> Result<String, EventLogError> {
        canonical_state_hash(&self.state)
    }

    /// Apply a group atomically. The caller-supplied reducer and invariant check
    /// should be pure with respect to data outside the candidate state.
    pub fn transact<Apply, Check>(
        &mut self,
        request_id: impl Into<String>,
        expected_version: u64,
        events: Vec<GameEvent>,
        mut apply: Apply,
        mut check: Check,
    ) -> Result<TransactionReceipt, EventLogError>
    where
        Apply: FnMut(&mut S, &LoggedEvent) -> Result<(), String>,
        Check: FnMut(&S) -> Result<(), String>,
    {
        let request_id = request_id.into();
        validate_request_id(&request_id)?;
        if events.is_empty() {
            return Err(EventLogError::EmptyTransaction);
        }
        for event in &events {
            validate_event_type(&event.event_type)?;
        }

        if let Some(index) = self.request_versions.get(&request_id) {
            let original = &self.transactions[*index];
            let same_request = original.events.len() == events.len()
                && original
                    .events
                    .iter()
                    .zip(&events)
                    .all(|(logged, requested)| {
                        logged.event_type == requested.event_type
                            && logged.payload == requested.payload
                    });
            if !same_request {
                return Err(EventLogError::RequestIdConflict(request_id));
            }
            return Ok(receipt(original, true));
        }

        if expected_version != self.version {
            return Err(EventLogError::VersionConflict {
                expected: expected_version,
                actual: self.version,
            });
        }
        let next_version = self
            .version
            .checked_add(1)
            .ok_or(EventLogError::VersionOverflow)?;

        let mut candidate = self.state.clone();
        let mut next_sequence = self.next_event_sequence;
        let mut staged = Vec::with_capacity(events.len());
        for event in events {
            let sequence = next_sequence;
            next_sequence = next_sequence
                .checked_add(1)
                .ok_or(EventLogError::EventSequenceOverflow)?;
            let logged = LoggedEvent {
                sequence,
                event_type: event.event_type,
                payload: event.payload,
            };
            apply(&mut candidate, &logged)
                .map_err(|message| EventLogError::ReducerRejected { sequence, message })?;
            staged.push(logged);
        }
        check(&candidate).map_err(EventLogError::InvariantRejected)?;

        let state_hash = canonical_state_hash(&candidate)?;
        let record = TransactionRecord {
            version: next_version,
            request_id: request_id.clone(),
            events: staged,
            state_hash: state_hash.clone(),
        };
        let result = receipt(&record, false);

        self.state = candidate;
        self.version = next_version;
        self.next_event_sequence = next_sequence;
        self.request_versions
            .insert(request_id, self.transactions.len());
        self.transactions.push(record);
        Ok(result)
    }

    /// Serialize a versioned, deterministic save representation in memory.
    pub fn save_json(&self) -> Result<String, EventLogError> {
        let save = SaveFile {
            schema_version: SAVE_SCHEMA_VERSION,
            bundle_identity: self.bundle_identity.clone(),
            version: self.version,
            next_event_sequence: self.next_event_sequence,
            initial_state: to_canonical_value(&self.initial_state)?,
            state: to_canonical_value(&self.state)?,
            transactions: self.transactions.clone(),
            state_hash: self.state_hash()?,
        };
        let value = to_canonical_value(&save)?;
        serde_json::to_string(&value).map_err(serialization_error)
    }
}

impl<S> EventStore<S>
where
    S: Clone + Serialize + DeserializeOwned,
{
    /// Load by replaying every transaction from the saved initial state. No
    /// stored state is trusted until it matches the replayed state and hashes.
    pub fn load_json<Apply, Check>(
        input: &str,
        expected_bundle_identity: &BundleIdentity,
        migrations: &MigrationRegistry,
        mut apply: Apply,
        mut check: Check,
    ) -> Result<Self, EventLogError>
    where
        Apply: FnMut(&mut S, &LoggedEvent) -> Result<(), String>,
        Check: FnMut(&S) -> Result<(), String>,
    {
        expected_bundle_identity.validate()?;
        let raw: Value = serde_json::from_str(input).map_err(serialization_error)?;
        let schema_version = raw
            .get("schema_version")
            .and_then(Value::as_u64)
            .ok_or_else(|| EventLogError::InvalidSave("missing schema_version".to_owned()))?;
        let schema_version = u32::try_from(schema_version).map_err(|_| {
            EventLogError::InvalidSave("schema_version is outside the supported range".to_owned())
        })?;
        let migrated =
            migrations.migrate_to_current(raw, schema_version, expected_bundle_identity)?;
        let save: SaveFile = serde_json::from_value(migrated).map_err(serialization_error)?;
        save.bundle_identity.validate()?;
        if save.bundle_identity != *expected_bundle_identity {
            return Err(EventLogError::BundleIdentityMismatch {
                saved: save.bundle_identity.bundle_id.clone(),
                expected: expected_bundle_identity.bundle_id.clone(),
            });
        }
        let initial_state: S =
            serde_json::from_value(save.initial_state).map_err(serialization_error)?;
        check(&initial_state).map_err(|message| {
            EventLogError::InvalidSave(format!("initial state invariant failed: {message}"))
        })?;
        let saved_state: S = serde_json::from_value(save.state).map_err(serialization_error)?;
        let mut store = Self::new(initial_state, save.bundle_identity.clone())?;

        for record in save.transactions {
            let expected_version = store
                .version
                .checked_add(1)
                .ok_or_else(|| EventLogError::InvalidSave("version overflow".to_owned()))?;
            if record.version != expected_version {
                return Err(EventLogError::InvalidSave(format!(
                    "expected transaction version {expected_version}, found {}",
                    record.version
                )));
            }
            if record.events.is_empty() {
                return Err(EventLogError::InvalidSave(format!(
                    "transaction {} has no events",
                    record.version
                )));
            }

            let mut expected_sequence = store.next_event_sequence;
            let mut events = Vec::with_capacity(record.events.len());
            for event in &record.events {
                if event.sequence != expected_sequence {
                    return Err(EventLogError::InvalidSave(format!(
                        "expected event sequence {expected_sequence}, found {}",
                        event.sequence
                    )));
                }
                expected_sequence = expected_sequence.checked_add(1).ok_or_else(|| {
                    EventLogError::InvalidSave("event sequence overflow".to_owned())
                })?;
                validate_event_type(&event.event_type)
                    .map_err(|error| EventLogError::InvalidSave(error.to_string()))?;
                events.push(GameEvent::new(
                    event.event_type.clone(),
                    event.payload.clone(),
                ));
            }

            let replayed_receipt = store
                .transact(
                    record.request_id.clone(),
                    store.version,
                    events,
                    &mut apply,
                    &mut check,
                )
                .map_err(|error| EventLogError::InvalidSave(format!("replay rejected: {error}")))?;
            let replayed_record = store.transactions.last().ok_or_else(|| {
                EventLogError::InvalidSave("replay produced no transaction record".to_owned())
            })?;
            if replayed_receipt.state_hash != record.state_hash || replayed_record != &record {
                return Err(EventLogError::InvalidSave(format!(
                    "transaction {} does not match deterministic replay",
                    record.version
                )));
            }
        }

        if store.version != save.version {
            return Err(EventLogError::InvalidSave(format!(
                "saved version {} differs from replayed version {}",
                save.version, store.version
            )));
        }
        if store.next_event_sequence != save.next_event_sequence {
            return Err(EventLogError::InvalidSave(format!(
                "saved next event sequence {} differs from replayed sequence {}",
                save.next_event_sequence, store.next_event_sequence
            )));
        }
        if canonical_json_bytes(&store.state)? != canonical_json_bytes(&saved_state)? {
            return Err(EventLogError::InvalidSave(
                "saved state differs from deterministic replay".to_owned(),
            ));
        }
        if store.state_hash()? != save.state_hash {
            return Err(EventLogError::InvalidSave(
                "saved state hash differs from deterministic replay".to_owned(),
            ));
        }
        Ok(store)
    }
}

pub type MigrationFn = Arc<dyn Fn(Value, &BundleIdentity) -> Result<Value, String> + Send + Sync>;

#[derive(Default, Clone)]
pub struct MigrationRegistry {
    steps: BTreeMap<u32, MigrationFn>,
}

impl std::fmt::Debug for MigrationRegistry {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MigrationRegistry")
            .field("from_versions", &self.steps.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl MigrationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one deterministic step from schema N to N+1.
    pub fn register<F>(&mut self, from_version: u32, migration: F) -> Result<(), EventLogError>
    where
        F: Fn(Value, &BundleIdentity) -> Result<Value, String> + Send + Sync + 'static,
    {
        if from_version >= SAVE_SCHEMA_VERSION {
            return Err(EventLogError::InvalidSave(format!(
                "migration source {from_version} must precede current schema {SAVE_SCHEMA_VERSION}"
            )));
        }
        if self.steps.contains_key(&from_version) {
            return Err(EventLogError::DuplicateMigration(from_version));
        }
        self.steps.insert(from_version, Arc::new(migration));
        Ok(())
    }

    fn migrate_to_current(
        &self,
        mut value: Value,
        from_version: u32,
        expected_bundle_identity: &BundleIdentity,
    ) -> Result<Value, EventLogError> {
        if from_version > SAVE_SCHEMA_VERSION {
            return Err(EventLogError::FutureSchema(from_version));
        }
        let encoded_version = value
            .get("schema_version")
            .and_then(Value::as_u64)
            .and_then(|version| u32::try_from(version).ok());
        if encoded_version != Some(from_version) {
            return Err(EventLogError::InvalidSave(
                "schema_version does not match migration input".to_owned(),
            ));
        }
        let mut current = from_version;
        while current < SAVE_SCHEMA_VERSION {
            let migration = self
                .steps
                .get(&current)
                .ok_or(EventLogError::MissingMigration(current))?;
            value = migration(value, expected_bundle_identity).map_err(|message| {
                EventLogError::InvalidSave(format!(
                    "migration from schema {current} failed: {message}"
                ))
            })?;
            current = current
                .checked_add(1)
                .ok_or_else(|| EventLogError::InvalidSave("schema overflow".to_owned()))?;
            let output_version = value
                .get("schema_version")
                .and_then(Value::as_u64)
                .and_then(|version| u32::try_from(version).ok());
            if output_version != Some(current) {
                return Err(EventLogError::InvalidSave(format!(
                    "migration from schema {} must produce schema {current}",
                    current - 1
                )));
            }
        }
        Ok(value)
    }
}

/// SHA-256 over deterministic JSON serialization of a state value.
pub fn canonical_state_hash<S: Serialize>(state: &S) -> Result<String, EventLogError> {
    let bytes = canonical_json_bytes(state)?;
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(7 + digest.len() * 2);
    output.push_str("sha256:");
    for byte in digest {
        write!(&mut output, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Ok(output)
}

fn canonical_json_bytes<S: Serialize>(value: &S) -> Result<Vec<u8>, EventLogError> {
    let canonical = to_canonical_value(value)?;
    serde_json::to_vec(&canonical).map_err(serialization_error)
}

fn to_canonical_value<S: Serialize>(value: &S) -> Result<Value, EventLogError> {
    let mut value = serde_json::to_value(value).map_err(serialization_error)?;
    canonicalize(&mut value);
    Ok(value)
}

fn canonicalize(value: &mut Value) {
    match value {
        Value::Array(values) => {
            for value in values {
                canonicalize(value);
            }
        }
        Value::Object(object) => {
            for value in object.values_mut() {
                canonicalize(value);
            }
            // serde_json currently stores object keys in sorted order. Rebuild
            // explicitly so the canonicalization contract remains visible.
            let sorted = std::mem::take(object)
                .into_iter()
                .collect::<BTreeMap<_, _>>();
            object.extend(sorted);
        }
        _ => {}
    }
}

fn validate_request_id(request_id: &str) -> Result<(), EventLogError> {
    if request_id.trim().is_empty() || request_id.trim() != request_id {
        Err(EventLogError::InvalidRequestId)
    } else {
        Ok(())
    }
}

fn validate_event_type(event_type: &str) -> Result<(), EventLogError> {
    if event_type.trim().is_empty() || event_type.trim() != event_type {
        Err(EventLogError::InvalidEventType)
    } else {
        Ok(())
    }
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn receipt(record: &TransactionRecord, duplicate: bool) -> TransactionReceipt {
    TransactionReceipt {
        version: record.version,
        first_event_sequence: record.events[0].sequence,
        last_event_sequence: record.events[record.events.len() - 1].sequence,
        state_hash: record.state_hash.clone(),
        duplicate,
    }
}

fn serialization_error(error: impl Display) -> EventLogError {
    EventLogError::Serialization(error.to_string())
}
