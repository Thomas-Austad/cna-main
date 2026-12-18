use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use cna_clock::event_log::{BundleIdentity, EventStore, canonical_state_hash};
use cna_runtime::phase_command::{
    OpaquePhaseId, PhaseCommand, PhaseState, PhaseTransitionMachine, apply_phase_command,
    load_phase_state,
};
use cna_runtime::{
    CommandPublication, DurableEventStore, FileSaveRepository, run_headless_transaction_self_test,
};
use serde::Serialize;

mod session_cli;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [argument] if argument == "--self-test" => run_self_test(),
        [argument] if argument == "--help" || argument == "-h" => {
            print_usage();
            Ok(())
        }
        [command, rest @ ..] if command == "phase" => run_phase_command(rest),
        [command, rest @ ..] if command == "session" => session_cli::run(rest),
        _ => {
            print_usage();
            std::process::exit(2);
        }
    }
}

fn run_self_test() -> Result<(), Box<dyn Error>> {
    let root = self_test_directory();
    fs::create_dir(&root)?;
    let result = run_headless_transaction_self_test(&root);
    let cleanup = fs::remove_dir_all(&root);
    result?;
    cleanup?;
    println!(
        "headless command/phase/inventory/formation/placement/cross-system/save/replay transaction boundary passed"
    );
    Ok(())
}

fn self_test_directory() -> PathBuf {
    std::env::temp_dir().join(format!("cna-headless-self-test-{}", std::process::id()))
}

#[derive(Debug)]
struct CliPhaseMachine {
    identity: String,
    fingerprint: String,
    phases: BTreeSet<OpaquePhaseId>,
    transitions: BTreeSet<(OpaquePhaseId, OpaquePhaseId)>,
}

#[derive(Serialize)]
struct MachineDescription {
    protocol_version: u32,
    phases: Vec<OpaquePhaseId>,
    transitions: Vec<(OpaquePhaseId, OpaquePhaseId)>,
}

impl CliPhaseMachine {
    fn new(raw_phases: &[String], raw_transitions: &[String]) -> Result<Self, io::Error> {
        if raw_phases.is_empty() {
            return Err(invalid_input("at least one --phase is required"));
        }

        let mut phases = BTreeSet::new();
        for raw_phase in raw_phases {
            let phase = parse_phase_id(raw_phase)?;
            if !phases.insert(phase) {
                return Err(invalid_input(format!(
                    "duplicate phase identifier {raw_phase:?}"
                )));
            }
        }

        let mut transitions = BTreeSet::new();
        for raw_transition in raw_transitions {
            let (from, to) = parse_transition(raw_transition)?;
            if !phases.contains(&from) || !phases.contains(&to) {
                return Err(invalid_input(format!(
                    "transition {raw_transition:?} references a phase not listed with --phase"
                )));
            }
            if !transitions.insert((from, to)) {
                return Err(invalid_input(format!(
                    "duplicate transition {raw_transition:?}"
                )));
            }
        }

        let description = MachineDescription {
            protocol_version: 1,
            phases: phases.iter().cloned().collect(),
            transitions: transitions.iter().cloned().collect(),
        };
        let fingerprint =
            canonical_state_hash(&description).map_err(|error| invalid_input(error.to_string()))?;
        let identity = format!("headless-phase-policy/v1/{fingerprint}");

        Ok(Self {
            identity,
            fingerprint,
            phases,
            transitions,
        })
    }

    fn bundle_identity(&self) -> Result<BundleIdentity, cna_clock::event_log::EventLogError> {
        // These zeroed source-pin fields identify this caller-defined CLI
        // protocol as synthetic. They are not a CNA content-bundle identity.
        let content_sha256 = self
            .fingerprint
            .strip_prefix("sha256:")
            .expect("canonical state hash has the SHA-256 prefix")
            .to_owned();
        BundleIdentity::from_components(1, content_sha256, "0".repeat(40), "0".repeat(40))
    }
}

impl PhaseTransitionMachine for CliPhaseMachine {
    fn identity(&self) -> &str {
        &self.identity
    }

    fn contains_phase(&self, phase: &OpaquePhaseId) -> bool {
        self.phases.contains(phase)
    }

    fn allows_transition(&self, from: &OpaquePhaseId, to: &OpaquePhaseId) -> bool {
        self.transitions.contains(&(from.clone(), to.clone()))
    }
}

struct PhaseArguments {
    action: String,
    save_dir: PathBuf,
    initial: Option<String>,
    phases: Vec<String>,
    transitions: Vec<String>,
    request_id: Option<String>,
    expected_version: Option<u64>,
    from: Option<String>,
    to: Option<String>,
}

fn run_phase_command(arguments: &[String]) -> Result<(), Box<dyn Error>> {
    let Some(action) = arguments.first() else {
        return Err(invalid_input("phase requires init, open, or advance").into());
    };
    if action == "--help" || action == "-h" {
        print_phase_usage();
        return Ok(());
    }

    let options = parse_phase_arguments(arguments)?;
    if !matches!(options.action.as_str(), "init" | "open" | "advance") {
        return Err(invalid_input(format!(
            "unsupported phase action {:?}; expected init, open, or advance",
            options.action
        ))
        .into());
    }
    validate_action_arguments(&options)?;

    let machine = CliPhaseMachine::new(&options.phases, &options.transitions)?;
    let bundle = machine.bundle_identity()?;

    match options.action.as_str() {
        "init" => initialize_phase_save(&options, &machine, &bundle),
        "open" => open_phase_save(&options, &machine, &bundle),
        "advance" => advance_phase_save(&options, &machine, &bundle),
        _ => unreachable!("phase action was validated"),
    }
}

fn parse_phase_arguments(arguments: &[String]) -> Result<PhaseArguments, io::Error> {
    let action = arguments
        .first()
        .cloned()
        .ok_or_else(|| invalid_input("phase requires init, open, or advance"))?;
    let mut save_dir = None;
    let mut initial = None;
    let mut phases = Vec::new();
    let mut transitions = Vec::new();
    let mut request_id = None;
    let mut expected_version = None;
    let mut from = None;
    let mut to = None;
    let mut index = 1;

    while index < arguments.len() {
        let flag = arguments[index].as_str();
        index += 1;
        match flag {
            "--save-dir" => {
                set_once(
                    &mut save_dir,
                    PathBuf::from(next_value(arguments, &mut index, flag)?),
                    flag,
                )?;
            }
            "--initial" => {
                set_once(&mut initial, next_value(arguments, &mut index, flag)?, flag)?;
            }
            "--phase" => phases.push(next_value(arguments, &mut index, flag)?),
            "--transition" => transitions.push(next_value(arguments, &mut index, flag)?),
            "--request-id" => {
                set_once(
                    &mut request_id,
                    next_value(arguments, &mut index, flag)?,
                    flag,
                )?;
            }
            "--expected-version" => {
                let value = next_value(arguments, &mut index, flag)?;
                let version = value
                    .parse::<u64>()
                    .map_err(|_| invalid_input("--expected-version must be an unsigned integer"))?;
                set_once(&mut expected_version, version, flag)?;
            }
            "--from" => set_once(&mut from, next_value(arguments, &mut index, flag)?, flag)?,
            "--to" => set_once(&mut to, next_value(arguments, &mut index, flag)?, flag)?,
            _ => return Err(invalid_input(format!("unknown phase option {flag:?}"))),
        }
    }

    let save_dir = save_dir.ok_or_else(|| invalid_input("--save-dir is required"))?;
    Ok(PhaseArguments {
        action,
        save_dir,
        initial,
        phases,
        transitions,
        request_id,
        expected_version,
        from,
        to,
    })
}

fn validate_action_arguments(options: &PhaseArguments) -> Result<(), io::Error> {
    match options.action.as_str() {
        "init" => {
            if options.initial.is_none() {
                return Err(invalid_input("phase init requires --initial"));
            }
            if options.request_id.is_some()
                || options.expected_version.is_some()
                || options.from.is_some()
                || options.to.is_some()
            {
                return Err(invalid_input(
                    "phase init does not accept command-only options",
                ));
            }
        }
        "open" => {
            if options.initial.is_some()
                || options.request_id.is_some()
                || options.expected_version.is_some()
                || options.from.is_some()
                || options.to.is_some()
            {
                return Err(invalid_input(
                    "phase open does not accept initial-state or command-only options",
                ));
            }
        }
        "advance" => {
            if options.initial.is_some() {
                return Err(invalid_input("phase advance does not accept --initial"));
            }
            if options.request_id.is_none()
                || options.expected_version.is_none()
                || options.from.is_none()
                || options.to.is_none()
            {
                return Err(invalid_input(
                    "phase advance requires --request-id, --expected-version, --from, and --to",
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

fn initialize_phase_save(
    options: &PhaseArguments,
    machine: &CliPhaseMachine,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    let initial = parse_phase_id(options.initial.as_deref().expect("validated initial phase"))?;
    if !machine.contains_phase(&initial) {
        return Err(invalid_input(format!(
            "initial phase {:?} is not listed with --phase",
            initial.as_str()
        ))
        .into());
    }

    // Initialization requires a new directory and therefore cannot overwrite
    // an existing save or user-selected directory contents.
    fs::create_dir(&options.save_dir)?;
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let store = EventStore::new(PhaseState::new(machine, initial)?, bundle.clone())?;
    let json = store.save_json()?;
    let committed = repository.commit_json(store.version(), &json)?;
    print_phase_status(
        "initialized",
        store.version(),
        store.state(),
        committed.snapshot().digest(),
    )?;
    Ok(())
}

fn open_phase_save(
    options: &PhaseArguments,
    machine: &CliPhaseMachine,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    let (store, snapshot) = load_phase_save(&options.save_dir, machine, bundle)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    print_phase_status(
        "opened",
        store.store().version(),
        store.store().state(),
        snapshot.digest(),
    )?;
    Ok(())
}

fn advance_phase_save(
    options: &PhaseArguments,
    machine: &CliPhaseMachine,
    bundle: &BundleIdentity,
) -> Result<(), Box<dyn Error>> {
    let (mut store, _) = load_phase_save(&options.save_dir, machine, bundle)?;
    let from = parse_phase_id(options.from.as_deref().expect("validated source phase"))?;
    let to = parse_phase_id(options.to.as_deref().expect("validated target phase"))?;
    let request_id = options.request_id.as_deref().expect("validated request id");
    validate_request_id(request_id)?;
    let expected_version = options
        .expected_version
        .expect("validated expected version");
    let receipt = apply_phase_command(
        &mut store,
        machine,
        request_id,
        expected_version,
        PhaseCommand::new(from, to),
    )?;

    match receipt.publication {
        CommandPublication::Published(committed) => {
            ensure_snapshot_matches(&store, committed.snapshot().json())?;
            print_phase_status(
                "accepted",
                store.store().version(),
                store.store().state(),
                committed.snapshot().digest(),
            )?;
        }
        CommandPublication::Duplicate => {
            let repository = FileSaveRepository::new(options.save_dir.clone())?;
            let snapshot = repository.load_latest_json()?;
            ensure_snapshot_matches(&store, snapshot.json())?;
            print_phase_status(
                "deduplicated",
                store.store().version(),
                store.store().state(),
                snapshot.digest(),
            )?;
        }
    }
    Ok(())
}

fn load_phase_save(
    save_dir: &Path,
    machine: &CliPhaseMachine,
    bundle: &BundleIdentity,
) -> Result<
    (
        DurableEventStore<PhaseState>,
        cna_runtime::CommittedSnapshot,
    ),
    Box<dyn Error>,
> {
    let repository = FileSaveRepository::new(save_dir.to_path_buf())?;
    let snapshot = repository.load_latest_json()?;
    let event_store = load_phase_state(snapshot.json(), bundle, machine)?;
    let store = DurableEventStore::new(repository, event_store)?;
    Ok((store, snapshot))
}

fn ensure_snapshot_matches(
    store: &DurableEventStore<PhaseState>,
    committed_json: &str,
) -> Result<(), io::Error> {
    let memory_json = store
        .store()
        .save_json()
        .map_err(|error| invalid_input(error.to_string()))?;
    if memory_json != committed_json {
        return Err(invalid_input(
            "replayed phase state did not match the committed save generation",
        ));
    }
    Ok(())
}

fn print_phase_status(
    label: &str,
    version: u64,
    state: &PhaseState,
    save_digest: &str,
) -> Result<(), io::Error> {
    let state_hash =
        canonical_state_hash(state).map_err(|error| invalid_input(error.to_string()))?;
    println!(
        "{label} version={version} phase={} state_sha256={state_hash} save_sha256={save_digest}",
        state.current().as_str()
    );
    Ok(())
}

fn parse_transition(raw: &str) -> Result<(OpaquePhaseId, OpaquePhaseId), io::Error> {
    let Some((from, to)) = raw.split_once(':') else {
        return Err(invalid_input("--transition must have the form FROM:TO"));
    };
    Ok((parse_phase_id(from)?, parse_phase_id(to)?))
}

fn parse_phase_id(raw: &str) -> Result<OpaquePhaseId, io::Error> {
    if raw.is_empty()
        || !raw
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    {
        return Err(invalid_input(
            "phase identifiers must use only ASCII letters, digits, '.', '_' or '-'",
        ));
    }
    OpaquePhaseId::new(raw.to_owned()).map_err(|error| invalid_input(error.to_string()))
}

fn validate_request_id(raw: &str) -> Result<(), io::Error> {
    if raw.is_empty()
        || raw.trim() != raw
        || raw.chars().count() > 128
        || raw.chars().any(char::is_control)
    {
        return Err(invalid_input(
            "--request-id must be 1-128 characters without edge whitespace or control characters",
        ));
    }
    Ok(())
}

fn next_value(arguments: &[String], index: &mut usize, flag: &str) -> Result<String, io::Error> {
    let value = arguments
        .get(*index)
        .cloned()
        .ok_or_else(|| invalid_input(format!("{flag} requires a value")))?;
    *index += 1;
    Ok(value)
}

fn set_once<T>(slot: &mut Option<T>, value: T, flag: &str) -> Result<(), io::Error> {
    if slot.is_some() {
        return Err(invalid_input(format!("{flag} may be supplied only once")));
    }
    *slot = Some(value);
    Ok(())
}

fn invalid_input(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn print_usage() {
    eprintln!(
        "usage: cna-headless --self-test\n       cna-headless phase <init|open|advance> [options]"
    );
    print_phase_usage();
    eprintln!("       cna-headless session <init|open|record|start|choose-order> [options]");
    session_cli::print_usage();
}

fn print_phase_usage() {
    eprintln!(
        "phase options: --save-dir DIR --phase ID (repeat) --transition FROM:TO (repeat)\n\
         init adds --initial ID; advance adds --request-id ID --expected-version N --from ID --to ID.\n\
         Repeat the same phase policy on each invocation; it is fingerprinted into the save."
    );
}
