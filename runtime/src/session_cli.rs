use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use cna_clock::event_log::{EventStore, canonical_state_hash};
use cna_runtime::session_handoff::{
    FirstOrderChoice, SessionPolicy, SessionState, SessionToken, SetupRequirement,
    apply_first_order_choice, apply_setup_record, apply_setup_records, apply_start,
    load_session_store, new_session_store,
};
use cna_runtime::source_setup_contract::{
    SetupSide, VerifiedSetupContract, VerifiedSetupHotseat, VerifiedSetupSelection,
    verify_setup_contract, verify_setup_hotseat_contract, verify_setup_selection_contract,
};
use cna_runtime::{CommandPublication, DurableEventStore, FileSaveRepository};
use serde::Deserialize;

pub fn run(arguments: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if matches!(
        arguments.first().map(String::as_str),
        None | Some("--help") | Some("-h")
    ) {
        print_usage();
        return Ok(());
    }
    if arguments
        .first()
        .is_some_and(|action| action.starts_with("source-hotseat-"))
    {
        return run_source_hotseat_bound(arguments);
    }
    if arguments.first().is_some_and(|action| {
        matches!(
            action.as_str(),
            "source-init"
                | "source-open"
                | "source-record"
                | "source-start"
                | "source-selection-init"
                | "source-selection-open"
                | "source-selection-record"
                | "source-selection-start"
        )
    }) {
        return run_source_bound(arguments);
    }
    let options = parse_arguments(arguments)?;
    validate_action(&options)?;
    let policy = build_policy(&options)?;
    match options.action.as_str() {
        "init" => initialize(&options, &policy),
        "open" => open(&options, &policy),
        "record" => record(&options, &policy),
        "start" => start(&options, &policy),
        "choose-order" => choose_order(&options, &policy),
        _ => unreachable!("session action was validated"),
    }
}

#[derive(Debug)]
struct SessionArguments {
    action: String,
    save_dir: PathBuf,
    sides: Vec<SessionToken>,
    choice_side: Option<SessionToken>,
    needs: Vec<String>,
    request_id: Option<String>,
    expected_version: Option<u64>,
    actor: Option<SessionToken>,
    record: Option<SessionToken>,
    value: Option<SessionToken>,
    order: Option<FirstOrderChoice>,
}

fn parse_arguments(arguments: &[String]) -> Result<SessionArguments, io::Error> {
    let Some(action) = arguments.first().cloned() else {
        return Err(invalid_input(
            "session requires init, open, record, start, or choose-order",
        ));
    };
    let mut save_dir = None;
    let mut sides = Vec::new();
    let mut choice_side = None;
    let mut needs = Vec::new();
    let mut request_id = None;
    let mut expected_version = None;
    let mut actor = None;
    let mut record = None;
    let mut value = None;
    let mut order = None;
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
            "--side" => sides.push(parse_token(next_value(arguments, &mut index, flag)?)?),
            "--choice-side" => {
                set_once(
                    &mut choice_side,
                    parse_token(next_value(arguments, &mut index, flag)?)?,
                    flag,
                )?;
            }
            "--need" => needs.push(next_value(arguments, &mut index, flag)?),
            "--request-id" => {
                set_once(
                    &mut request_id,
                    next_value(arguments, &mut index, flag)?,
                    flag,
                )?;
            }
            "--expected-version" => {
                let raw = next_value(arguments, &mut index, flag)?;
                let version = raw
                    .parse::<u64>()
                    .map_err(|_| invalid_input("--expected-version must be an unsigned integer"))?;
                set_once(&mut expected_version, version, flag)?;
            }
            "--actor" => {
                set_once(
                    &mut actor,
                    parse_token(next_value(arguments, &mut index, flag)?)?,
                    flag,
                )?;
            }
            "--record" => {
                set_once(
                    &mut record,
                    parse_token(next_value(arguments, &mut index, flag)?)?,
                    flag,
                )?;
            }
            "--value" => {
                set_once(
                    &mut value,
                    parse_token(next_value(arguments, &mut index, flag)?)?,
                    flag,
                )?;
            }
            "--order" => {
                let raw = next_value(arguments, &mut index, flag)?;
                let choice = match raw.as_str() {
                    "first" => FirstOrderChoice::First,
                    "second" => FirstOrderChoice::Second,
                    _ => return Err(invalid_input("--order must be first or second")),
                };
                set_once(&mut order, choice, flag)?;
            }
            _ => return Err(invalid_input(format!("unknown session option {flag:?}"))),
        }
    }

    Ok(SessionArguments {
        action,
        save_dir: save_dir.ok_or_else(|| invalid_input("--save-dir is required"))?,
        sides,
        choice_side,
        needs,
        request_id,
        expected_version,
        actor,
        record,
        value,
        order,
    })
}

fn validate_action(options: &SessionArguments) -> Result<(), io::Error> {
    if !matches!(
        options.action.as_str(),
        "init" | "open" | "record" | "start" | "choose-order"
    ) {
        return Err(invalid_input(
            "unsupported session action; expected init, open, record, start, or choose-order",
        ));
    }
    if options.sides.len() != 2 {
        return Err(invalid_input("exactly two --side values are required"));
    }
    if options.choice_side.is_none() {
        return Err(invalid_input("--choice-side is required"));
    }
    if options.needs.is_empty() {
        return Err(invalid_input("at least one --need is required"));
    }

    let has_command_args = options.request_id.is_some()
        || options.expected_version.is_some()
        || options.actor.is_some()
        || options.record.is_some()
        || options.value.is_some()
        || options.order.is_some();

    match options.action.as_str() {
        "init" | "open" if has_command_args => Err(invalid_input(
            "session init/open do not accept command-only options",
        )),
        "init" | "open" => Ok(()),
        "record" => {
            if options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_none()
                || options.record.is_none()
                || options.value.is_none()
                || options.order.is_some()
            {
                return Err(invalid_input(
                    "session record requires --request-id, --expected-version, --actor, --record, and --value",
                ));
            }
            Ok(())
        }
        "start" => {
            if options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_some()
                || options.record.is_some()
                || options.value.is_some()
                || options.order.is_some()
            {
                return Err(invalid_input(
                    "session start requires only --request-id and --expected-version",
                ));
            }
            Ok(())
        }
        "choose-order" => {
            if options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_none()
                || options.order.is_none()
                || options.record.is_some()
                || options.value.is_some()
            {
                return Err(invalid_input(
                    "session choose-order requires --request-id, --expected-version, --actor, and --order",
                ));
            }
            Ok(())
        }
        _ => unreachable!("session action was validated"),
    }
}

fn build_policy(options: &SessionArguments) -> Result<SessionPolicy, io::Error> {
    let [side_a, side_b] = options.sides.as_slice() else {
        return Err(invalid_input("exactly two --side values are required"));
    };
    let choice_side = options
        .choice_side
        .clone()
        .ok_or_else(|| invalid_input("--choice-side is required"))?;
    let mut requirements = Vec::new();
    for raw in &options.needs {
        let mut fields = raw.split(':');
        let id = fields.next().unwrap_or_default();
        let owner = fields.next().unwrap_or_default();
        let values = fields.next().unwrap_or_default();
        if id.is_empty() || owner.is_empty() || values.is_empty() || fields.next().is_some() {
            return Err(invalid_input("--need must use ID:OWNER:VALUE[,VALUE...]"));
        }
        let allowed = values
            .split(',')
            .map(|value| parse_token(value.to_owned()))
            .collect::<Result<Vec<_>, _>>()?;
        requirements.push(SetupRequirement::new(
            parse_token(id.to_owned())?,
            parse_token(owner.to_owned())?,
            allowed,
        ));
    }
    SessionPolicy::new([side_a.clone(), side_b.clone()], choice_side, requirements)
        .map_err(|error| invalid_input(error.to_string()))
}

fn initialize(
    options: &SessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir(&options.save_dir)?;
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let store = new_session_store(policy)?;
    let json = store.save_json()?;
    let committed = repository.commit_json(store.version(), &json)?;
    print_status("initialized", &store, committed.snapshot().digest())?;
    Ok(())
}

fn open(
    options: &SessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    print_status("opened", store.store(), snapshot.digest())?;
    Ok(())
}

fn record(
    options: &SessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_durable(options, policy)?;
    let receipt = apply_setup_record(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
        options.actor.clone().expect("validated actor"),
        options.record.clone().expect("validated record id"),
        options.value.clone().expect("validated setup value"),
    )
    .map_err(command_error)?;
    print_receipt("accepted", receipt.publication, &store)?;
    Ok(())
}

fn start(
    options: &SessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_durable(options, policy)?;
    let receipt = apply_start(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
    )
    .map_err(command_error)?;
    print_receipt("started", receipt.publication, &store)?;
    Ok(())
}

fn choose_order(
    options: &SessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_durable(options, policy)?;
    let receipt = apply_first_order_choice(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
        options.actor.clone().expect("validated actor"),
        options.order.clone().expect("validated order"),
    )
    .map_err(command_error)?;
    print_receipt("accepted", receipt.publication, &store)?;
    Ok(())
}

fn load_durable(
    options: &SessionArguments,
    policy: &SessionPolicy,
) -> Result<DurableEventStore<SessionState>, Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, _) = load_session_store(&repository, policy)?;
    Ok(store)
}

fn print_receipt(
    label: &str,
    publication: CommandPublication,
    store: &DurableEventStore<SessionState>,
) -> Result<(), io::Error> {
    match publication {
        CommandPublication::Published(commit) => {
            print_status(label, store.store(), commit.snapshot().digest())
        }
        CommandPublication::Duplicate => Err(invalid_input(
            "duplicate command request is rejected by the session handoff",
        )),
    }
}

fn print_status(
    label: &str,
    store: &EventStore<SessionState>,
    save_digest: &str,
) -> Result<(), io::Error> {
    let state = store.state();
    let missing = state.missing_requirements();
    let missing_text = if missing.is_empty() {
        "none".to_owned()
    } else {
        missing
            .iter()
            .map(SessionToken::as_str)
            .collect::<Vec<_>>()
            .join(",")
    };
    let choice = state
        .first_order_choice()
        .map(FirstOrderChoice::as_str)
        .unwrap_or("none");
    let acting_order = state
        .acting_order()
        .map(|order| format!("{},{}", order[0], order[1]))
        .unwrap_or_else(|| "none".to_owned());
    let state_hash =
        canonical_state_hash(state).map_err(|error| invalid_input(error.to_string()))?;
    println!(
        "{label} version={} phase={} started={} missing={} choice_side={} order_choice={} acting_order={} state_sha256={state_hash} save_sha256={save_digest}",
        store.version(),
        state.phase().as_str(),
        state.is_started(),
        missing_text,
        state.policy().first_choice_side_label(),
        choice,
        acting_order,
    );
    Ok(())
}

fn ensure_snapshot_matches(
    store: &DurableEventStore<SessionState>,
    committed_json: &str,
) -> Result<(), io::Error> {
    let memory_json = store
        .store()
        .save_json()
        .map_err(|error| invalid_input(error.to_string()))?;
    if memory_json != committed_json {
        return Err(invalid_input(
            "replayed session state did not match the committed save generation",
        ));
    }
    Ok(())
}

fn required<'a, T>(value: &'a Option<T>, name: &str) -> Result<&'a T, io::Error> {
    value
        .as_ref()
        .ok_or_else(|| invalid_input(format!("{name} is required")))
}

fn parse_token(raw: String) -> Result<SessionToken, io::Error> {
    SessionToken::new(raw).map_err(|error| invalid_input(error.to_string()))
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

fn command_error(error: impl std::fmt::Display) -> io::Error {
    invalid_input(error.to_string())
}

fn invalid_input(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

#[derive(Debug)]
struct SourceSessionArguments {
    action: String,
    save_dir: PathBuf,
    contract_path: PathBuf,
    scenario_id: String,
    side: SetupSide,
    deployment_index: Option<usize>,
    requirement_id: Option<String>,
    request_id: Option<String>,
    expected_version: Option<u64>,
    actor: Option<SessionToken>,
    value: Option<SessionToken>,
}

#[derive(Debug)]
struct HotseatSessionArguments {
    action: String,
    save_dir: PathBuf,
    contract_path: PathBuf,
    scenario_id: String,
    mode: String,
    viewer_side: Option<SetupSide>,
    requirement_id: Option<String>,
    request_id: Option<String>,
    expected_version: Option<u64>,
    actor: Option<SessionToken>,
    order: Option<FirstOrderChoice>,
    value: Option<SessionToken>,
    preview_unit: Option<String>,
    preview_target: Option<String>,
    preview_digest: Option<String>,
    command_file: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatSessionBinding {
    scenario_id: String,
    mode: String,
    contract_sha256: String,
    bundle_id: String,
    content_sha256: String,
    source_commit: String,
    source_tree: String,
    policy_fingerprint: String,
    snapshot_digest: String,
    store_version: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPreparedCommand {
    schema: String,
    operation: String,
    session: HotseatSessionBinding,
    actor: String,
    requirement_id: String,
    request_id: String,
    value: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPreparedBatchEntry {
    requirement_id: String,
    value: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPreparedBatchCommand {
    schema: String,
    operation: String,
    session: HotseatSessionBinding,
    actor: String,
    request_id: String,
    splits: Vec<HotseatPreparedBatchEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPreparedPlayerSupplyGroupCommand {
    schema: String,
    operation: String,
    session: HotseatSessionBinding,
    actor: String,
    requirement_id: String,
    request_id: String,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    distribution: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HotseatPreparedFixedOpeningCommand {
    schema: String,
    operation: String,
    session: HotseatSessionBinding,
    actor: String,
    requirement_id: String,
    request_id: String,
    location: String,
    #[serde(default)]
    location_kind: Option<String>,
    unit_ids: Vec<String>,
}

fn run_source_bound(arguments: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let options = parse_source_arguments(arguments)?;
    validate_source_action(&options)?;
    if options.action.starts_with("source-selection-") {
        return run_source_selection_bound(&options);
    }
    let contract = verify_setup_contract(
        &options.contract_path,
        &options.scenario_id,
        options.side,
        options
            .deployment_index
            .expect("single-row action validation requires a deployment index"),
    )
    .map_err(invalid_input)?;
    let policy = SessionPolicy::from_verified_setup_contract(&contract)?;
    match options.action.as_str() {
        "source-init" => source_initialize(&options, &policy, &contract),
        "source-open" => source_open(&options, &policy, &contract),
        "source-record" => source_record(&options, &policy, &contract),
        "source-start" => source_start(&options, &policy),
        _ => unreachable!("source-bound action was validated"),
    }
}

fn run_source_hotseat_bound(arguments: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let options = parse_hotseat_arguments(arguments)?;
    validate_hotseat_action(&options)?;
    let contract =
        verify_setup_hotseat_contract(&options.contract_path, &options.scenario_id, &options.mode)
            .map_err(invalid_input)?;
    let policy = SessionPolicy::from_verified_setup_hotseat(&contract)?;
    match options.action.as_str() {
        "source-hotseat-init" => hotseat_initialize(&options, &policy, &contract),
        "source-hotseat-open" => hotseat_open(&options, &policy, &contract),
        "source-hotseat-view" => hotseat_view(&options, &policy, &contract),
        "source-hotseat-nearby" | "source-hotseat-map-sheet" => {
            hotseat_nearby(&options, &policy, &contract)
        }
        "source-hotseat-record" => hotseat_record(&options, &policy, &contract),
        "source-hotseat-apply-command" => hotseat_apply_command(&options, &policy, &contract),
        "source-hotseat-start" => hotseat_start(&options, &policy),
        "source-hotseat-choose-order" => hotseat_choose_order(&options, &policy, &contract),
        _ => unreachable!("source-hotseat action was validated"),
    }
}

fn parse_hotseat_arguments(arguments: &[String]) -> Result<HotseatSessionArguments, io::Error> {
    let action = arguments
        .first()
        .cloned()
        .ok_or_else(|| invalid_input("source-bound hotseat session action is required"))?;
    let mut save_dir = None;
    let mut contract_path = None;
    let mut scenario_id = None;
    let mut mode = None;
    let mut viewer_side = None;
    let mut requirement_id = None;
    let mut request_id = None;
    let mut expected_version = None;
    let mut actor = None;
    let mut order = None;
    let mut value = None;
    let mut preview_unit = None;
    let mut preview_target = None;
    let mut preview_digest = None;
    let mut command_file = None;
    let mut index = 1;
    while index < arguments.len() {
        let flag = arguments[index].as_str();
        index += 1;
        match flag {
            "--save-dir" => set_once(
                &mut save_dir,
                PathBuf::from(next_value(arguments, &mut index, flag)?),
                flag,
            )?,
            "--contract" => set_once(
                &mut contract_path,
                PathBuf::from(next_value(arguments, &mut index, flag)?),
                flag,
            )?,
            "--scenario" => set_once(
                &mut scenario_id,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--mode" => set_once(&mut mode, next_value(arguments, &mut index, flag)?, flag)?,
            "--viewer-side" => {
                let parsed = match next_value(arguments, &mut index, flag)?.as_str() {
                    "axis" => SetupSide::Axis,
                    "cw" => SetupSide::Commonwealth,
                    _ => return Err(invalid_input("--viewer-side must be axis or cw")),
                };
                set_once(&mut viewer_side, parsed, flag)?;
            }
            "--requirement-id" => set_once(
                &mut requirement_id,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--request-id" => set_once(
                &mut request_id,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--expected-version" => {
                let raw = next_value(arguments, &mut index, flag)?;
                let parsed = raw
                    .parse::<u64>()
                    .map_err(|_| invalid_input("--expected-version must be unsigned"))?;
                set_once(&mut expected_version, parsed, flag)?;
            }
            "--actor" => set_once(
                &mut actor,
                parse_token(next_value(arguments, &mut index, flag)?)?,
                flag,
            )?,
            "--order" => {
                let choice = match next_value(arguments, &mut index, flag)?.as_str() {
                    "first" => FirstOrderChoice::First,
                    "second" => FirstOrderChoice::Second,
                    _ => return Err(invalid_input("--order must be first or second")),
                };
                set_once(&mut order, choice, flag)?;
            }
            "--value" => set_once(
                &mut value,
                parse_token(next_value(arguments, &mut index, flag)?)?,
                flag,
            )?,
            "--preview-unit" => set_once(
                &mut preview_unit,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--preview-target" => set_once(
                &mut preview_target,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--preview-digest" => set_once(
                &mut preview_digest,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--command-file" => set_once(
                &mut command_file,
                PathBuf::from(next_value(arguments, &mut index, flag)?),
                flag,
            )?,
            _ => {
                return Err(invalid_input(format!(
                    "unknown source-hotseat option {flag:?}"
                )));
            }
        }
    }
    Ok(HotseatSessionArguments {
        action,
        save_dir: save_dir.ok_or_else(|| invalid_input("--save-dir is required"))?,
        contract_path: contract_path.ok_or_else(|| invalid_input("--contract is required"))?,
        scenario_id: scenario_id.ok_or_else(|| invalid_input("--scenario is required"))?,
        mode: mode.ok_or_else(|| invalid_input("--mode is required"))?,
        viewer_side,
        requirement_id,
        request_id,
        expected_version,
        actor,
        order,
        value,
        preview_unit,
        preview_target,
        preview_digest,
        command_file,
    })
}

fn validate_hotseat_action(options: &HotseatSessionArguments) -> Result<(), io::Error> {
    if matches!(
        options.action.as_str(),
        "source-hotseat-nearby" | "source-hotseat-map-sheet"
    ) {
        if options.viewer_side.is_none()
            || (options.action == "source-hotseat-nearby" && options.preview_unit.is_none())
            || (options.action == "source-hotseat-map-sheet"
                && (options.preview_unit.is_some()
                    || !matches!(
                        options.preview_target.as_deref(),
                        Some("A" | "B" | "C" | "D" | "E" | "M")
                    )))
            || options.preview_digest.is_none()
            || options.expected_version.is_none()
            || options.requirement_id.is_some()
            || options.request_id.is_some()
            || options.actor.is_some()
            || options.order.is_some()
            || options.value.is_some()
            || options.command_file.is_some()
        {
            return Err(invalid_input(
                "source-hotseat-nearby requires viewer, preview-unit, preview-digest and expected-version; optional preview-target",
            ));
        }
        return Ok(());
    }
    if options.preview_unit.is_some()
        || options.preview_target.is_some()
        || options.preview_digest.is_some()
    {
        return Err(invalid_input(
            "preview options only allowed for source-hotseat-nearby",
        ));
    }
    let has_command_args = options.requirement_id.is_some()
        || options.request_id.is_some()
        || options.expected_version.is_some()
        || options.actor.is_some()
        || options.order.is_some()
        || options.value.is_some()
        || options.command_file.is_some();
    match options.action.as_str() {
        "source-hotseat-init" | "source-hotseat-open"
            if has_command_args || options.viewer_side.is_some() =>
        {
            Err(invalid_input(
                "source-hotseat init/open do not accept command-only options",
            ))
        }
        "source-hotseat-init" | "source-hotseat-open" => Ok(()),
        "source-hotseat-view" if has_command_args => Err(invalid_input(
            "source-hotseat-view accepts only an explicit --viewer-side",
        )),
        "source-hotseat-view" if options.viewer_side.is_none() => Err(invalid_input(
            "source-hotseat-view requires explicit --viewer-side axis|cw; no side is assumed",
        )),
        "source-hotseat-view" => Ok(()),
        "source-hotseat-apply-command"
            if options.command_file.is_none()
                || options.viewer_side.is_some()
                || options.requirement_id.is_some()
                || options.request_id.is_some()
                || options.expected_version.is_some()
                || options.actor.is_some()
                || options.order.is_some()
                || options.value.is_some() =>
        {
            Err(invalid_input(
                "source-hotseat-apply-command requires only --command-file",
            ))
        }
        "source-hotseat-apply-command" => Ok(()),
        "source-hotseat-record" => {
            if options.viewer_side.is_some()
                || options.command_file.is_some()
                || options.requirement_id.is_none()
                || options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_none()
                || options.order.is_some()
                || options.value.is_none()
            {
                return Err(invalid_input(
                    "source-hotseat-record requires --requirement-id, --request-id, --expected-version, --actor, and --value",
                ));
            }
            Ok(())
        }
        "source-hotseat-start" => {
            if options.viewer_side.is_some()
                || options.command_file.is_some()
                || options.requirement_id.is_some()
                || options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_some()
                || options.order.is_some()
                || options.value.is_some()
            {
                return Err(invalid_input(
                    "source-hotseat-start requires only --request-id and --expected-version",
                ));
            }
            Ok(())
        }
        "source-hotseat-choose-order" => {
            if options.viewer_side.is_some()
                || options.command_file.is_some()
                || options.requirement_id.is_some()
                || options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_none()
                || options.order.is_none()
                || options.value.is_some()
            {
                return Err(invalid_input(
                    "source-hotseat-choose-order requires only --request-id, --expected-version, --actor, and --order",
                ));
            }
            Ok(())
        }
        _ => Err(invalid_input(
            "unsupported source-hotseat action; expected source-hotseat-init/open/view/record/apply-command/start/choose-order",
        )),
    }
}

fn parse_source_arguments(arguments: &[String]) -> Result<SourceSessionArguments, io::Error> {
    let action = arguments
        .first()
        .cloned()
        .ok_or_else(|| invalid_input("source-bound session action is required"))?;
    let mut save_dir = None;
    let mut contract_path = None;
    let mut scenario_id = None;
    let mut side = None;
    let mut deployment_index = None;
    let mut requirement_id = None;
    let mut request_id = None;
    let mut expected_version = None;
    let mut actor = None;
    let mut value = None;
    let mut index = 1;
    while index < arguments.len() {
        let flag = arguments[index].as_str();
        index += 1;
        match flag {
            "--save-dir" => set_once(
                &mut save_dir,
                PathBuf::from(next_value(arguments, &mut index, flag)?),
                flag,
            )?,
            "--contract" => set_once(
                &mut contract_path,
                PathBuf::from(next_value(arguments, &mut index, flag)?),
                flag,
            )?,
            "--scenario" => set_once(
                &mut scenario_id,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--side" => {
                let parsed = match next_value(arguments, &mut index, flag)?.as_str() {
                    "axis" => SetupSide::Axis,
                    "cw" => SetupSide::Commonwealth,
                    _ => return Err(invalid_input("--side must be axis or cw")),
                };
                set_once(&mut side, parsed, flag)?;
            }
            "--deployment-index" => {
                let raw = next_value(arguments, &mut index, flag)?;
                let parsed = raw
                    .parse::<usize>()
                    .map_err(|_| invalid_input("--deployment-index must be unsigned"))?;
                set_once(&mut deployment_index, parsed, flag)?;
            }
            "--requirement-id" => set_once(
                &mut requirement_id,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--request-id" => set_once(
                &mut request_id,
                next_value(arguments, &mut index, flag)?,
                flag,
            )?,
            "--expected-version" => {
                let raw = next_value(arguments, &mut index, flag)?;
                let parsed = raw
                    .parse::<u64>()
                    .map_err(|_| invalid_input("--expected-version must be unsigned"))?;
                set_once(&mut expected_version, parsed, flag)?;
            }
            "--actor" => set_once(
                &mut actor,
                parse_token(next_value(arguments, &mut index, flag)?)?,
                flag,
            )?,
            "--value" => set_once(
                &mut value,
                parse_token(next_value(arguments, &mut index, flag)?)?,
                flag,
            )?,
            _ => {
                return Err(invalid_input(format!(
                    "unknown source-session option {flag:?}"
                )));
            }
        }
    }
    Ok(SourceSessionArguments {
        action,
        save_dir: save_dir.ok_or_else(|| invalid_input("--save-dir is required"))?,
        contract_path: contract_path.ok_or_else(|| invalid_input("--contract is required"))?,
        scenario_id: scenario_id.ok_or_else(|| invalid_input("--scenario is required"))?,
        side: side.ok_or_else(|| invalid_input("--side is required"))?,
        deployment_index,
        requirement_id,
        request_id,
        expected_version,
        actor,
        value,
    })
}

fn validate_source_action(options: &SourceSessionArguments) -> Result<(), io::Error> {
    let has_command_args = options.request_id.is_some()
        || options.expected_version.is_some()
        || options.actor.is_some()
        || options.value.is_some()
        || options.requirement_id.is_some();
    let selection_action = options.action.starts_with("source-selection-");
    if selection_action && options.deployment_index.is_some() {
        return Err(invalid_input(
            "source-selection actions do not accept --deployment-index",
        ));
    }
    if !selection_action && options.deployment_index.is_none() {
        return Err(invalid_input("source actions require --deployment-index"));
    }
    match options.action.as_str() {
        "source-init" | "source-open" | "source-selection-init" | "source-selection-open"
            if has_command_args =>
        {
            Err(invalid_input(
                "source-init/open do not accept command-only options",
            ))
        }
        "source-init" | "source-open" | "source-selection-init" | "source-selection-open" => Ok(()),
        "source-record" | "source-selection-record" => {
            if options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_none()
                || options.value.is_none()
                || (selection_action && options.requirement_id.is_none())
                || (!selection_action && options.requirement_id.is_some())
            {
                return Err(invalid_input(
                    "source-record requires --request-id, --expected-version, --actor, and --value; source-selection-record also requires --requirement-id",
                ));
            }
            Ok(())
        }
        "source-start" | "source-selection-start" => {
            if options.request_id.is_none()
                || options.expected_version.is_none()
                || options.actor.is_some()
                || options.value.is_some()
                || options.requirement_id.is_some()
            {
                return Err(invalid_input(
                    "source-start requires only --request-id and --expected-version",
                ));
            }
            Ok(())
        }
        _ => Err(invalid_input(
            "unsupported source-bound session action; expected source-init/open/record/start or source-selection-init/open/record/start",
        )),
    }
}

fn run_source_selection_bound(
    options: &SourceSessionArguments,
) -> Result<(), Box<dyn std::error::Error>> {
    let contract =
        verify_setup_selection_contract(&options.contract_path, &options.scenario_id, options.side)
            .map_err(invalid_input)?;
    let policy = SessionPolicy::from_verified_setup_selection(&contract)?;
    match options.action.as_str() {
        "source-selection-init" => source_selection_initialize(options, &policy, &contract),
        "source-selection-open" => source_selection_open(options, &policy, &contract),
        "source-selection-record" => source_selection_record(options, &policy, &contract),
        "source-selection-start" => source_selection_start(options, &policy),
        _ => unreachable!("source-selection action was validated"),
    }
}

fn source_selection_initialize(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupSelection,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir(&options.save_dir)?;
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let store = new_session_store(policy)?;
    let json = store.save_json()?;
    let committed = repository.commit_json(store.version(), &json)?;
    print_source_selection_status(
        "initialized",
        &store,
        committed.snapshot().digest(),
        contract,
    )?;
    Ok(())
}

fn source_selection_open(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupSelection,
) -> Result<(), Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    print_source_selection_status("opened", store.store(), snapshot.digest(), contract)?;
    Ok(())
}

fn source_selection_record(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupSelection,
) -> Result<(), Box<dyn std::error::Error>> {
    let requirement_id = required(&options.requirement_id, "--requirement-id")?;
    if !contract
        .requirements()
        .iter()
        .any(|requirement| requirement.id() == requirement_id)
    {
        return Err(invalid_input("requirement ID is not in the recomputed selection").into());
    }
    let mut store = load_source_durable(options, policy)?;
    let receipt = apply_setup_record(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
        options.actor.clone().expect("validated actor"),
        SessionToken::new(requirement_id.to_owned())?,
        options.value.clone().expect("validated value"),
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_source_selection_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(
                invalid_input("duplicate request ID is rejected by the session handoff").into(),
            );
        }
    }
    Ok(())
}

fn source_selection_start(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_source_durable(options, policy)?;
    apply_start(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
    )
    .map_err(command_error)?;
    Ok(())
}

fn hotseat_initialize(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir(&options.save_dir)?;
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let store = new_session_store(policy)?;
    let json = store.save_json()?;
    let committed = repository.commit_json(store.version(), &json)?;
    print_hotseat_status(
        "initialized",
        &store,
        committed.snapshot().digest(),
        contract,
    )?;
    Ok(())
}

fn hotseat_open(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    print_hotseat_status("opened", store.store(), snapshot.digest(), contract)?;
    Ok(())
}

fn hotseat_view(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    let viewer_side = options
        .viewer_side
        .ok_or_else(|| invalid_input("source-hotseat-view requires explicit --viewer-side"))?;
    let viewer = SessionToken::new(viewer_side.as_str())?;
    let view = store
        .store()
        .state()
        .local_hotseat_side_view(&viewer, contract)
        .map_err(invalid_input)?;
    let binding = hotseat_session_binding(policy, contract, snapshot.digest(), snapshot.version())?;
    let mut output = serde_json::to_value(view)?;
    let object = output
        .as_object_mut()
        .ok_or_else(|| invalid_input("hotseat view serializer returned a non-object"))?;
    let view_schema = object
        .get("schema")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid_input("hotseat view omitted its schema"))?;
    object.insert(
        "schema".to_owned(),
        serde_json::Value::String(view_schema.to_owned()),
    );
    object.insert("session_binding".to_owned(), serde_json::to_value(binding)?);
    println!("{}", serde_json::to_string(&output)?);
    Ok(())
}

fn hotseat_nearby(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    use cna_clock::entities::{HexId, RuntimeUnitId};
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    if options.expected_version != Some(snapshot.version())
        || options.preview_digest.as_deref() != Some(snapshot.digest())
    {
        return Err(invalid_input("stale map preview session").into());
    }
    let side = options.viewer_side.unwrap().as_str();
    if options.action == "source-hotseat-map-sheet" {
        let identity = policy.bundle_identity()?;
        if identity.source_commit() != "c8769224721feb252cef530a2099cb44efbd6f28"
            || identity.source_tree() != "56bfb4f6a5a89e1452e89a640347029765749c4a"
        {
            return Err(invalid_input("unverified map source bundle").into());
        }
        let mut output = cna_runtime::map_geometry::MapGraph::load_checkout()
            .map_err(invalid_input)?
            .sheet_view(options.preview_target.as_deref().unwrap())
            .map_err(invalid_input)?;
        output["viewer_side"] = serde_json::json!(side);
        output["session_binding"] = serde_json::to_value(hotseat_session_binding(
            policy,
            contract,
            snapshot.digest(),
            snapshot.version(),
        )?)?;
        println!("{}", serde_json::to_string(&output)?);
        return Ok(());
    }
    let unit = RuntimeUnitId::new(options.preview_unit.as_ref().unwrap().clone())?;
    let target = options
        .preview_target
        .as_ref()
        .map(|v| HexId::new(v.clone()))
        .transpose()?;
    let preview = store
        .store()
        .state()
        .opening_map_preview(side, &unit, target.as_ref())
        .map_err(invalid_input)?;
    let binding = hotseat_session_binding(policy, contract, snapshot.digest(), snapshot.version())?;
    let mut output = serde_json::to_value(preview)?;
    output["session_binding"] = serde_json::to_value(binding)?;
    println!("{}", serde_json::to_string(&output)?);
    Ok(())
}

fn hotseat_session_binding(
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
    snapshot_digest: &str,
    store_version: u64,
) -> Result<HotseatSessionBinding, io::Error> {
    let identity = contract.bundle_identity();
    if policy
        .bundle_identity()
        .map_err(|error| invalid_input(error.to_string()))?
        != *identity
    {
        return Err(invalid_input(
            "verified hotseat contract and runtime policy use different content bundles",
        ));
    }
    Ok(HotseatSessionBinding {
        scenario_id: contract.scenario_id().to_owned(),
        mode: contract.mode().to_owned(),
        contract_sha256: contract.contract_sha256().to_owned(),
        bundle_id: identity.bundle_id().to_owned(),
        content_sha256: identity.content_sha256().to_owned(),
        source_commit: identity.source_commit().to_owned(),
        source_tree: identity.source_tree().to_owned(),
        policy_fingerprint: policy
            .fingerprint()
            .map_err(|error| invalid_input(error.to_string()))?,
        snapshot_digest: snapshot_digest.to_owned(),
        store_version,
    })
}

fn hotseat_apply_command(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    const MAX_COMMAND_BYTES: u64 = 8 * 1024;
    let command_path = required(&options.command_file, "--command-file")?;
    let mut command_file = fs::File::open(command_path)?;
    let mut bytes = Vec::new();
    command_file
        .by_ref()
        .take(MAX_COMMAND_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_COMMAND_BYTES {
        return Err(invalid_input("prepared hotseat command exceeds the size limit").into());
    }
    let document: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| invalid_input(format!("prepared hotseat command is invalid: {error}")))?;
    let schema = document
        .get("schema")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid_input("prepared hotseat command has no schema"))?;
    if matches!(
        schema,
        "cna-local-hotseat-command/v4"
            | "cna-local-hotseat-command/v5"
            | "cna-local-hotseat-command/v6"
    ) {
        if schema == "cna-local-hotseat-command/v4" && document.get("location_kind").is_some() {
            return Err(invalid_input(
                "prepared v4 fixed-opening command does not accept a location kind",
            )
            .into());
        }
        let command: HotseatPreparedFixedOpeningCommand = serde_json::from_value(document)
            .map_err(|error| {
                invalid_input(format!(
                    "prepared fixed-opening command is invalid: {error}"
                ))
            })?;
        return hotseat_apply_fixed_opening_command(options, policy, contract, command);
    }
    if schema == "cna-local-hotseat-command/v3" {
        let command: HotseatPreparedPlayerSupplyGroupCommand = serde_json::from_value(document)
            .map_err(|error| {
                invalid_input(format!(
                    "prepared player-supply command is invalid: {error}"
                ))
            })?;
        return hotseat_apply_player_supply_group_command(options, policy, contract, command);
    }
    if schema == "cna-local-hotseat-command/v2" {
        let command: HotseatPreparedBatchCommand =
            serde_json::from_value(document).map_err(|error| {
                invalid_input(format!("prepared batch command is invalid: {error}"))
            })?;
        return hotseat_apply_batch_command(options, policy, contract, command);
    }
    let command: HotseatPreparedCommand = serde_json::from_value(document)
        .map_err(|error| invalid_input(format!("prepared hotseat command is invalid: {error}")))?;
    if command.schema != "cna-local-hotseat-command/v1"
        || !matches!(
            command.operation.as_str(),
            "first-line-truck-split"
                | "conditional-opening-reserve-choice"
                | "opening-dummy-supply-group-location"
                | "axis-free-opening-placement"
                | "cw-free-opening-placement"
                | "saharan-opening-placement"
                | "cairo-opening-placement"
                | "alexandria-opening-placement"
                | "supplemental-fixed-roster-confirmation"
                | "opening-motorisation-confirmation"
                | "opening-motorisation-distribution"
                | "unattached-motorisation-placement"
                | "opening-completion-confirmation"
        )
    {
        return Err(invalid_input("prepared command schema or operation is unsupported").into());
    }

    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (mut store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    let expected_binding =
        hotseat_session_binding(policy, contract, snapshot.digest(), snapshot.version())?;
    if command.session != expected_binding {
        return Err(invalid_input(
            "prepared command belongs to a different or stale verified session generation",
        )
        .into());
    }
    if command.operation == "first-line-truck-split" {
        if !contract
            .first_line_truck_splits()
            .iter()
            .any(|split| split.requirement_id == command.requirement_id)
        {
            return Err(invalid_input(
                "prepared command requirement is not a verified first-line truck split",
            )
            .into());
        }
    } else if command.operation == "conditional-opening-reserve-choice" {
        if command.value != "tobruk-replacement-reserve"
            || !contract.allows_tobruk_replacement_reserve(&command.requirement_id, &command.actor)
        {
            return Err(invalid_input(
                "prepared command is not the verified owner's explicit Tobruk reserve alternative",
            )
            .into());
        }
    } else if command.operation == "opening-dummy-supply-group-location"
        && !contract.allows_opening_dummy_supply_group_location(
            &command.requirement_id,
            &command.actor,
            &command.value,
        )
    {
        return Err(invalid_input(
            "prepared command is not an offered opening dummy group location for its owner",
        )
        .into());
    }
    if command.operation == "axis-free-opening-placement"
        && (command.actor != "axis" || !contract.has_axis_free_requirement(&command.requirement_id))
    {
        return Err(invalid_input("not a verified free placement requirement").into());
    }
    if command.operation == "cw-free-opening-placement"
        && (command.actor != "cw" || !contract.has_cw_free_requirement(&command.requirement_id))
    {
        return Err(invalid_input("not a verified CW free placement requirement").into());
    }
    if command.operation == "saharan-opening-placement"
        && (command.actor != "axis" || !contract.has_saharan_requirement(&command.requirement_id))
    {
        return Err(invalid_input("not a verified Saharan placement requirement").into());
    }
    if command.operation == "cairo-opening-placement"
        && (command.actor != "cw" || !contract.has_cairo_requirement(&command.requirement_id))
    {
        return Err(invalid_input("not a verified Cairo placement requirement").into());
    }
    if command.operation == "alexandria-opening-placement"
        && (command.actor != "cw" || !contract.has_alexandria_requirement(&command.requirement_id))
    {
        return Err(invalid_input("not a verified Alexandria placement requirement").into());
    }
    if command.operation == "supplemental-fixed-roster-confirmation"
        && !contract.has_supplemental_roster_requirement(&command.requirement_id)
    {
        return Err(invalid_input("not a verified supplemental roster requirement").into());
    }
    if command.operation == "opening-motorisation-confirmation"
        && (command.actor != "cw"
            || !contract.has_motorisation_requirement(&command.requirement_id))
    {
        return Err(invalid_input("not a verified opening motorisation requirement").into());
    }
    if command.operation == "opening-motorisation-distribution"
        && !contract.has_motorisation_distribution(&command.requirement_id)
    {
        return Err(invalid_input("not a verified motorisation distribution").into());
    }
    if command.operation == "unattached-motorisation-placement"
        && !contract.has_unattached_motorisation(&command.requirement_id)
    {
        return Err(invalid_input("not a verified unattached motorisation pool").into());
    }
    if command.operation == "opening-completion-confirmation"
        && !contract.has_opening_completion_requirement(&command.requirement_id)
    {
        return Err(invalid_input("not a verified opening completion requirement").into());
    }
    if command.actor != "axis" && command.actor != "cw" {
        return Err(invalid_input("prepared command actor must be axis or cw").into());
    }
    let request_id = SessionToken::new(command.request_id)?;
    let receipt = apply_setup_record(
        &mut store,
        policy,
        request_id.as_str(),
        expected_binding.store_version,
        SessionToken::new(command.actor)?,
        SessionToken::new(command.requirement_id)?,
        SessionToken::new(command.value)?,
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_hotseat_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(invalid_input("duplicate command request ID is rejected").into());
        }
    }
    Ok(())
}

fn hotseat_apply_fixed_opening_command(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
    command: HotseatPreparedFixedOpeningCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    let command_version_valid = match command.schema.as_str() {
        "cna-local-hotseat-command/v4" => {
            matches!(
                command.operation.as_str(),
                "fixed-opening-unit-confirmation" | "fixed-opening-group-confirmation"
            ) && command.location_kind.is_none()
        }
        "cna-local-hotseat-command/v5" => {
            command.operation == "fixed-opening-unit-confirmation"
                && command.location_kind.is_some()
        }
        "cna-local-hotseat-command/v6" => {
            command.operation == "fixed-opening-group-confirmation"
                && command.location_kind.as_deref() == Some("holding-box")
        }
        _ => false,
    };
    if !command_version_valid {
        return Err(invalid_input(
            "prepared fixed-opening command schema or operation is unsupported",
        )
        .into());
    }
    if command.actor != "axis" && command.actor != "cw" {
        return Err(invalid_input("prepared fixed-opening actor must be axis or cw").into());
    }
    let source_match = if command.operation == "fixed-opening-group-confirmation" {
        contract.groups().iter().any(|group| {
            group.id() == command.requirement_id
                && group.side().as_str() == command.actor
                && group.location_id() == command.location
                && group.unit_ids() == command.unit_ids.as_slice()
                && (if command.schema == "cna-local-hotseat-command/v6" {
                    group.location_kind() == "holding-box"
                } else {
                    group.location_kind() == "fixed-hex"
                })
        })
    } else {
        command.unit_ids.len() == 1
            && contract.selections().iter().any(|selection| {
                selection.side().as_str() == command.actor
                    && selection.coverage_kind() == "direct-fixed-single-unit-rows"
                    && selection.requirements().iter().any(|requirement| {
                        requirement.id() == command.requirement_id
                            && requirement.unit_id() == command.unit_ids[0]
                            && requirement.location_id() == command.location
                            && match command.schema.as_str() {
                                "cna-local-hotseat-command/v4" => {
                                    requirement.location_kind() == "fixed-hex"
                                }
                                "cna-local-hotseat-command/v5" => {
                                    command.location_kind.as_deref()
                                        == Some(requirement.location_kind())
                                }
                                _ => false,
                            }
                    })
            })
    };
    if !source_match {
        return Err(invalid_input(
            "prepared fixed-opening command does not match an exact verified unit or whole group",
        )
        .into());
    }

    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (mut store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    let expected_binding =
        hotseat_session_binding(policy, contract, snapshot.digest(), snapshot.version())?;
    if command.session != expected_binding {
        return Err(invalid_input(
            "prepared fixed-opening command belongs to a different or stale verified session generation",
        )
        .into());
    }
    let receipt = apply_setup_record(
        &mut store,
        policy,
        SessionToken::new(command.request_id)?.as_str(),
        expected_binding.store_version,
        SessionToken::new(command.actor)?,
        SessionToken::new(command.requirement_id)?,
        SessionToken::new(command.location)?,
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_hotseat_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(invalid_input("duplicate fixed-opening request ID is rejected").into());
        }
    }
    Ok(())
}

fn hotseat_apply_batch_command(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
    command: HotseatPreparedBatchCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    if command.schema != "cna-local-hotseat-command/v2"
        || command.operation != "first-line-truck-splits"
    {
        return Err(invalid_input("prepared batch schema or operation is unsupported").into());
    }
    if command.actor != "axis" && command.actor != "cw" {
        return Err(invalid_input("prepared batch actor must be axis or cw").into());
    }

    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (mut store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    let expected_binding =
        hotseat_session_binding(policy, contract, snapshot.digest(), snapshot.version())?;
    if command.session != expected_binding {
        return Err(invalid_input(
            "prepared batch belongs to a different or stale verified session generation",
        )
        .into());
    }

    let actor = SessionToken::new(command.actor)?;
    let current_view = store
        .store()
        .state()
        .local_hotseat_side_view(&actor, contract)
        .map_err(invalid_input)?;
    let pending = current_view
        .own
        .first_line_truck_splits
        .iter()
        .filter(|split| split.recorded_value.is_none())
        .collect::<Vec<_>>();
    if pending.len() < 2 || command.splits.len() != pending.len() {
        return Err(invalid_input(
            "prepared batch must contain every currently pending first-line truck split for the selected side",
        )
        .into());
    }

    let mut records = Vec::with_capacity(pending.len());
    for (entry, split) in command.splits.iter().zip(pending) {
        if entry.requirement_id != split.requirement_id {
            return Err(invalid_input(
                "prepared batch split identities are missing, duplicated, or out of source order",
            )
            .into());
        }
        if !split
            .choices
            .iter()
            .any(|choice| choice.value == entry.value)
        {
            return Err(invalid_input(
                "prepared batch contains a value not offered by the current verified split",
            )
            .into());
        }
        records.push((
            SessionToken::new(entry.requirement_id.clone())?,
            SessionToken::new(entry.value.clone())?,
        ));
    }

    let request_id = SessionToken::new(command.request_id)?;
    let receipt = apply_setup_records(
        &mut store,
        policy,
        request_id.as_str(),
        expected_binding.store_version,
        actor,
        &records,
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_hotseat_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(invalid_input("duplicate batch request ID is rejected").into());
        }
    }
    Ok(())
}

fn hotseat_apply_player_supply_group_command(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
    command: HotseatPreparedPlayerSupplyGroupCommand,
) -> Result<(), Box<dyn std::error::Error>> {
    if command.schema != "cna-local-hotseat-command/v3" {
        return Err(invalid_input(
            "prepared player-supply command schema or operation is unsupported",
        )
        .into());
    }
    if command.actor != "axis" && command.actor != "cw" {
        return Err(invalid_input("prepared player-supply actor must be axis or cw").into());
    }

    let choice = match command.operation.as_str() {
        "player-supply-group-location" => {
            let Some(location) = command.location.as_deref() else {
                return Err(
                    invalid_input("prepared supply-location command has no location").into(),
                );
            };
            if command.distribution.is_some()
                || !contract.allows_player_supply_group_location(
                    &command.requirement_id,
                    &command.actor,
                    location,
                )
            {
                return Err(invalid_input(
                    "prepared player-supply command is not an offered choice for its owner",
                )
                .into());
            }
            location
        }
        "player-supply-group-distribution" => {
            let Some(distribution) = command.distribution.as_deref() else {
                return Err(
                    invalid_input("prepared Cairo supply command has no distribution").into(),
                );
            };
            if command.location.is_some()
                || !contract.allows_player_supply_group_distribution(
                    &command.requirement_id,
                    &command.actor,
                    distribution,
                )
            {
                return Err(invalid_input(
                    "prepared player-supply distribution is not offered for its owner",
                )
                .into());
            }
            distribution
        }
        _ => {
            return Err(invalid_input(
                "prepared player-supply command schema or operation is unsupported",
            )
            .into());
        }
    };
    if choice.is_empty() {
        return Err(invalid_input("prepared player-supply command choice is empty").into());
    }

    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (mut store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    let expected_binding =
        hotseat_session_binding(policy, contract, snapshot.digest(), snapshot.version())?;
    if command.session != expected_binding {
        return Err(invalid_input(
            "prepared player-supply command belongs to a different or stale verified session generation",
        )
        .into());
    }

    let request_id = SessionToken::new(command.request_id)?;
    let receipt = apply_setup_record(
        &mut store,
        policy,
        request_id.as_str(),
        expected_binding.store_version,
        SessionToken::new(command.actor)?,
        SessionToken::new(command.requirement_id)?,
        SessionToken::new(choice.to_owned())?,
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_hotseat_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(invalid_input("duplicate player-supply request ID is rejected").into());
        }
    }
    Ok(())
}

fn hotseat_record(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    let requirement_id = required(&options.requirement_id, "--requirement-id")?;
    let selection_requirement = contract.selections().iter().any(|selection| {
        selection
            .requirements()
            .iter()
            .any(|requirement| requirement.id() == requirement_id)
    });
    let fixed_group_requirement = contract
        .groups()
        .iter()
        .any(|group| group.id() == requirement_id);
    let truck_split_requirement = contract
        .first_line_truck_splits()
        .iter()
        .any(|split| split.requirement_id == requirement_id.as_str());
    let player_supply_group_requirement =
        contract.has_player_supply_group_requirement(requirement_id);
    let opening_dummy_group_requirement =
        contract.has_opening_dummy_supply_group_requirement(requirement_id);
    let free_requirement = contract.has_axis_free_requirement(requirement_id)
        || contract.has_cw_free_requirement(requirement_id)
        || contract.has_saharan_requirement(requirement_id)
        || contract.has_cairo_requirement(requirement_id)
        || contract.has_alexandria_requirement(requirement_id)
        || contract.has_supplemental_roster_requirement(requirement_id)
        || contract.has_motorisation_requirement(requirement_id)
        || contract.has_motorisation_distribution(requirement_id)
        || contract.has_unattached_motorisation(requirement_id)
        || contract.has_opening_completion_requirement(requirement_id);
    if !free_requirement
        && !selection_requirement
        && !fixed_group_requirement
        && !truck_split_requirement
        && !player_supply_group_requirement
        && !opening_dummy_group_requirement
    {
        return Err(invalid_input(
            "requirement ID is not in the recomputed hotseat selection, groups, truck splits, or supply groups",
        )
        .into());
    }
    let mut store = load_hotseat_durable(options, policy)?;
    let receipt = apply_setup_record(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
        options.actor.clone().expect("validated actor"),
        SessionToken::new(requirement_id.to_owned())?,
        options.value.clone().expect("validated value"),
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_hotseat_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(
                invalid_input("duplicate request ID is rejected by the session handoff").into(),
            );
        }
    }
    Ok(())
}

fn hotseat_start(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_hotseat_durable(options, policy)?;
    apply_start(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
    )
    .map_err(command_error)?;
    Ok(())
}

fn hotseat_choose_order(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupHotseat,
) -> Result<(), Box<dyn std::error::Error>> {
    let initiative = contract.opening_initiative().ok_or_else(|| {
        invalid_input("source-bound opening initiative authority is not verified")
    })?;
    if policy.first_choice_side().as_str() != initiative.holder_side {
        return Err(invalid_input(
            "source-bound opening initiative holder differs from the durable policy",
        )
        .into());
    }
    let mut store = load_hotseat_durable(options, policy)?;
    let receipt = apply_first_order_choice(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
        options.actor.clone().expect("validated actor"),
        options.order.clone().expect("validated order"),
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_hotseat_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(invalid_input("duplicate order-choice request ID is rejected").into());
        }
    }
    Ok(())
}

fn load_hotseat_durable(
    options: &HotseatSessionArguments,
    policy: &SessionPolicy,
) -> Result<DurableEventStore<SessionState>, Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, _) = load_session_store(&repository, policy)?;
    Ok(store)
}

fn print_hotseat_status(
    label: &str,
    store: &EventStore<SessionState>,
    save_digest: &str,
    contract: &VerifiedSetupHotseat,
) -> Result<(), io::Error> {
    print_hotseat_progress_status(
        label,
        store,
        save_digest,
        contract
            .opening_initiative()
            .map(|initiative| initiative.holder_side.as_str()),
    )?;
    if let Some(initiative) = contract.opening_initiative() {
        println!(
            "opening_order_authority=source-verified holder={} opening_stage=GT{}/OS{} fixed_through=GT{}/OS{} decision=holder-chooses-first-or-second start_eligible=false",
            initiative.holder_side,
            initiative.opening_stage.game_turn,
            initiative.opening_stage.opstage,
            initiative.fixed_through.game_turn,
            initiative.fixed_through.opstage,
        );
    } else {
        println!("opening_order_authority=not-source-verified");
    }
    println!(
        "map_lookup=verified typed_cells={}",
        contract.map_cells().len()
    );
    let side_counts = contract
        .selections()
        .iter()
        .map(|selection| {
            format!(
                "{}={}/{}",
                selection.side().as_str(),
                selection.requirements().len(),
                selection.deployment_row_count(),
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    println!(
        "source_binding scenario={} mode={} contract_sha256=sha256:{} bundle_id={} coverage=paired-side-fixed-single-unit-rows supported/deployment_rows={} complete=false start_eligible=false",
        contract.scenario_id(),
        contract.mode(),
        contract.contract_sha256(),
        contract.bundle_identity().bundle_id(),
        side_counts,
    );
    let side_coverage = contract
        .selections()
        .iter()
        .map(|selection| {
            format!(
                "{}={}",
                selection.side().as_str(),
                selection.coverage_kind()
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    println!("side_coverage={side_coverage}");
    // In local hotseat mode a shared status line must not reveal either
    // player's concrete unit identities or deployment locations.
    Ok(())
}

fn print_hotseat_progress_status(
    label: &str,
    store: &EventStore<SessionState>,
    save_digest: &str,
    opening_choice_side: Option<&str>,
) -> Result<(), io::Error> {
    let state = store.state();
    let choice = state
        .first_order_choice()
        .map(FirstOrderChoice::as_str)
        .unwrap_or("none");
    let acting_order = state
        .acting_order()
        .map(|order| format!("{},{}", order[0], order[1]))
        .unwrap_or_else(|| "none".to_owned());
    let state_hash =
        canonical_state_hash(state).map_err(|error| invalid_input(error.to_string()))?;
    let choice_side =
        opening_choice_side.unwrap_or_else(|| state.policy().first_choice_side_label());
    println!(
        "{label} version={} phase={} started={} missing_count={} choice_side={} order_choice={} acting_order={} state_sha256={state_hash} save_sha256={save_digest}",
        store.version(),
        state.phase().as_str(),
        state.is_started(),
        state.missing_requirements().len(),
        choice_side,
        choice,
        acting_order,
    );
    Ok(())
}

fn print_source_selection_status(
    label: &str,
    store: &EventStore<SessionState>,
    save_digest: &str,
    contract: &VerifiedSetupSelection,
) -> Result<(), io::Error> {
    print_status(label, store, save_digest)?;
    let ignored_fields = contract.ignored_fields().join(",");
    println!(
        "source_binding scenario={} side={} requirements={} contract_sha256=sha256:{} bundle_id={} coverage={} deployment_rows={} supported_rows={} uninterpreted_rows={} ignored_fields={} complete=false start_eligible=false",
        contract.scenario_id(),
        contract.side().as_str(),
        contract.requirements().len(),
        contract.contract_sha256(),
        contract.bundle_identity().bundle_id(),
        contract.coverage_kind(),
        contract.deployment_row_count(),
        contract.requirements().len(),
        contract.uninterpreted_row_count(),
        if ignored_fields.is_empty() {
            "none"
        } else {
            &ignored_fields
        },
    );
    for requirement in contract.requirements() {
        println!(
            "verified_requirement id={} unit={} fixed_location={}",
            requirement.id(),
            requirement.unit_id(),
            requirement.location_id(),
        );
    }
    Ok(())
}

fn source_initialize(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupContract,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir(&options.save_dir)?;
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let store = new_session_store(policy)?;
    let json = store.save_json()?;
    let committed = repository.commit_json(store.version(), &json)?;
    print_source_status(
        "initialized",
        &store,
        committed.snapshot().digest(),
        contract,
    )?;
    Ok(())
}

fn source_open(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupContract,
) -> Result<(), Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, snapshot) = load_session_store(&repository, policy)?;
    ensure_snapshot_matches(&store, snapshot.json())?;
    print_source_status("opened", store.store(), snapshot.digest(), contract)?;
    Ok(())
}

fn source_record(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
    contract: &VerifiedSetupContract,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_source_durable(options, policy)?;
    let receipt = apply_setup_record(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
        options.actor.clone().expect("validated actor"),
        SessionToken::new(contract.requirement_id().to_owned())?,
        options.value.clone().expect("validated value"),
    )
    .map_err(command_error)?;
    match receipt.publication {
        CommandPublication::Published(commit) => print_source_status(
            "accepted",
            store.store(),
            commit.snapshot().digest(),
            contract,
        )?,
        CommandPublication::Duplicate => {
            return Err(
                invalid_input("duplicate request ID is rejected by the session handoff").into(),
            );
        }
    }
    Ok(())
}

fn source_start(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = load_source_durable(options, policy)?;
    apply_start(
        &mut store,
        policy,
        required(&options.request_id, "--request-id")?,
        options
            .expected_version
            .expect("validated expected version"),
    )
    .map_err(command_error)?;
    Ok(())
}

fn load_source_durable(
    options: &SourceSessionArguments,
    policy: &SessionPolicy,
) -> Result<DurableEventStore<SessionState>, Box<dyn std::error::Error>> {
    let repository = FileSaveRepository::new(options.save_dir.clone())?;
    let (store, _) = load_session_store(&repository, policy)?;
    Ok(store)
}

fn print_source_status(
    label: &str,
    store: &EventStore<SessionState>,
    save_digest: &str,
    contract: &VerifiedSetupContract,
) -> Result<(), io::Error> {
    print_status(label, store, save_digest)?;
    println!(
        "source_binding scenario={} side={} deployment_index={} unit={} fixed_location={} contract_sha256=sha256:{} bundle_id={} coverage=single-fixed-unit-row complete=false start_eligible=false",
        contract.scenario_id(),
        contract.side().as_str(),
        contract.deployment_index(),
        contract.unit_id(),
        contract.location_id(),
        contract.contract_sha256(),
        contract.bundle_identity().bundle_id(),
    );
    Ok(())
}

pub(super) fn print_usage() {
    eprintln!(
        "usage: cna-headless session <init|open|record|start|choose-order> --save-dir DIR \\\n\
         --side SIDE --side SIDE --choice-side SIDE --need ID:OWNER:VALUE[,VALUE...] (repeat) \\\n\
         record adds --request-id ID --expected-version N --actor SIDE --record ID --value VALUE; \\\n\
         start adds --request-id ID --expected-version N; choose-order adds --request-id ID \\\n\
         --expected-version N --actor SIDE --order first|second."
    );
    eprintln!(
        "source-bound: session source-init|source-open --save-dir DIR --contract FILE \\\n         --scenario ID --side axis|cw --deployment-index N; source-record adds \\\n         --request-id ID --expected-version N --actor SIDE --value HEX; source-start \\\n         adds --request-id ID --expected-version N and is refused for partial contract v1."
    );
    eprintln!(
        "source-bound selection: session source-selection-init|source-selection-open --save-dir DIR --contract FILE --scenario ID --side axis|cw; source-selection-record adds --requirement-id ID --request-id ID --expected-version N --actor SIDE --value HEX; source-selection-start adds --request-id ID --expected-version N and is refused for partial contract v2."
    );
    eprintln!(
        "source-bound hotseat: session source-hotseat-init|source-hotseat-open --save-dir DIR --contract FILE --scenario ID --mode land-only|land-air|land-logistics|land-air-logistics; source-hotseat-view requires --viewer-side axis|cw; source-hotseat-record adds --requirement-id ID --request-id ID --expected-version N --actor SIDE --value HEX_OR_VERIFIED_SPLIT; source-hotseat-apply-command adds --command-file FILE for a strict current-session-bound single or atomic batch local command; source-hotseat-start adds --request-id ID --expected-version N; source-hotseat-choose-order adds --request-id ID --expected-version N --actor SIDE --order first|second and is available only after Start."
    );
}
