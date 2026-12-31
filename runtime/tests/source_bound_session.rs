use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use cna_clock::event_log::{BundleIdentity, EventStore, canonical_state_hash};
use cna_runtime::schedule_application::{SchedulePosition, ScheduledState, load_scheduled_state};
use cna_runtime::session_handoff::{
    SessionPolicy, SessionState, SessionToken, SetupRequirement, load_session_store,
};
use cna_runtime::source_scheduled_arrival::apply_confirmed_r096_no_repeat_arrival;
use cna_runtime::source_setup_contract::verify_setup_hotseat_contract;
use cna_runtime::{CommandPublication, DurableEventStore, FileSaveRepository};
use serde_json::{Value, json};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
const LEGACY_HOTSEAT_PRODUCER_COMMIT: &str = "6ec196ea144f028c2457414037e211a9e91aaf36";

struct Selection {
    scenario: String,
    side: String,
    index: usize,
    unit: String,
    value: String,
}

#[test]
fn compiled_source_bound_record_reverifies_pins_replays_and_never_starts_partial_v1() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-contract.json");
    let selection = produce_first_public_supported_contract(root, &contract_path);
    let save_dir = temporary.path().join("scenario-session");

    let initialized = invoke(&save_dir, &contract_path, &selection, "source-init", &[]);
    assert_success(&initialized, "initialize source-bound save");
    let initial_state = capture_tree(&save_dir).expect("capture initialized save");
    let initial_output = String::from_utf8_lossy(&initialized.stdout);
    assert!(initial_output.contains("started=false"));
    assert!(initial_output.contains("start_eligible=false"));
    assert!(initial_output.contains(&format!("unit={}", selection.unit)));
    assert!(initial_output.contains(&format!("fixed_location={}", selection.value)));

    let wrong_owner = other_side(&selection.side);
    let invalid_owner = invoke(
        &save_dir,
        &contract_path,
        &selection,
        "source-record",
        &record_arguments("wrong-owner", 0, wrong_owner, &selection.value),
    );
    assert_failure_contains(&invalid_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong owner"),
        initial_state,
        "wrong owner must not publish a generation"
    );

    let invalid_value = invoke(
        &save_dir,
        &contract_path,
        &selection,
        "source-record",
        &record_arguments("wrong-value", 0, &selection.side, "Z9999"),
    );
    assert_failure_contains(&invalid_value, "is not allowed for setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong value"),
        initial_state,
        "wrong value must not publish a generation"
    );

    let accepted = invoke(
        &save_dir,
        &contract_path,
        &selection,
        "source-record",
        &record_arguments(
            "record-fixed-placement",
            0,
            &selection.side,
            &selection.value,
        ),
    );
    assert_success(&accepted, "record verified fixed placement");
    let accepted_output = String::from_utf8_lossy(&accepted.stdout);
    assert!(
        accepted_output
            .contains("accepted version=1 phase=session.setup started=false missing=none")
    );
    assert!(accepted_output.contains(&format!("fixed_location={}", selection.value)));
    assert!(
        accepted_output
            .contains("coverage=single-fixed-unit-row complete=false start_eligible=false")
    );
    let accepted_state = capture_tree(&save_dir).expect("capture accepted save");

    let reopened = invoke(&save_dir, &contract_path, &selection, "source-open", &[]);
    assert_success(&reopened, "reopen source-bound save in a separate process");
    let reopened_output = String::from_utf8_lossy(&reopened.stdout);
    assert!(
        reopened_output.contains("opened version=1 phase=session.setup started=false missing=none")
    );
    assert!(
        reopened_output
            .contains("coverage=single-fixed-unit-row complete=false start_eligible=false")
    );
    assert_eq!(
        state_hash(&accepted_output),
        state_hash(&reopened_output),
        "reopen must replay the exact authoritative setup state"
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture reopened save"),
        accepted_state,
        "read-only reopen must not alter saved bytes"
    );

    let duplicate = invoke(
        &save_dir,
        &contract_path,
        &selection,
        "source-record",
        &record_arguments(
            "record-fixed-placement-again",
            1,
            &selection.side,
            &selection.value,
        ),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after duplicate"),
        accepted_state,
        "duplicate requirement must not publish a generation"
    );

    let incomplete_start = invoke(
        &save_dir,
        &contract_path,
        &selection,
        "source-start",
        &start_arguments("partial-contract-start", 1),
    );
    assert_failure_contains(
        &incomplete_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after partial Start"),
        accepted_state,
        "partial contract must not permit Start or mutate the save"
    );

    let changed_selection = Selection {
        scenario: selection.scenario.clone(),
        side: selection.side.clone(),
        index: selection.index + 1,
        unit: selection.unit.clone(),
        value: selection.value.clone(),
    };
    let mismatched = invoke(
        &save_dir,
        &contract_path,
        &changed_selection,
        "source-open",
        &[],
    );
    assert_failure_contains(&mismatched, "source-bound contract verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after selection mismatch"),
        accepted_state,
        "mismatched selection must fail before opening or mutating the save"
    );

    let changed_scenario = Selection {
        scenario: format!("{}-changed", selection.scenario),
        side: selection.side.clone(),
        index: selection.index,
        unit: selection.unit.clone(),
        value: selection.value.clone(),
    };
    let mismatched_scenario = invoke(
        &save_dir,
        &contract_path,
        &changed_scenario,
        "source-open",
        &[],
    );
    assert_failure_contains(
        &mismatched_scenario,
        "source-bound contract verification failed",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after scenario mismatch"),
        accepted_state,
        "a changed scenario identity must fail before opening or mutating the save"
    );

    let contract_bytes = fs::read(&contract_path).expect("read verified contract bytes");
    let mut edited: Value = serde_json::from_slice(&contract_bytes).expect("parse contract");
    edited["source"]["sha256"] = Value::String("f".repeat(64));
    fs::write(
        &contract_path,
        serde_json::to_vec_pretty(&edited).expect("encode edited contract"),
    )
    .expect("write tampered contract for rejection test");
    let changed_source_identity = invoke(&save_dir, &contract_path, &selection, "source-open", &[]);
    assert_failure_contains(
        &changed_source_identity,
        "source-bound contract verification failed",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after changed-source rejection"),
        accepted_state,
        "changed source identity must not reinterpret or alter saved state"
    );
    fs::write(&contract_path, contract_bytes).expect("restore verified contract bytes");
}

#[test]
fn compiled_multi_row_selection_records_replay_and_remain_partial_v2() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-selection.json");
    let selection = produce_first_public_multi_row_selection(root, &contract_path);
    assert!(selection.requirements.len() >= 2);
    let save_dir = temporary.path().join("selection-session");

    let initialized = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-init",
        &[],
    );
    assert_success(&initialized, "initialize multi-row selection save");
    let initial_bytes = capture_tree(&save_dir).expect("capture initialized save");
    let initialized_output = String::from_utf8_lossy(&initialized.stdout);
    assert!(initialized_output.contains("started=false"));
    assert!(initialized_output.contains("start_eligible=false"));
    assert!(initialized_output.contains(&format!("requirements={}", selection.requirements.len())));
    assert!(initialized_output.contains(&format!(
        "deployment_rows={} supported_rows={} uninterpreted_rows={}",
        selection.deployment_row_count,
        selection.requirements.len(),
        selection.uninterpreted_row_count,
    )));
    assert!(initialised_has_all_requirements(
        &initialized_output,
        &selection
    ));

    let first = &selection.requirements[0];
    let wrong_owner = other_side(&selection.side);
    let invalid_owner = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-record",
        &selection_record_arguments(first, "multi-wrong-owner", 0, wrong_owner, &first.value),
    );
    assert_failure_contains(&invalid_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after invalid owner"),
        initial_bytes
    );

    let invalid_value = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-record",
        &selection_record_arguments(first, "multi-wrong-value", 0, &selection.side, "Z9999"),
    );
    assert_failure_contains(&invalid_value, "is not allowed for setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after invalid value"),
        initial_bytes
    );

    let first_record = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-record",
        &selection_record_arguments(
            first,
            "multi-record-first",
            0,
            &selection.side,
            &first.value,
        ),
    );
    assert_success(&first_record, "record first verified placement");
    let first_output = String::from_utf8_lossy(&first_record.stdout);
    assert!(first_output.contains("accepted version=1 phase=session.setup started=false"));
    let first_missing = missing_value(&first_output);
    let second = &selection.requirements[1];
    assert!(first_missing.split(',').any(|value| value == second.id));
    assert!(!first_missing.split(',').any(|value| value == first.id));

    let second_record = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-record",
        &selection_record_arguments(
            second,
            "multi-record-second",
            1,
            &selection.side,
            &second.value,
        ),
    );
    assert_success(&second_record, "record second verified placement");
    let second_output = String::from_utf8_lossy(&second_record.stdout);
    assert!(second_output.contains("accepted version=2 phase=session.setup started=false"));
    let second_missing = missing_value(&second_output);
    assert!(!second_missing.split(',').any(|value| value == first.id));
    assert!(!second_missing.split(',').any(|value| value == second.id));
    let accepted_bytes = capture_tree(&save_dir).expect("capture two accepted records");

    let reopened = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-open",
        &[],
    );
    assert_success(&reopened, "reopen multi-row save in a separate process");
    let reopened_output = String::from_utf8_lossy(&reopened.stdout);
    assert!(reopened_output.contains("opened version=2 phase=session.setup started=false"));
    assert!(initialised_has_all_requirements(
        &reopened_output,
        &selection
    ));
    assert_eq!(state_hash(&second_output), state_hash(&reopened_output));
    assert_eq!(
        capture_tree(&save_dir).expect("capture reopened save"),
        accepted_bytes
    );

    let changed_side = other_side(&selection.side);
    let mismatched_side = invoke_selection_with_identity(
        &save_dir,
        &contract_path,
        "source-selection-open",
        &selection.scenario,
        changed_side,
        &[],
    );
    assert_failure_contains(
        &mismatched_side,
        "source-bound selection verification failed",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after mixed-identity rejection"),
        accepted_bytes
    );

    let duplicate = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-record",
        &selection_record_arguments(first, "multi-duplicate", 2, &selection.side, &first.value),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after duplicate"),
        accepted_bytes
    );

    let incomplete_start = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-start",
        &start_arguments("multi-partial-start", 2),
    );
    assert_failure_contains(
        &incomplete_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after blocked Start"),
        accepted_bytes
    );

    let contract_bytes = fs::read(&contract_path).expect("read verified selection contract");
    let mut edited: Value = serde_json::from_slice(&contract_bytes).expect("parse selection");
    edited["requirements"][0]["location"]["id"] = Value::String("A9999".to_owned());
    fs::write(
        &contract_path,
        serde_json::to_vec_pretty(&edited).expect("encode altered selection"),
    )
    .expect("write tampered selection for rejection test");
    let tampered = invoke_selection(
        &save_dir,
        &contract_path,
        &selection,
        "source-selection-open",
        &[],
    );
    assert_failure_contains(&tampered, "source-bound selection verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after tamper"),
        accepted_bytes
    );
    fs::write(&contract_path, contract_bytes).expect("restore verified selection bytes");
}

#[test]
fn compiled_source_hotseat_binds_opening_initiative_but_keeps_order_choice_dormant() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    assert_eq!(selection.mode, "land-only");

    let save_dir = temporary.path().join("initiative-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound initiative session");
    let initialized_text = String::from_utf8_lossy(&initialized.stdout);
    assert!(initialized_text.contains("choice_side=axis"));
    assert!(initialized_text.contains(
        "opening_order_authority=source-verified holder=axis opening_stage=GT1/OS1 fixed_through=GT1/OS3 decision=holder-chooses-first-or-second start_eligible=false"
    ));
    assert!(initialized_text.contains("started=false"));
    let initial_bytes = capture_tree(&save_dir).expect("capture source-bound session");

    for (request, actor, order) in [
        ("order-too-early-first", "axis", "first"),
        ("order-too-early-second", "axis", "second"),
        ("order-too-early-wrong-side", "cw", "first"),
    ] {
        let command_args = [
            "--request-id",
            request,
            "--expected-version",
            "0",
            "--actor",
            actor,
            "--order",
            order,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-choose-order",
            &command_args,
        );
        assert_failure_contains(
            &rejected,
            "first-order choice is available only after Start",
        );
        assert_eq!(
            capture_tree(&save_dir).expect("capture after early order rejection"),
            initial_bytes,
            "no first/second declaration may be recorded before real Start"
        );
    }

    let blocked_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("initiative-partial-start", 0),
    );
    assert_failure_contains(
        &blocked_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen source-bound initiative in a new process");
    let reopened_text = String::from_utf8_lossy(&reopened.stdout);
    assert!(reopened_text.contains("choice_side=axis"));
    assert!(reopened_text.contains("order_choice=none"));
    assert!(reopened_text.contains("started=false"));
    assert_eq!(state_hash(&initialized_text), state_hash(&reopened_text));
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
}

#[test]
fn compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let verified_contract =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .expect("resolve hotseat cells from the verified bundle map");
    let contract_document: Value = serde_json::from_slice(
        &fs::read(&contract_path).expect("read source-bound hotseat contract"),
    )
    .expect("parse source-bound hotseat contract");
    let mut expected_locations = std::collections::BTreeSet::new();
    for side in ["axis", "cw"] {
        for requirement in contract_document["side_inputs"][side]["requirements"]
            .as_array()
            .expect("side requirements")
        {
            if requirement["location"]["kind"] == "holding-box" {
                assert_eq!(side, "axis");
                assert_eq!(requirement["location"]["id"], "tripolitania");
                assert_eq!(requirement["source_pointer"], "/sides/axis/deployments/25");
                assert_eq!(requirement["unit_id"], "unit:it:4th-fanterie-mtr-regt");
                continue;
            }
            assert_eq!(requirement["location"]["kind"], "fixed-hex");
            expected_locations.insert(
                requirement["location"]["id"]
                    .as_str()
                    .expect("fixed requirement hex")
                    .to_owned(),
            );
        }
        for group in contract_document["fixed_groups"]["by_side"][side]
            .as_array()
            .expect("side fixed groups")
        {
            if group["location"]["kind"] == "holding-box" {
                assert_eq!(group["id"], "setup.axis.deployment.24.group.location");
                assert_eq!(group["location"]["id"], "tripoli");
                continue;
            }
            expected_locations.insert(
                group["location"]["id"]
                    .as_str()
                    .expect("fixed group hex")
                    .to_owned(),
            );
        }
    }
    for candidate in contract_document["conditional_opening_reserve_candidates"]
        .as_array()
        .expect("conditional reserve candidates")
    {
        expected_locations.insert(
            candidate["location"]["hex_id"]
                .as_str()
                .expect("conditional reserve map cell")
                .to_owned(),
        );
    }
    for group in contract_document["player_supply_groups"]["groups"]
        .as_array()
        .expect("player supply groups")
    {
        expected_locations.extend(
            group["location_options"]
                .as_array()
                .expect("complete player supply options")
                .iter()
                .map(|location| location.as_str().unwrap().to_owned()),
        );
    }
    for group in contract_document["opening_dummy_supply_groups"]["groups"]
        .as_array()
        .expect("opening dummy groups")
    {
        expected_locations.extend(
            group["location_options"]
                .as_array()
                .expect("verified dummy options")
                .iter()
                .map(|location| location.as_str().unwrap().to_owned()),
        );
    }
    expected_locations.extend(
        selection
            .initial_supplies
            .iter()
            .filter(|supply| {
                supply.get("location_kind").and_then(Value::as_str) != Some("holding-box")
            })
            .map(|supply| supply["location_id"].as_str().unwrap().to_owned()),
    );
    assert_eq!(selection.scenario, "scenario:grazianis-offensive");
    assert_eq!(selection.mode, "land-only");
    assert_eq!(selection.conditional_reserve_candidates.len(), 1);
    let reserve = &selection.conditional_reserve_candidates[0];
    assert_eq!(reserve["owner"], "axis");
    assert_eq!(reserve["state"], "conditional");
    assert_eq!(reserve["allocation_status"], "unresolved");
    assert_eq!(reserve["selected_alternative"], Value::Null);
    assert_eq!(reserve["active"], false);
    assert_eq!(reserve["trained"], true);
    assert_eq!(reserve["fuelled"], true);
    assert_eq!(reserve["points"], 2);
    assert_eq!(reserve["schema_version"], 2);
    assert_eq!(reserve["alternatives"].as_array().unwrap().len(), 2);
    let recipient_identities = reserve["recipient_identities"]
        .as_array()
        .expect("source-verified recipient identity subset");
    assert!(recipient_identities.len() >= 2);
    let recipient_ids = recipient_identities
        .iter()
        .map(|identity| {
            assert_eq!(identity["side"], "axis");
            assert_eq!(identity["owner"], "it");
            assert_eq!(
                identity["identity_status"],
                "verified-opening-recipient-identity-only"
            );
            assert_eq!(identity["opening_status"], "deployed");
            assert_eq!(identity["assigned_parent"], Value::Null);
            assert_eq!(identity["current_strength_status"], "not-derived");
            assert!(identity.get("current_toe_points").is_none());
            assert!(identity.get("maximum_toe_points").is_none());
            assert!(identity["id_code"].as_str().is_some());
            assert!(identity["oa_formation_id"].as_str().is_some());
            assert!(
                identity["source_pointer"]
                    .as_str()
                    .unwrap()
                    .starts_with("/sides/axis/deployments/")
            );
            identity["unit_id"].as_str().unwrap().to_owned()
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert!(
        recipient_ids.len() >= 2,
        "recipients must be distinct units"
    );
    assert_eq!(
        reserve["source"]["rule_path"],
        "rules/scenarios/10-the-italians.md"
    );
    assert!(reserve["source"]["rule_sha256"].as_str().is_some());
    assert_eq!(reserve["source"]["oa_path"], "data/oa/it.json");
    assert!(reserve["source"]["oa_sha256"].as_str().is_some());
    assert!(
        selection
            .initial_supplies
            .iter()
            .all(|supply| { supply["inventory_id"] != reserve["candidate_id"] })
    );
    assert_eq!(
        verified_contract.map_cells().len(),
        expected_locations.len()
    );
    let source_map: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna/data/map/hexes.json")).expect("read pinned map cells"),
    )
    .expect("parse pinned map cells");
    for cell in verified_contract.map_cells() {
        let id = cell.id().as_str();
        assert!(expected_locations.contains(id));
        let source_cell = source_map["hexes"]
            .as_array()
            .expect("map cells")
            .iter()
            .find(|row| row["id"].as_str() == Some(id))
            .expect("typed cell has source-map membership");
        assert_eq!(
            cell.terrain(),
            source_cell["terrain"].as_str().expect("authored terrain")
        );
    }
    let reserve_location = reserve["location"]["hex_id"].as_str().unwrap();
    let reserve_map_cell = verified_contract
        .map_cells()
        .iter()
        .find(|cell| cell.id().as_str() == reserve_location)
        .expect("reserve location is resolved from the verified map bundle");
    assert_eq!(
        reserve_map_cell.terrain(),
        reserve["location"]["terrain"].as_str().unwrap()
    );
    let axis_requirement = selection
        .requirements
        .iter()
        .find(|requirement| requirement.side == "axis")
        .expect("validated selection contains an Axis row");
    let cw_arrival = selection
        .scheduled_arrivals
        .iter()
        .find(|arrival| arrival["side"].as_str() == Some("cw"))
        .expect("validated source includes a Commonwealth later arrival with a fixed opening row");
    let cw_requirement = selection
        .requirements
        .iter()
        .find(|requirement| {
            requirement.side == "cw"
                && requirement.id
                    == cw_arrival["setup_requirement_id"]
                        .as_str()
                        .expect("arrival setup requirement ID")
        })
        .expect("arrival row maps to the exact fixed Commonwealth setup requirement");
    let initial_missing_count = selection.requirements.len()
        + verified_contract.groups().len()
        + contract_document["first_line_truck_splits"]["allocations"]
            .as_array()
            .expect("verified first-line split list")
            .len()
        + contract_document["player_supply_groups"]["groups"]
            .as_array()
            .expect("verified player supply groups")
            .len()
        + contract_document["opening_dummy_supply_groups"]["groups"]
            .as_array()
            .expect("verified opening dummy supply groups")
            .len()
        + contract_document["axis_free_placements"]["requirements"]
            .as_array()
            .map_or(0, Vec::len)
        + contract_document["cw_free_placements"]["requirements"]
            .as_array()
            .map_or(0, Vec::len)
        + usize::from(contract_document.get("saharan_opening_placement").is_some())
        + contract_document["cairo_opening_placements"]["groups"]
            .as_array()
            .map_or(0, Vec::len)
        + if contract_document
            .get("alexandria_opening_placements")
            .is_some()
        {
            2
        } else {
            0
        }
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract_document["supplemental_fixed_rosters"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let initial_missing_count = initial_missing_count
        + contract_document["opening_motorisation"]["by_side"]["cw"]
            .as_array()
            .map_or(0, Vec::len);
    let initial_missing_count = initial_missing_count
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract_document["opening_motorisation_distributions"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let initial_missing_count = initial_missing_count
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract_document["remaining_motorisation_distributions"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let initial_missing_count = initial_missing_count
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract_document["unattached_motorisation_pools"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let initial_missing_count = initial_missing_count
        + if contract_document.get("opening_completion").is_some() {
            4
        } else {
            0
        };
    let initial_missing_count = initial_missing_count
        + if contract_document.get("opening_organisation").is_some() {
            2
        } else {
            0
        };
    let initial_missing_count =
        initial_missing_count + usize::from(contract_document.get("opening_fleet").is_some());
    let save_dir = temporary.path().join("two-side-session");

    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize paired-side setup session");
    let initialized_output = String::from_utf8_lossy(&initialized.stdout);
    assert!(initialized_output.contains("started=false"));
    assert!(initialized_output.contains("complete=false start_eligible=false"));
    assert!(initialized_output.contains("axis="));
    assert!(initialized_output.contains("cw="));
    assert!(initialized_output.contains(&format!("missing_count={initial_missing_count}")));
    assert!(initialized_output.contains(&format!(
        "map_lookup=verified typed_cells={}",
        verified_contract.map_cells().len()
    )));
    assert_hotseat_output_redacted(&initialized_output, &contract_document);
    let initial_bytes = capture_tree(&save_dir).expect("capture initialized hotseat save");

    let mut previous_v11_contract = contract_document.clone();
    remove_opening_rail_terminal_extension(&mut previous_v11_contract);
    refresh_hotseat_contract_digest(&mut previous_v11_contract);
    assert!(
        previous_v11_contract
            .get("opening_dummy_supply_groups")
            .is_some()
    );
    assert!(previous_v11_contract.get("opening_rail_terminal").is_none());
    let previous_v11_contract_path = temporary.path().join("previous-v11-hotseat.json");
    fs::write(
        &previous_v11_contract_path,
        serde_json::to_vec(&previous_v11_contract).unwrap(),
    )
    .unwrap();
    let previous_v11_save = temporary.path().join("previous-v11-session");
    let previous_v11_init = invoke_hotseat(
        &previous_v11_save,
        &previous_v11_contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &previous_v11_init,
        "initialize prior view schema v11 without rail",
    );
    let previous_v11_view = invoke_hotseat(
        &previous_v11_save,
        &previous_v11_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&previous_v11_view, "show the preserved v11 projection");
    let previous_v11_view: Value = serde_json::from_slice(&previous_v11_view.stdout).unwrap();
    assert_eq!(previous_v11_view["schema"], "cna-local-hotseat-view/v11");
    assert!(
        previous_v11_view["own"]
            .get("opening_dummy_supply_groups")
            .is_some()
    );
    assert!(
        previous_v11_view["own"]
            .get("opening_rail_terminal")
            .is_none()
    );
    let previous_v11_bytes = capture_tree(&previous_v11_save).unwrap();
    let previous_v11_reopen = invoke_hotseat(
        &previous_v11_save,
        &previous_v11_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&previous_v11_reopen, "reopen the preserved v11 setup");
    assert_eq!(
        capture_tree(&previous_v11_save).unwrap(),
        previous_v11_bytes,
        "v11 replay must not acquire the newer rail fact"
    );

    let snapshot_relative = initial_bytes
        .keys()
        .find(|path| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .expect("initialized save contains a committed snapshot")
        .clone();
    let snapshot: Value = serde_json::from_slice(&initial_bytes[&snapshot_relative])
        .expect("parse initial session snapshot");
    let initial_units = snapshot["initial_state"]["policy"]["initial_units"]
        .as_array()
        .expect("typed initial-unit state is persisted in the policy");
    assert!(
        !initial_units.is_empty(),
        "selected validated catalog should resolve at least one explicit understrength unit"
    );
    assert_eq!(
        initial_units,
        snapshot["state"]["policy"]["initial_units"]
            .as_array()
            .expect("current state carries the same immutable source roster")
    );
    let initial_supplies = snapshot["initial_state"]["policy"]["initial_supplies"]
        .as_array()
        .expect("typed opening stock is persisted in the immutable setup policy");
    let expected_initial_supplies = selection
        .initial_supplies
        .iter()
        .map(|resolved| {
            let mut typed = resolved.clone();
            let object = typed.as_object_mut().expect("supply is an object");
            let location = object
                .remove("location_id")
                .expect("resolved supply location ID");
            object.insert("location".to_owned(), location);
            typed
        })
        .collect::<Vec<_>>();
    assert_eq!(
        initial_supplies.as_slice(),
        expected_initial_supplies.as_slice()
    );
    assert_eq!(initial_supplies.len(), 21);
    let axis_supplies = initial_supplies
        .iter()
        .filter(|supply| supply["owner"] == "axis")
        .collect::<Vec<_>>();
    let cw_supplies = initial_supplies
        .iter()
        .filter(|supply| supply["owner"] == "cw")
        .collect::<Vec<_>>();
    assert_eq!(axis_supplies.len(), 15);
    assert_eq!(cw_supplies.len(), 6);
    assert_eq!(
        initial_supplies
            .iter()
            .map(|supply| supply["inventory_id"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        initial_supplies.len(),
        "source-derived Axis and Commonwealth stock has no duplicate counters"
    );
    let scenario_source_for_axis: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna/data/scenarios/grazianis-offensive.json"))
            .expect("read pinned Axis supply source"),
    )
    .expect("parse pinned Axis supply source");
    let axis_rows =
        scenario_source_for_axis["abstractions"]["air_and_logistics"]["replaces"]["axis"]["supply"]
            .as_array()
            .expect("pinned Axis supply rows");
    let axis_places: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna/data/map/places.json")).expect("read pinned named places"),
    )
    .expect("parse pinned named places");
    let expected_axis_place_ids = std::collections::BTreeSet::from([
        "tobruk".to_owned(),
        "bardia".to_owned(),
        "benghazi".to_owned(),
        "el-qaqa".to_owned(),
    ]);
    let actual_axis_place_ids = axis_supplies
        .iter()
        .filter(|supply| supply["location_kind"] != "holding-box")
        .map(|supply| supply["place_id"].as_str().unwrap().to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(actual_axis_place_ids, expected_axis_place_ids);
    let expected_axis_stocks = std::collections::BTreeMap::from([
        ("bardia", ("C4321", 2_u64, 10_u64, 40_u64)),
        ("benghazi", ("A4827", 1_u64, 10_u64, 10_u64)),
        ("el-qaqa", ("C0716", 1_u64, 20_u64, 6_u64)),
        ("tobruk", ("C4807", 3_u64, 15_u64, 50_u64)),
    ]);
    for (place_id, (location, count, ammo, fuel)) in expected_axis_stocks {
        let group = axis_supplies
            .iter()
            .filter(|supply| {
                supply["location_kind"] != "holding-box" && supply["place_id"] == place_id
            })
            .collect::<Vec<_>>();
        assert_eq!(group.len(), count as usize);
        assert!(group.iter().all(|supply| {
            supply["location"] == location
                && supply["ammo_points"] == ammo
                && supply["fuel_points"] == fuel
        }));
    }
    let tripoli_axis_stock = axis_supplies
        .iter()
        .filter(|supply| supply["location_kind"] == "holding-box")
        .collect::<Vec<_>>();
    assert_eq!(tripoli_axis_stock.len(), 8);
    assert_eq!(
        tripoli_axis_stock
            .iter()
            .map(|supply| supply["inventory_id"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        8
    );
    assert!(tripoli_axis_stock.iter().all(|supply| {
        supply["owner"] == "axis"
            && supply["location"] == "tripoli"
            && supply["place_id"] == "tripoli"
            && supply["place_kind"] == "holding-box"
            && supply["terrain"] == "off-map"
            && supply["ammo_points"] == 5
            && supply["fuel_points"] == 60
            && supply["supply_limit"] == 0
            && supply["source_group_count"] == 8
    }));
    assert_eq!(
        tripoli_axis_stock
            .iter()
            .map(|supply| supply["source_group_index"].as_u64().unwrap())
            .collect::<std::collections::BTreeSet<_>>(),
        (1..=8).collect()
    );
    let el_qaqa_stock = axis_supplies
        .iter()
        .filter(|supply| supply["location"] == "C0716")
        .collect::<Vec<_>>();
    assert_eq!(el_qaqa_stock.len(), 1);
    let el_qaqa_stock = el_qaqa_stock[0];
    assert_eq!(
        el_qaqa_stock["inventory_id"],
        "starting-supply-axis-replaces-7-1"
    );
    assert_eq!(el_qaqa_stock["owner"], "axis");
    assert_eq!(el_qaqa_stock["kind"], "regular-supply-unit");
    assert_eq!(el_qaqa_stock["location_kind"], "hex");
    assert_eq!(el_qaqa_stock["location"], "C0716");
    assert_eq!(el_qaqa_stock["place_id"], "el-qaqa");
    assert_eq!(el_qaqa_stock["place_kind"], "oasis");
    assert_eq!(el_qaqa_stock["terrain"], "clear");
    assert_eq!(el_qaqa_stock["ammo_points"], 20);
    assert_eq!(el_qaqa_stock["fuel_points"], 6);
    assert_eq!(el_qaqa_stock["supply_limit"], 3);
    assert_eq!(
        el_qaqa_stock["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/7"
    );
    assert!(el_qaqa_stock.get("source_group_count").is_none());
    assert!(el_qaqa_stock.get("forced_setup_rule").is_none());
    for (source_index, row) in axis_rows.iter().enumerate() {
        let Some(place_id) = row["placement"]["place"].as_str() else {
            continue;
        };
        if !actual_axis_place_ids.contains(place_id) {
            continue;
        }
        let place = axis_places["places"]
            .as_array()
            .unwrap()
            .iter()
            .find(|place| place["id"] == place_id)
            .expect("source-fixed Axis place has a pinned map identity");
        let location = place["hex"].as_str().unwrap();
        assert_eq!(place["kind"], "major-city");
        let source_pointer =
            format!("/abstractions/air_and_logistics/replaces/axis/supply/{source_index}");
        let typed_group = axis_supplies
            .iter()
            .filter(|supply| supply["source_pointer"] == source_pointer)
            .collect::<Vec<_>>();
        assert_eq!(typed_group.len(), row["count"].as_u64().unwrap() as usize);
        for (ordinal, supply) in typed_group.iter().enumerate() {
            assert_eq!(
                supply["inventory_id"],
                format!(
                    "starting-supply-axis-replaces-{source_index}-{}",
                    ordinal + 1
                )
            );
            assert_eq!(supply["owner"], "axis");
            assert_eq!(supply["kind"], "regular-supply-unit");
            assert_eq!(supply["location"], location);
            assert_eq!(supply["place_id"], place_id);
            assert_eq!(supply["place_kind"], place["kind"]);
            assert_eq!(supply["ammo_points"], row["ammo"]);
            assert_eq!(supply["fuel_points"], row["fuel"]);
            assert_eq!(supply["supply_limit"], 5);
            assert_eq!(supply["source_pointer"], source_pointer);
            assert!(supply.get("forced_setup_rule").is_none());
            if row["count"].as_u64().unwrap() > 1 {
                assert_eq!(supply["source_group_count"], row["count"]);
                assert_eq!(supply["source_group_index"], ordinal as u64 + 1);
            }
        }
    }
    assert_eq!(
        initial_supplies,
        snapshot["state"]["policy"]["initial_supplies"]
            .as_array()
            .expect("current state carries the same immutable opening stock")
    );
    let mut legacy_v10_contract = contract_document.clone();
    legacy_v10_contract["initial_supply_state_schema_version"] = Value::from(1);
    remove_opening_dummy_and_rail_extensions(&mut legacy_v10_contract);
    legacy_v10_contract
        .as_object_mut()
        .expect("legacy contract is an object")
        .remove("player_supply_groups");
    legacy_v10_contract
        .as_object_mut()
        .expect("legacy contract is an object")
        .remove("contract_sha256");
    let legacy_digest = canonical_state_hash(&legacy_v10_contract)
        .expect("hash legacy v10 contract")
        .strip_prefix("sha256:")
        .expect("canonical digest prefix")
        .to_owned();
    legacy_v10_contract["contract_sha256"] = Value::String(legacy_digest);
    let legacy_contract_path = temporary.path().join("legacy-v10-hotseat.json");
    fs::write(
        &legacy_contract_path,
        serde_json::to_vec_pretty(&legacy_v10_contract).expect("encode legacy v10 contract"),
    )
    .expect("write legacy v10 contract");
    let legacy_save = temporary.path().join("legacy-v10-single-supply-session");
    let legacy_init = invoke_hotseat(
        &legacy_save,
        &legacy_contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &legacy_init,
        "initialize a previously supported v10 contract",
    );
    let legacy_snapshot = capture_tree(&legacy_save).expect("capture legacy v10 save");
    let legacy_json: Value = serde_json::from_slice(
        legacy_snapshot
            .iter()
            .find(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("legacy save snapshot"),
    )
    .expect("parse legacy snapshot");
    assert_eq!(
        legacy_json["initial_state"]["policy"]["initial_supplies"]
            .as_array()
            .expect("legacy source stock")
            .len(),
        1
    );
    assert!(String::from_utf8_lossy(&legacy_init.stdout).contains("start_eligible=false"));
    let legacy_reopened = invoke_hotseat(
        &legacy_save,
        &legacy_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&legacy_reopened, "reopen a previously supported v10 save");
    assert_eq!(
        capture_tree(&legacy_save).expect("capture read-only legacy reopen"),
        legacy_snapshot,
        "legacy v10 supply interpretation must remain unchanged on reopen"
    );
    let mut legacy_v10_player_supply_contract = contract_document.clone();
    legacy_v10_player_supply_contract["initial_supply_state_schema_version"] = Value::from(2);
    remove_opening_dummy_and_rail_extensions(&mut legacy_v10_player_supply_contract);
    downgrade_player_supply_group_projection(&mut legacy_v10_player_supply_contract);
    legacy_v10_player_supply_contract
        .as_object_mut()
        .expect("legacy v10 player-supply contract is an object")
        .remove("contract_sha256");
    let legacy_v10_player_supply_digest = canonical_state_hash(&legacy_v10_player_supply_contract)
        .expect("hash legacy v10 player-supply contract")
        .strip_prefix("sha256:")
        .expect("canonical digest prefix")
        .to_owned();
    legacy_v10_player_supply_contract["contract_sha256"] =
        Value::String(legacy_v10_player_supply_digest);
    let legacy_v10_player_supply_path = temporary.path().join("legacy-v10-player-supply.json");
    fs::write(
        &legacy_v10_player_supply_path,
        serde_json::to_vec_pretty(&legacy_v10_player_supply_contract)
            .expect("encode legacy v10 player-supply contract"),
    )
    .expect("write legacy v10 player-supply contract");
    let legacy_v10_player_supply_save = temporary.path().join("legacy-v10-player-supply-session");
    let legacy_v10_player_supply_init = invoke_hotseat(
        &legacy_v10_player_supply_save,
        &legacy_v10_player_supply_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &legacy_v10_player_supply_init,
        "initialize the previous v10 supply schema without adding Axis stock",
    );
    let legacy_v10_player_supply_snapshot =
        capture_tree(&legacy_v10_player_supply_save).expect("capture previous v10 supply save");
    let legacy_v10_player_supply_json: Value = serde_json::from_slice(
        legacy_v10_player_supply_snapshot
            .iter()
            .find(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("previous v10 save snapshot"),
    )
    .expect("parse previous v10 supply save");
    let legacy_v10_stocks =
        legacy_v10_player_supply_json["initial_state"]["policy"]["initial_supplies"]
            .as_array()
            .expect("previous v10 immutable supply state");
    assert_eq!(legacy_v10_stocks.len(), 6);
    assert!(
        legacy_v10_stocks
            .iter()
            .all(|supply| supply["owner"] == "cw")
    );
    assert!(!legacy_v10_player_supply_init.stdout.is_empty());
    let legacy_v10_player_supply_reopened = invoke_hotseat(
        &legacy_v10_player_supply_save,
        &legacy_v10_player_supply_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &legacy_v10_player_supply_reopened,
        "reopen the previous v10 supply schema without materializing newer Axis stock",
    );
    assert_eq!(
        capture_tree(&legacy_v10_player_supply_save).expect("capture legacy v10 replay"),
        legacy_v10_player_supply_snapshot,
        "replay of schema v10 supply v2 must not silently add Axis stock"
    );
    let mut legacy_v3_supply_contract = contract_document.clone();
    legacy_v3_supply_contract["initial_supply_state_schema_version"] = Value::from(3);
    remove_opening_dummy_and_rail_extensions(&mut legacy_v3_supply_contract);
    downgrade_player_supply_group_projection(&mut legacy_v3_supply_contract);
    refresh_hotseat_contract_digest(&mut legacy_v3_supply_contract);
    let legacy_v3_supply_path = temporary.path().join("legacy-v10-named-supply.json");
    fs::write(
        &legacy_v3_supply_path,
        serde_json::to_vec_pretty(&legacy_v3_supply_contract)
            .expect("encode previous v3 starting-supply contract"),
    )
    .expect("write previous v3 starting-supply contract");
    let legacy_v3_supply_save = temporary.path().join("legacy-v10-named-supply-session");
    let legacy_v3_supply_init = invoke_hotseat(
        &legacy_v3_supply_save,
        &legacy_v3_supply_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &legacy_v3_supply_init,
        "initialize the previous v3 named-city supply schema",
    );
    let legacy_v3_snapshot =
        capture_tree(&legacy_v3_supply_save).expect("capture previous v3 named-city supply save");
    let legacy_v3_json: Value = serde_json::from_slice(
        legacy_v3_snapshot
            .iter()
            .find(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("previous v3 snapshot"),
    )
    .expect("parse previous v3 snapshot");
    let legacy_v3_stocks = legacy_v3_json["initial_state"]["policy"]["initial_supplies"]
        .as_array()
        .expect("previous v3 fixed supply state");
    assert_eq!(legacy_v3_stocks.len(), 12);
    assert!(legacy_v3_stocks.iter().all(|supply| {
        supply.get("location_kind").is_none() && supply["location"] != "tripoli"
    }));
    let legacy_v3_reopened = invoke_hotseat(
        &legacy_v3_supply_save,
        &legacy_v3_supply_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &legacy_v3_reopened,
        "reopen previous v3 stock without adding Tripoli counters",
    );
    assert_eq!(
        capture_tree(&legacy_v3_supply_save).expect("capture previous v3 replay"),
        legacy_v3_snapshot,
        "v3 replay must not silently acquire the newer Tripoli group"
    );
    let mut legacy_v4_supply_contract = contract_document.clone();
    legacy_v4_supply_contract["initial_supply_state_schema_version"] = Value::from(4);
    remove_opening_dummy_and_rail_extensions(&mut legacy_v4_supply_contract);
    downgrade_player_supply_group_projection(&mut legacy_v4_supply_contract);
    refresh_hotseat_contract_digest(&mut legacy_v4_supply_contract);
    let legacy_v4_supply_path = temporary.path().join("legacy-v4-tripoli-supply.json");
    fs::write(
        &legacy_v4_supply_path,
        serde_json::to_vec_pretty(&legacy_v4_supply_contract)
            .expect("encode previous v4 starting-supply contract"),
    )
    .expect("write previous v4 starting-supply contract");
    let legacy_v4_supply_save = temporary.path().join("legacy-v4-tripoli-supply-session");
    let legacy_v4_supply_init = invoke_hotseat(
        &legacy_v4_supply_save,
        &legacy_v4_supply_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &legacy_v4_supply_init,
        "initialize the previous v4 Tripoli supply schema",
    );
    let legacy_v4_snapshot =
        capture_tree(&legacy_v4_supply_save).expect("capture previous v4 starting-supply save");
    let legacy_v4_json: Value = serde_json::from_slice(
        legacy_v4_snapshot
            .iter()
            .find(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("previous v4 snapshot"),
    )
    .expect("parse previous v4 snapshot");
    let legacy_v4_stocks = legacy_v4_json["initial_state"]["policy"]["initial_supplies"]
        .as_array()
        .expect("previous v4 fixed supply state");
    assert_eq!(legacy_v4_stocks.len(), 20);
    assert!(legacy_v4_stocks.iter().any(|supply| {
        supply["location_kind"] == "holding-box" && supply["location"] == "tripoli"
    }));
    assert!(
        legacy_v4_stocks
            .iter()
            .all(|supply| supply["location"] != "C0716"),
        "reopening a previous v4 contract must not silently add C0716 stock"
    );
    let legacy_v4_reopened = invoke_hotseat(
        &legacy_v4_supply_save,
        &legacy_v4_supply_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &legacy_v4_reopened,
        "reopen previous v4 stock without adding C0716",
    );
    assert_eq!(
        capture_tree(&legacy_v4_supply_save).expect("capture previous v4 replay"),
        legacy_v4_snapshot,
        "v4 replay must not silently acquire the newer C0716 counter"
    );
    let persisted_reserves =
        snapshot["initial_state"]["policy"]["conditional_opening_reserve_candidates"]
            .as_array()
            .expect("conditional reserve candidate is typed in immutable session state");
    assert_eq!(
        persisted_reserves,
        &selection.conditional_reserve_candidates
    );
    assert_eq!(
        persisted_reserves,
        snapshot["state"]["policy"]["conditional_opening_reserve_candidates"]
            .as_array()
            .expect("current state carries the same conditional candidate")
    );
    assert!(persisted_reserves.iter().all(|candidate| {
        candidate["active"] == false
            && candidate["selected_alternative"].is_null()
            && candidate["allocation_status"] == "unresolved"
            && candidate["trained"] == true
            && candidate["fuelled"] == true
            && candidate["recipient_identities"].as_array().unwrap().len() >= 2
    }));
    assert!(
        initial_supplies
            .iter()
            .all(|supply| { supply["inventory_id"] != persisted_reserves[0]["candidate_id"] })
    );
    assert_eq!(
        contract_document["selection"]["mode"], "land-only",
        "candidate is bound to the selected source-backed module mode"
    );
    for (case, field, replacement) in [
        ("owner", "owner", Value::String("cw".to_owned())),
        ("quantity", "points", Value::from(1)),
        ("trained", "trained", Value::Bool(false)),
        ("fuelled", "fuelled", Value::Bool(false)),
        ("active", "active", Value::Bool(true)),
        (
            "selected-branch",
            "selected_alternative",
            Value::String("invented-branch".to_owned()),
        ),
    ] {
        let tampered_save = temporary.path().join(format!("tampered-reserve-{case}"));
        let tampered_before = copy_with_snapshot_mutation(
            &initial_bytes,
            &snapshot_relative,
            &tampered_save,
            |forged| {
                forged["initial_state"]["policy"]["conditional_opening_reserve_candidates"][0]
                    [field] = replacement.clone();
                forged["state"]["policy"]["conditional_opening_reserve_candidates"][0][field] =
                    replacement.clone();
            },
        );
        let rejected = invoke_hotseat(
            &tampered_save,
            &contract_path,
            &selection,
            "source-hotseat-open",
            &[],
        );
        assert!(
            !rejected.status.success(),
            "tampered reserve {case} must fail closed"
        );
        assert_eq!(
            capture_tree(&tampered_save).expect("capture after conditional reserve rejection"),
            tampered_before,
            "tampered reserve {case} must not rewrite the save"
        );
    }
    let tampered_location_save = temporary.path().join("tampered-reserve-location");
    let tampered_location_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &tampered_location_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                forged[policy_path]["policy"]["conditional_opening_reserve_candidates"][0]["location"]
                    ["hex_id"] = Value::String("A0001".to_owned());
            }
        },
    );
    let rejected_location = invoke_hotseat(
        &tampered_location_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!rejected_location.status.success());
    assert_eq!(
        capture_tree(&tampered_location_save).expect("capture after reserve location rejection"),
        tampered_location_before
    );
    let tampered_source_save = temporary.path().join("tampered-reserve-source");
    let tampered_source_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &tampered_source_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                forged[policy_path]["policy"]["conditional_opening_reserve_candidates"][0]["source"]
                    ["map_sha256"] = Value::String("0".repeat(64));
            }
        },
    );
    let rejected_source = invoke_hotseat(
        &tampered_source_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!rejected_source.status.success());
    assert_eq!(
        capture_tree(&tampered_source_save).expect("capture after reserve source rejection"),
        tampered_source_before
    );
    for (case, replacement) in [
        ("duplicate-recipient", Value::Null),
        ("wrong-recipient-side", Value::String("cw".to_owned())),
        (
            "forged-strength-status",
            Value::String("verified".to_owned()),
        ),
    ] {
        let tampered_recipient_save = temporary.path().join(format!("tampered-{case}"));
        let tampered_recipient_before = copy_with_snapshot_mutation(
            &initial_bytes,
            &snapshot_relative,
            &tampered_recipient_save,
            |forged| {
                let identities = {
                    let identities =
                        forged["initial_state"]["policy"]["conditional_opening_reserve_candidates"]
                            [0]["recipient_identities"]
                            .as_array_mut()
                            .expect("candidate recipient identity array");
                    if case == "duplicate-recipient" {
                        let first = identities[0]["unit_id"].clone();
                        identities[1]["unit_id"] = first;
                    } else {
                        let field = if case == "wrong-recipient-side" {
                            "side"
                        } else {
                            "current_strength_status"
                        };
                        identities[1][field] = replacement.clone();
                    }
                    identities.clone()
                };
                forged["state"]["policy"]["conditional_opening_reserve_candidates"][0]["recipient_identities"] =
                    identities.into();
            },
        );
        let rejected_recipient = invoke_hotseat(
            &tampered_recipient_save,
            &contract_path,
            &selection,
            "source-hotseat-open",
            &[],
        );
        assert!(
            !rejected_recipient.status.success(),
            "tampered recipient identity {case} must fail closed"
        );
        assert_eq!(
            capture_tree(&tampered_recipient_save)
                .expect("capture after recipient identity rejection"),
            tampered_recipient_before,
            "tampered recipient identity {case} must not rewrite the save"
        );
    }
    let contract_bytes = fs::read(&contract_path).expect("capture original reserve contract");
    let mut altered_contract: Value =
        serde_json::from_slice(&contract_bytes).expect("parse original reserve contract");
    altered_contract["conditional_opening_reserve_candidates"][0]["alternatives"]
        .as_array_mut()
        .expect("both source alternatives")
        .pop();
    fs::write(
        &contract_path,
        serde_json::to_vec_pretty(&altered_contract).expect("encode altered reserve source"),
    )
    .expect("write altered reserve contract");
    let reserve_branch_changed = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!reserve_branch_changed.status.success());
    assert_eq!(
        capture_tree(&save_dir).expect("capture after changed source branch rejection"),
        initial_bytes,
        "a changed reserve branch cannot rewrite the save"
    );
    fs::write(&contract_path, contract_bytes).expect("restore verified reserve contract");
    let axis_supply_index = initial_supplies
        .iter()
        .position(|supply| supply["owner"] == "axis")
        .expect("source-derived Axis starting stock");
    let el_qaqa_supply_index = initial_supplies
        .iter()
        .position(|supply| supply["location"] == "C0716")
        .expect("source-derived C0716 starting stock");
    let tripoli_supply_index = initial_supplies
        .iter()
        .position(|supply| supply["location_kind"] == "holding-box")
        .expect("source-derived Tripoli holding-box stock");
    let tampered_supply_save = temporary.path().join("tampered-initial-supply-location");
    let tampered_supply_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &tampered_supply_save,
        |forged| {
            forged["initial_state"]["policy"]["initial_supplies"][axis_supply_index]["location"] =
                Value::String("A0001".to_owned());
            forged["state"]["policy"]["initial_supplies"][axis_supply_index]["location"] =
                Value::String("A0001".to_owned());
        },
    );
    let conflicting_supply = invoke_hotseat(
        &tampered_supply_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(
        &conflicting_supply,
        "saved setup policy differs from the requested immutable policy",
    );
    assert_eq!(
        capture_tree(&tampered_supply_save).expect("capture after altered stock rejection"),
        tampered_supply_before,
        "altered opening stock must fail without rewriting the saved bytes"
    );
    let altered_c0716_save = temporary.path().join("altered-c0716-opening-supply");
    let altered_c0716_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &altered_c0716_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                forged[policy_path]["policy"]["initial_supplies"][el_qaqa_supply_index]["location"] =
                    Value::String("C0717".to_owned());
            }
        },
    );
    let altered_c0716 = invoke_hotseat(
        &altered_c0716_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!altered_c0716.status.success());
    assert_eq!(
        capture_tree(&altered_c0716_save).expect("capture after C0716 mismatch rejection"),
        altered_c0716_before,
        "a direct-hex stock row cannot be moved without rewriting save bytes"
    );
    let wrong_box_save = temporary.path().join("wrong-tripoli-box-initial-supply");
    let wrong_box_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &wrong_box_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                let stock =
                    &mut forged[policy_path]["policy"]["initial_supplies"][tripoli_supply_index];
                stock["location"] = Value::String("tripolitania".to_owned());
            }
        },
    );
    let wrong_box = invoke_hotseat(
        &wrong_box_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!wrong_box.status.success());
    assert_eq!(
        capture_tree(&wrong_box_save).expect("capture after wrong-box rejection"),
        wrong_box_before,
        "a different off-map box must be rejected without rewriting save bytes"
    );
    let tripoli_as_city_save = temporary.path().join("tripoli-stock-as-city");
    let tripoli_as_city_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &tripoli_as_city_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                forged[policy_path]["policy"]["initial_supplies"][tripoli_supply_index]["location"] =
                    Value::String("A4827".to_owned());
            }
        },
    );
    let tripoli_as_city = invoke_hotseat(
        &tripoli_as_city_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!tripoli_as_city.status.success());
    assert_eq!(
        capture_tree(&tripoli_as_city_save).expect("capture after box-to-city rejection"),
        tripoli_as_city_before,
        "a map city cannot substitute for the typed Tripoli holding box"
    );
    let duplicate_tripoli_save = temporary.path().join("duplicate-tripoli-counter");
    let duplicate_tripoli_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &duplicate_tripoli_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                let supplies = forged[policy_path]["policy"]["initial_supplies"]
                    .as_array_mut()
                    .expect("persisted supply counters");
                let duplicate = supplies[tripoli_supply_index].clone();
                supplies.push(duplicate);
            }
        },
    );
    let duplicate_tripoli = invoke_hotseat(
        &duplicate_tripoli_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!duplicate_tripoli.status.success());
    assert_eq!(
        capture_tree(&duplicate_tripoli_save).expect("capture after duplicate-box rejection"),
        duplicate_tripoli_before,
        "a duplicate Tripoli counter must be rejected without rewriting save bytes"
    );
    let wrong_box_owner_save = temporary.path().join("wrong-tripoli-owner");
    let wrong_box_owner_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &wrong_box_owner_save,
        |forged| {
            for policy_path in ["initial_state", "state"] {
                forged[policy_path]["policy"]["initial_supplies"][tripoli_supply_index]["owner"] =
                    Value::String("cw".to_owned());
            }
        },
    );
    let wrong_box_owner = invoke_hotseat(
        &wrong_box_owner_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!wrong_box_owner.status.success());
    assert_eq!(
        capture_tree(&wrong_box_owner_save).expect("capture after wrong-owner rejection"),
        wrong_box_owner_before,
        "Tripoli opening stock is Axis-owned and cannot be reassigned"
    );
    let duplicate_supply_save = temporary.path().join("duplicated-axis-initial-supply");
    let duplicate_supply_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &duplicate_supply_save,
        |forged| {
            let initial_policy = &mut forged["initial_state"]["policy"];
            let stock = initial_policy["initial_supplies"][axis_supply_index].clone();
            initial_policy["initial_supplies"]
                .as_array_mut()
                .expect("initial policy opening stock list")
                .push(stock);
            let current_policy = &mut forged["state"]["policy"];
            let stock = current_policy["initial_supplies"][axis_supply_index].clone();
            current_policy["initial_supplies"]
                .as_array_mut()
                .expect("current policy opening stock list")
                .push(stock);
        },
    );
    let duplicate_supply = invoke_hotseat(
        &duplicate_supply_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(
        &duplicate_supply,
        "saved setup policy differs from the requested immutable policy",
    );
    assert_eq!(
        capture_tree(&duplicate_supply_save).expect("capture after duplicate-stock rejection"),
        duplicate_supply_before,
        "duplicate opening stock must fail without rewriting the saved bytes"
    );
    let extra_mersa_supply_save = temporary.path().join("extra-mersa-opening-supply");
    let extra_mersa_supply_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &extra_mersa_supply_save,
        |forged| {
            let existing = forged["initial_state"]["policy"]["initial_supplies"]
                .as_array()
                .expect("opening supply records")
                .iter()
                .find(|supply| supply["location"] == "D3714")
                .expect("Mersa Matruh supply group");
            let mut sixth = existing.clone();
            sixth["inventory_id"] = Value::String("starting-supply-cw-replaces-0-6".to_owned());
            sixth["source_group_index"] = Value::from(6);
            for policy_path in ["initial_state", "state"] {
                forged[policy_path]["policy"]["initial_supplies"]
                    .as_array_mut()
                    .expect("persisted supply records")
                    .push(sixth.clone());
            }
        },
    );
    let extra_mersa_supply = invoke_hotseat(
        &extra_mersa_supply_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!extra_mersa_supply.status.success());
    assert_eq!(
        capture_tree(&extra_mersa_supply_save).expect("capture after sixth Mersa unit rejection"),
        extra_mersa_supply_before,
        "a sixth Mersa unit must be rejected without rewriting the save"
    );
    let wrong_owner_save = temporary.path().join("wrong-owner-axis-initial-supply");
    let wrong_owner_before = copy_with_snapshot_mutation(
        &initial_bytes,
        &snapshot_relative,
        &wrong_owner_save,
        |forged| {
            let actual_owner = forged["initial_state"]["policy"]["initial_supplies"]
                [axis_supply_index]["owner"]
                .as_str()
                .expect("source-derived supply owner");
            let wrong_owner = if actual_owner == "cw" { "axis" } else { "cw" };
            forged["initial_state"]["policy"]["initial_supplies"][axis_supply_index]["owner"] =
                Value::String(wrong_owner.to_owned());
            forged["state"]["policy"]["initial_supplies"][axis_supply_index]["owner"] =
                Value::String(wrong_owner.to_owned());
        },
    );
    let wrong_owner_supply = invoke_hotseat(
        &wrong_owner_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(!wrong_owner_supply.status.success());
    assert_eq!(
        capture_tree(&wrong_owner_save).expect("capture after wrong-owner rejection"),
        wrong_owner_before,
        "wrong-owner opening stock must fail without rewriting the saved bytes"
    );
    let stock = &initial_supplies[0];
    let source_pointer = stock["source_pointer"]
        .as_str()
        .expect("source row pointer");
    let source_index = source_pointer
        .rsplit('/')
        .next()
        .expect("source pointer has row index")
        .parse::<usize>()
        .expect("source row index is numeric");
    let scenario_path = contract_document["source"]["path"]
        .as_str()
        .expect("verified scenario source path");
    let scenario_source: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna").join(scenario_path)).expect("read scenario source row"),
    )
    .expect("parse scenario source row");
    let source_row = &scenario_source["abstractions"]["air_and_logistics"]["replaces"]
        [stock["owner"].as_str().expect("supply owner")]["supply"][source_index];
    assert_eq!(source_row["kind"].as_str(), Some("supply-unit"));
    assert_eq!(source_row["count"].as_u64(), Some(1));
    assert_eq!(source_row["ammo"], stock["ammo_points"]);
    assert_eq!(source_row["fuel"], stock["fuel_points"]);
    assert_eq!(stock["kind"].as_str(), Some("regular-supply-unit"));
    assert_eq!(stock["place_id"], source_row["placement"]["place"]);
    let places: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna/data/map/places.json"))
            .expect("read pinned named-place catalog"),
    )
    .expect("parse named-place catalog");
    let place = places["places"]
        .as_array()
        .expect("named places")
        .iter()
        .find(|place| place["id"] == stock["place_id"])
        .expect("typed stock location maps to the named place");
    assert_eq!(place["hex"], stock["location"]);
    assert_eq!(place["kind"], stock["place_kind"]);
    let stock_cell = verified_contract
        .map_cells()
        .iter()
        .find(|cell| cell.id().as_str() == stock["location"].as_str().unwrap())
        .expect("typed stock location is in the verified map");
    assert_eq!(stock_cell.terrain(), stock["terrain"].as_str().unwrap());
    assert_eq!(stock["supply_limit"].as_u64(), Some(3));
    let mersa_supplies = initial_supplies
        .iter()
        .filter(|supply| supply["location"] == "D3714")
        .collect::<Vec<_>>();
    assert_eq!(mersa_supplies.len(), 5);
    let mersa_source =
        &scenario_source["abstractions"]["air_and_logistics"]["replaces"]["cw"]["supply"][0];
    assert_eq!(mersa_source["placement"]["place"], "mersa-matruh");
    assert_eq!(mersa_source["kind"], "supply-unit");
    assert_eq!(mersa_source["count"], 5);
    assert_eq!(mersa_source["ammo"], 40);
    assert_eq!(mersa_source["fuel"], 60);
    for (ordinal, supply) in mersa_supplies.iter().enumerate() {
        assert_eq!(
            supply["inventory_id"],
            format!("starting-supply-cw-replaces-0-{}", ordinal + 1)
        );
        assert_eq!(supply["owner"], "cw");
        assert_eq!(supply["kind"], "regular-supply-unit");
        assert_eq!(supply["place_id"], "mersa-matruh");
        assert_eq!(supply["place_kind"], "village");
        assert_eq!(supply["location"], "D3714");
        assert_eq!(supply["ammo_points"], 40);
        assert_eq!(supply["fuel_points"], 60);
        assert_eq!(supply["supply_limit"], 3);
        assert_eq!(
            supply["source_pointer"],
            "/abstractions/air_and_logistics/replaces/cw/supply/0"
        );
        assert_eq!(supply["source_group_count"], 5);
        assert_eq!(supply["source_group_index"], ordinal as u64 + 1);
        assert_eq!(supply["forced_setup_rule"], "CNA1979:59.65");
    }
    let mersa_place = places["places"]
        .as_array()
        .expect("named places")
        .iter()
        .find(|place| place["id"] == "mersa-matruh")
        .expect("Mersa Matruh is a pinned named place");
    assert_eq!(mersa_place["hex"], "D3714");
    assert_eq!(mersa_place["kind"], "village");
    let mersa_cell = verified_contract
        .map_cells()
        .iter()
        .find(|cell| cell.id().as_str() == "D3714")
        .expect("Mersa Matruh is a cell in the verified map");
    assert_eq!(mersa_cell.terrain(), "clear");
    let mut saw_understrength = false;
    for unit in initial_units {
        let unit_id = unit["state"]["runtime_id"]
            .as_str()
            .expect("typed initial unit runtime ID");
        assert!(
            !initialized_output.contains(unit_id),
            "hotseat status must not expose concrete unit identities"
        );
        let side = unit["state"]["side"]
            .as_str()
            .expect("typed initial unit side");
        let location = unit["state"]["location"]["location"]["id"]
            .as_str()
            .expect("typed initial unit map hex");
        let requirement = contract_document["side_inputs"][side]["requirements"]
            .as_array()
            .expect("source side requirements")
            .iter()
            .find(|requirement| requirement["unit_id"].as_str() == Some(unit_id))
            .expect("initial unit is a source-verified fixed requirement");
        assert_eq!(requirement["location"]["id"].as_str(), Some(location));
        assert_eq!(
            requirement["source_pointer"].as_str(),
            unit["source_pointer"].as_str()
        );
        assert!(expected_locations.contains(location));
        assert!(
            source_map["hexes"]
                .as_array()
                .expect("map cells")
                .iter()
                .any(|cell| cell["id"].as_str() == Some(location))
        );
        let current = unit["strength"]["current_toe_points"]
            .as_u64()
            .expect("explicit starting TOE points");
        let maximum = unit["characteristics"]["maximum_toe_points"]
            .as_u64()
            .expect("separate maximum TOE points");
        assert!(current > 0 && current <= maximum);
        assert_eq!(
            unit["strength"]["basis"].as_str(),
            Some("oa-understrength-mark")
        );
        assert_eq!(
            unit["weapon_system_points_status"].as_str(),
            Some("not-derived")
        );
        assert_eq!(
            unit["weapon_system_points"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(unit["organization"]["assigned_parent"], Value::Null);
        saw_understrength |= current < maximum;
    }
    assert!(
        saw_understrength,
        "maximum TOE must not be used as current TOE"
    );

    let tampered_save = temporary.path().join("tampered-initial-unit");
    for (relative, bytes) in &initial_bytes {
        let path = tampered_save.join(relative);
        fs::create_dir_all(path.parent().expect("captured path has parent"))
            .expect("create tampered-save parent");
        fs::write(path, bytes).expect("copy disposable initial save");
    }
    let generation_relative = snapshot_relative
        .parent()
        .expect("snapshot is inside generation")
        .to_path_buf();
    let generation_path = tampered_save.join(&generation_relative);
    let mut forged: Value = serde_json::from_slice(
        &fs::read(generation_path.join("snapshot.json")).expect("read copied snapshot"),
    )
    .expect("parse copied snapshot");
    let first_initial = &mut forged["initial_state"]["policy"]["initial_units"][0]["strength"]["current_toe_points"];
    let original_current = first_initial.as_u64().expect("initial current TOE");
    let changed_current = original_current + 1;
    *first_initial = Value::from(changed_current);
    forged["state"]["policy"]["initial_units"][0]["strength"]["current_toe_points"] =
        Value::from(changed_current);
    forged["state_hash"] =
        Value::String(canonical_state_hash(&forged["state"]).expect("rehash forged current state"));
    let version = forged["version"].as_u64().expect("snapshot version");
    let snapshot_digest = canonical_state_hash(&forged).expect("rehash forged snapshot");
    let digest_suffix = snapshot_digest
        .strip_prefix("sha256:")
        .expect("canonical hash has SHA-256 prefix");
    let new_generation_name = format!("save-{version:020}-{digest_suffix}");
    let new_generation_path = tampered_save.join(&new_generation_name);
    fs::rename(&generation_path, &new_generation_path)
        .expect("publish well-formed tampered generation in disposable save");
    fs::write(
        new_generation_path.join("snapshot.json"),
        serde_json::to_vec(&forged).expect("encode tampered snapshot"),
    )
    .expect("write tampered snapshot");
    fs::write(
        new_generation_path.join("COMMITTED"),
        format!("format=1\nversion={version}\ndigest={snapshot_digest}\n"),
    )
    .expect("write matching marker for semantic tamper test");
    let tampered_before_open = capture_tree(&tampered_save).expect("capture tampered save");
    let conflicting_initial_state = invoke_hotseat(
        &tampered_save,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(
        &conflicting_initial_state,
        "saved setup policy differs from the requested immutable policy",
    );
    assert_eq!(
        capture_tree(&tampered_save).expect("capture after conflicting current-state rejection"),
        tampered_before_open
    );

    let wrong_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            cw_requirement,
            "hotseat-cross-side",
            0,
            "axis",
            &cw_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after cross-side rejection"),
        initial_bytes
    );

    let wrong_value = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(axis_requirement, "hotseat-wrong-value", 0, "axis", "Z9999"),
    );
    assert_failure_contains(&wrong_value, "is not allowed for setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong-value rejection"),
        initial_bytes
    );

    let mixed_mode = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-open",
        &selection.scenario,
        "land-air",
        &[],
    );
    assert_failure_contains(&mixed_mode, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after mixed-mode rejection"),
        initial_bytes
    );

    let mixed_scenario = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-open",
        &selection.other_scenario,
        &selection.mode,
        &[],
    );
    assert_failure_contains(&mixed_scenario, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after mixed-scenario rejection"),
        initial_bytes
    );

    let axis_record = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            axis_requirement,
            "hotseat-axis-record",
            0,
            "axis",
            &axis_requirement.value,
        ),
    );
    assert_success(&axis_record, "record an Axis setup fact");
    let axis_output = String::from_utf8_lossy(&axis_record.stdout);
    assert_hotseat_output_redacted(&axis_output, &contract_document);
    assert!(axis_output.contains("accepted version=1 phase=session.setup started=false"));
    assert!(axis_output.contains(&format!("missing_count={}", initial_missing_count - 1)));
    let axis_recorded_bytes =
        capture_tree(&save_dir).expect("capture Axis record before arrival view");

    let pending_arrival_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&pending_arrival_view, "view the unconfirmed later arrival");
    let pending_arrival_view: Value = serde_json::from_slice(&pending_arrival_view.stdout)
        .expect("pending arrival view is structured JSON");
    assert_eq!(
        pending_arrival_view["own"]["scheduled_opening_arrivals"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        pending_arrival_view["own"]["scheduled_opening_arrivals"][0]["event_id"],
        cw_arrival["event_id"]
    );
    assert_eq!(
        pending_arrival_view["own"]["scheduled_opening_arrivals"][0]["opening_status"],
        "opening_not_confirmed"
    );
    assert_eq!(
        pending_arrival_view["own"]["scheduled_opening_arrivals"][0]["schedule_status"],
        "not_applied"
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after pending arrival view"),
        axis_recorded_bytes,
        "read-only schedule projection must not advance or rewrite the save"
    );

    let wrong_cw_value = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            cw_requirement,
            "hotseat-cw-wrong-location",
            1,
            "cw",
            "Z9999",
        ),
    );
    assert_failure_contains(&wrong_cw_value, "is not allowed for setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong opening location"),
        axis_recorded_bytes
    );

    let wrong_cw_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            cw_requirement,
            "hotseat-cw-wrong-owner",
            1,
            "axis",
            &cw_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_cw_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong opening owner"),
        axis_recorded_bytes
    );

    let cw_record = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            cw_requirement,
            "hotseat-cw-record",
            1,
            "cw",
            &cw_requirement.value,
        ),
    );
    assert_success(&cw_record, "record a Commonwealth setup fact");
    let accepted_output = String::from_utf8_lossy(&cw_record.stdout);
    assert_hotseat_output_redacted(&accepted_output, &contract_document);
    assert!(accepted_output.contains("accepted version=2 phase=session.setup started=false"));
    assert!(accepted_output.contains(&format!("missing_count={}", initial_missing_count - 2)));
    let accepted_bytes = capture_tree(&save_dir).expect("capture paired-side records");

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen paired-side save in a fresh process");
    let reopened_output = String::from_utf8_lossy(&reopened.stdout);
    assert!(reopened_output.contains("opened version=2 phase=session.setup started=false"));
    assert!(reopened_output.contains(&format!(
        "map_lookup=verified typed_cells={}",
        verified_contract.map_cells().len()
    )));
    assert_hotseat_output_redacted(&reopened_output, &contract_document);
    assert!(reopened_output.contains(&format!("missing_count={}", initial_missing_count - 2)));
    assert_eq!(state_hash(&accepted_output), state_hash(&reopened_output));
    assert_eq!(
        capture_tree(&save_dir).expect("capture after paired-side reopen"),
        accepted_bytes
    );

    let session_repository = FileSaveRepository::new(&save_dir).expect("open scenario setup save");
    let session_policy =
        SessionPolicy::from_verified_setup_hotseat(&verified_contract).expect("verified policy");
    let (replayed_session, replayed_session_snapshot) =
        load_session_store(&session_repository, &session_policy)
            .expect("replay the compiled scenario setup save");
    assert!(
        accepted_bytes
            .values()
            .any(|bytes| bytes.as_slice() == replayed_session_snapshot.json().as_bytes())
    );
    assert!(!replayed_session.store().state().is_started());
    let recorded_arrival = cw_arrival["event_id"]
        .as_str()
        .expect("verified arrival event ID");
    let arrival_unit = cw_arrival["unit_id"]
        .as_str()
        .expect("verified arrival unit ID");
    let due_position = SchedulePosition::new(
        cw_arrival["game_turn"].as_u64().expect("verified due turn"),
        cw_arrival["opstage"].as_u64().expect("verified due stage"),
    )
    .expect("verified scheduled position");
    let unchanged_resource = "test-resource:unchanged";
    let due_entities = BTreeMap::from([
        (arrival_unit.to_owned(), 1),
        (unchanged_resource.to_owned(), 73),
    ]);

    let due_stage_path = temporary.path().join("r096-due-stage");
    fs::create_dir(&due_stage_path).expect("create isolated due-stage save");
    let due_stage_repository =
        FileSaveRepository::new(&due_stage_path).expect("open isolated due-stage save");
    let due_stage_state =
        ScheduledState::new(due_position, due_entities.clone()).expect("valid due-state entry");
    let mut due_stage = DurableEventStore::new(
        due_stage_repository.clone(),
        EventStore::new(due_stage_state, verified_contract.bundle_identity().clone())
            .expect("bind due-stage save to the verified bundle"),
    )
    .expect("initialize empty due-stage store");
    let receipt = apply_confirmed_r096_no_repeat_arrival(
        &mut due_stage,
        replayed_session.store().state(),
        &verified_contract,
        recorded_arrival,
        0,
    )
    .expect("record source-backed no-repeat receipt");
    assert!(!receipt.receipt.duplicate);
    assert!(matches!(
        receipt.publication,
        CommandPublication::Published(_)
    ));
    assert_eq!(due_stage.store().version(), 1);
    assert_eq!(due_stage.store().transactions().len(), 1);
    assert!(due_stage.store().state().was_applied(recorded_arrival));
    assert_eq!(
        due_stage.store().state().entity_value(arrival_unit),
        Some(1)
    );
    assert_eq!(
        due_stage.store().state().entity_value(unchanged_resource),
        Some(73)
    );
    let no_repeat_json = due_stage
        .store()
        .save_json()
        .expect("serialize no-op receipt");
    let reopened_due = load_scheduled_state(&no_repeat_json, verified_contract.bundle_identity())
        .expect("replay the durable due-stage receipt");
    assert_eq!(reopened_due.state(), due_stage.store().state());
    assert_eq!(reopened_due.version(), 1);
    let mut reopened_due = DurableEventStore::new(due_stage_repository.clone(), reopened_due)
        .expect("open due-stage save in a fresh runtime store");
    let bytes_before_duplicate = due_stage_repository
        .load_latest_json()
        .expect("read no-op receipt snapshot")
        .json()
        .to_owned();
    let duplicate_receipt = apply_confirmed_r096_no_repeat_arrival(
        &mut reopened_due,
        replayed_session.store().state(),
        &verified_contract,
        recorded_arrival,
        1,
    )
    .expect("repeated receipt is idempotent after reopen");
    assert!(duplicate_receipt.receipt.duplicate);
    assert_eq!(duplicate_receipt.publication, CommandPublication::Duplicate);
    assert_eq!(reopened_due.store().version(), 1);
    assert_eq!(reopened_due.store().transactions().len(), 1);
    assert_eq!(
        reopened_due.store().state().entity_value(arrival_unit),
        Some(1)
    );
    assert_eq!(
        reopened_due
            .store()
            .state()
            .entity_value(unchanged_resource),
        Some(73)
    );
    assert_eq!(
        due_stage_repository
            .load_latest_json()
            .expect("read snapshot after duplicate")
            .json(),
        bytes_before_duplicate
    );

    let forged_event_path = temporary.path().join("r096-forged-event");
    fs::create_dir(&forged_event_path).expect("create forged-event rejection save");
    let forged_event_repository =
        FileSaveRepository::new(&forged_event_path).expect("open forged-event rejection save");
    let forged_event_state =
        ScheduledState::new(due_position, due_entities.clone()).expect("valid rejection state");
    let mut forged_event_store = DurableEventStore::new(
        forged_event_repository.clone(),
        EventStore::new(
            forged_event_state,
            verified_contract.bundle_identity().clone(),
        )
        .expect("bind rejection save to bundle"),
    )
    .expect("initialize forged-event rejection store");
    let forged_event_error = apply_confirmed_r096_no_repeat_arrival(
        &mut forged_event_store,
        replayed_session.store().state(),
        &verified_contract,
        "reinforcement-schedule:forged",
        0,
    )
    .expect_err("forged event identity must fail closed");
    assert!(
        forged_event_error
            .to_string()
            .contains("event is not a verified scheduled opening arrival")
    );
    assert!(
        capture_tree(&forged_event_path)
            .expect("capture after forged event")
            .is_empty()
    );

    let wrong_clock_path = temporary.path().join("r096-wrong-clock");
    fs::create_dir(&wrong_clock_path).expect("create wrong-clock rejection save");
    let wrong_clock_repository =
        FileSaveRepository::new(&wrong_clock_path).expect("open wrong-clock rejection save");
    let wrong_position = SchedulePosition::new(
        due_position.game_turn().saturating_sub(1),
        due_position.opstage(),
    )
    .expect("valid but early test position");
    let wrong_clock_state =
        ScheduledState::new(wrong_position, due_entities.clone()).expect("valid early state");
    let mut wrong_clock_store = DurableEventStore::new(
        wrong_clock_repository.clone(),
        EventStore::new(
            wrong_clock_state,
            verified_contract.bundle_identity().clone(),
        )
        .expect("bind early save to bundle"),
    )
    .expect("initialize wrong-clock rejection store");
    let wrong_clock_error = apply_confirmed_r096_no_repeat_arrival(
        &mut wrong_clock_store,
        replayed_session.store().state(),
        &verified_contract,
        recorded_arrival,
        0,
    )
    .expect_err("wrong scheduled clock must fail closed");
    assert!(
        wrong_clock_error
            .to_string()
            .contains("not due at the current turn and stage")
    );
    assert!(
        capture_tree(&wrong_clock_path)
            .expect("capture after wrong clock")
            .is_empty()
    );

    let unrecorded_session = SessionState::new(
        SessionPolicy::from_verified_setup_hotseat(&verified_contract)
            .expect("build the same verified policy before recording the placement"),
    )
    .expect("initialize unrecorded source session");
    let unrecorded_path = temporary.path().join("r096-unrecorded-placement");
    fs::create_dir(&unrecorded_path).expect("create unrecorded-placement rejection save");
    let unrecorded_repository =
        FileSaveRepository::new(&unrecorded_path).expect("open unrecorded-placement save");
    let unrecorded_state =
        ScheduledState::new(due_position, due_entities.clone()).expect("valid rejection state");
    let mut unrecorded_store = DurableEventStore::new(
        unrecorded_repository,
        EventStore::new(
            unrecorded_state,
            verified_contract.bundle_identity().clone(),
        )
        .expect("bind unrecorded save to bundle"),
    )
    .expect("initialize unrecorded-placement store");
    let unrecorded_error = apply_confirmed_r096_no_repeat_arrival(
        &mut unrecorded_store,
        &unrecorded_session,
        &verified_contract,
        recorded_arrival,
        0,
    )
    .expect_err("missing opening placement must fail closed");
    assert!(
        unrecorded_error
            .to_string()
            .contains("opening placement is not recorded")
    );
    assert!(
        capture_tree(&unrecorded_path)
            .expect("capture after unrecorded placement")
            .is_empty()
    );

    let synthetic_policy = SessionPolicy::new(
        [
            SessionToken::new("axis").expect("Axis policy token"),
            SessionToken::new("cw").expect("Commonwealth policy token"),
        ],
        SessionToken::new("axis").expect("first-choice policy token"),
        vec![SetupRequirement::new(
            SessionToken::new("test-requirement").expect("synthetic requirement token"),
            SessionToken::new("axis").expect("synthetic owner token"),
            vec![SessionToken::new("test-value").expect("synthetic value token")],
        )],
    )
    .expect("valid but unbound policy");
    let wrong_policy_session = SessionState::new(synthetic_policy).expect("unbound session");
    let wrong_policy_path = temporary.path().join("r096-wrong-policy");
    fs::create_dir(&wrong_policy_path).expect("create wrong-policy rejection save");
    let wrong_policy_repository =
        FileSaveRepository::new(&wrong_policy_path).expect("open wrong-policy rejection save");
    let wrong_policy_state =
        ScheduledState::new(due_position, due_entities.clone()).expect("valid rejection state");
    let mut wrong_policy_store = DurableEventStore::new(
        wrong_policy_repository,
        EventStore::new(
            wrong_policy_state,
            verified_contract.bundle_identity().clone(),
        )
        .expect("bind wrong-policy save to bundle"),
    )
    .expect("initialize wrong-policy rejection store");
    let wrong_policy_error = apply_confirmed_r096_no_repeat_arrival(
        &mut wrong_policy_store,
        &wrong_policy_session,
        &verified_contract,
        recorded_arrival,
        0,
    )
    .expect_err("unbound policy must fail closed");
    assert!(
        wrong_policy_error
            .to_string()
            .contains("saved setup policy does not match")
    );
    assert!(
        capture_tree(&wrong_policy_path)
            .expect("capture after wrong policy")
            .is_empty()
    );

    let wrong_bundle_path = temporary.path().join("r096-wrong-bundle");
    fs::create_dir(&wrong_bundle_path).expect("create wrong-bundle rejection save");
    let wrong_bundle_repository =
        FileSaveRepository::new(&wrong_bundle_path).expect("open wrong-bundle rejection save");
    let wrong_bundle_state =
        ScheduledState::new(due_position, due_entities).expect("valid rejection state");
    let wrong_bundle =
        BundleIdentity::from_components(1, "a".repeat(64), "b".repeat(40), "c".repeat(40))
            .expect("distinct test bundle");
    let mut wrong_bundle_store = DurableEventStore::new(
        wrong_bundle_repository,
        EventStore::new(wrong_bundle_state, wrong_bundle)
            .expect("bind wrong-bundle save to distinct identity"),
    )
    .expect("initialize wrong-bundle rejection store");
    let wrong_bundle_error = apply_confirmed_r096_no_repeat_arrival(
        &mut wrong_bundle_store,
        replayed_session.store().state(),
        &verified_contract,
        recorded_arrival,
        0,
    )
    .expect_err("mismatched bundle must fail closed");
    assert!(
        wrong_bundle_error
            .to_string()
            .contains("does not match the verified setup bundle")
    );
    assert!(
        capture_tree(&wrong_bundle_path)
            .expect("capture after wrong bundle")
            .is_empty()
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture setup save after due-stage checks"),
        accepted_bytes,
        "the isolated due stage must never advance or rewrite the scenario setup save"
    );

    let missing_viewer = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &[],
    );
    assert_failure_contains(
        &missing_viewer,
        "requires explicit --viewer-side axis|cw; no side is assumed",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after view without an explicit side"),
        accepted_bytes,
        "a missing viewer side must not select a default or mutate the save"
    );

    for viewer_side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(viewer_side),
        );
        assert_success(&output, "open side-scoped local hotseat view");
        let view_output = String::from_utf8_lossy(&output.stdout);
        let view = assert_hotseat_side_view(
            &view_output,
            &contract_document,
            initial_units,
            initial_supplies,
            viewer_side,
        );
        let client_view = validate_client_hotseat_view(root, &view_output, viewer_side);
        assert_eq!(
            client_view, view,
            "client accepts the compiled reopened view unchanged"
        );
        let expected_arrivals = selection
            .scheduled_arrivals
            .iter()
            .filter(|arrival| arrival["side"].as_str() == Some(viewer_side))
            .collect::<Vec<_>>();
        for hidden_arrival in selection
            .scheduled_arrivals
            .iter()
            .filter(|arrival| arrival["side"].as_str() != Some(viewer_side))
        {
            let hidden_unit_id = hidden_arrival["unit_id"]
                .as_str()
                .expect("verified arrival has an exact unit identity");
            assert!(
                !view_output.contains(hidden_unit_id),
                "a side-scoped view must not expose the other side's arrival identity"
            );
        }
        let visible_arrivals = view["own"]["scheduled_opening_arrivals"]
            .as_array()
            .expect("own-side scheduled arrivals are an array");
        assert_eq!(visible_arrivals.len(), expected_arrivals.len());
        for (visible, expected) in visible_arrivals.iter().zip(expected_arrivals) {
            assert_eq!(visible["event_id"], expected["event_id"]);
            assert_eq!(visible["unit_id"], expected["unit_id"]);
            assert_eq!(visible["game_turn"], expected["game_turn"]);
            assert_eq!(visible["opstage"], expected["opstage"]);
            assert_eq!(visible["opening_location"], expected["opening_location"]);
            assert_eq!(
                visible["opening_status"],
                "confirmed_on_map_no_repeat_arrival"
            );
            assert_eq!(visible["schedule_status"], "not_applied");
            assert_eq!(visible["ruling_reference"], "R-096");
        }
        assert_eq!(view["own"]["recorded"].as_u64(), Some(1));
        assert_eq!(view["opponent_readiness"]["recorded"].as_u64(), Some(1));
        assert_eq!(view["started"].as_bool(), Some(false));
        assert_eq!(view["start_eligible"].as_bool(), Some(false));
        assert_eq!(
            capture_tree(&save_dir).expect("capture after read-only side view"),
            accepted_bytes,
            "side-scoped reopen must not rewrite save bytes"
        );
    }

    let invalid_viewer = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("both"),
    );
    assert_failure_contains(&invalid_viewer, "--viewer-side must be axis or cw");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after invalid viewer side"),
        accepted_bytes
    );

    let duplicate = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            axis_requirement,
            "hotseat-duplicate",
            2,
            "axis",
            &axis_requirement.value,
        ),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after duplicate rejection"),
        accepted_bytes
    );

    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("hotseat-partial-start", 2),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after Start refusal"),
        accepted_bytes
    );

    let contract_bytes = fs::read(&contract_path).expect("read paired-side contract");
    let mut edited: Value =
        serde_json::from_slice(&contract_bytes).expect("parse hotseat contract");
    edited["content_bundle"]["content_sha256"] = Value::String("0".repeat(64));
    fs::write(
        &contract_path,
        serde_json::to_vec_pretty(&edited).expect("encode mismatched content contract"),
    )
    .expect("write mismatched content contract");
    let mixed_content = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(&mixed_content, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after mixed-content rejection"),
        accepted_bytes
    );
    fs::write(&contract_path, contract_bytes).expect("restore paired-side contract bytes");
}

#[test]
fn compiled_hotseat_reopens_a_source_explicit_hq_counter_without_subordinates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hq-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    assert_eq!(selection.scenario, "scenario:grazianis-offensive");
    assert_eq!(selection.mode, "land-only");
    let contract_bytes = fs::read(&contract_path).expect("read verified HQ contract");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse HQ contract");
    let headquarters = contract["opening_headquarters"]["units"]
        .as_array()
        .expect("typed HQ projection array");
    assert_eq!(headquarters.len(), 1);
    let hq = &headquarters[0];
    assert_eq!(hq["unit_id"], "unit:it:libyan-tank-command-hq");
    assert_eq!(hq["side"], "axis");
    assert_eq!(hq["nation"], "it");
    assert_eq!(hq["location_id"], "C4807");
    assert_eq!(hq["scenario_scope"], "headquarters-counter-only");
    assert_eq!(hq["organization"]["assigned_parent"], Value::Null);
    assert_eq!(
        hq["organization"]["included_unit_ids"],
        json!([hq["unit_id"].clone()])
    );
    assert_eq!(
        hq["organization"]["included_subordinate_unit_ids"],
        json!([])
    );
    assert_eq!(hq["strength"]["status"], "explicit-current");
    assert_eq!(hq["strength"]["basis"], "oa-explicit-toe-lines");
    assert_eq!(hq["strength"]["current_toe_points"], 1);
    assert_eq!(
        hq["strength"]["weapon_system_points"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(hq["strength"]["weapon_system_points"][0]["points"], 1);
    assert_eq!(hq["characteristics"]["unit_type"], "Headquarters");
    assert_eq!(hq["characteristics"]["equivalent"], "hq");
    assert_eq!(hq["characteristics"]["echelon"], "division");
    assert_eq!(hq["characteristics"]["maximum_toe"]["kind"], "printed");
    assert_eq!(hq["characteristics"]["maximum_toe"]["value"], "(1)");
    assert_eq!(contract["coverage"]["complete"], false);
    assert_eq!(contract["coverage"]["start_eligible"], false);

    let save_dir = temporary.path().join("hq-counter-only-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize HQ counter-only setup");
    let initial_bytes = capture_tree(&save_dir).expect("capture initial setup bytes");
    let opened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&opened, "reopen HQ counter-only setup in a new process");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let axis_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&axis_view, "emit owning-side HQ view");
    let axis_view: Value = serde_json::from_slice(&axis_view.stdout).expect("parse axis HQ view");
    assert_eq!(axis_view["schema"], expected_hotseat_view_schema(&contract));
    assert_eq!(
        axis_view["own"]["opening_headquarters"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        axis_view["own"]["opening_headquarters"][0]["unit_id"],
        hq["unit_id"]
    );
    assert_eq!(
        axis_view["own"]["opening_headquarters"][0]["location"],
        "C4807"
    );
    assert_eq!(
        axis_view["own"]["opening_headquarters"][0]["strength"]["current_toe_points"],
        1
    );
    assert_eq!(
        axis_view["own"]["opening_headquarters"][0]["organization"]["included_subordinate_unit_ids"],
        json!([])
    );

    let cw_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&cw_view, "emit opposing-side coarse view");
    let cw_view: Value = serde_json::from_slice(&cw_view.stdout).expect("parse CW view");
    assert!(
        cw_view["own"]["opening_headquarters"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(!cw_view.to_string().contains("libyan-tank-command-hq"));

    for (field, value) in [
        ("strength", json!(2)),
        ("side", json!("cw")),
        ("source", json!("0".repeat(64))),
    ] {
        let mut forged: Value = serde_json::from_slice(&contract_bytes).unwrap();
        match field {
            "strength" => {
                forged["opening_headquarters"]["units"][0]["strength"]["current_toe_points"] = value
            }
            "side" => forged["opening_headquarters"]["units"][0]["side"] = value,
            "source" => forged["opening_headquarters"]["units"][0]["source"]["oa_sha256"] = value,
            _ => unreachable!(),
        }
        refresh_hotseat_contract_digest(&mut forged);
        fs::write(&contract_path, serde_json::to_vec(&forged).unwrap()).unwrap();
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-open",
            &[],
        );
        assert_failure_contains(&rejected, "source-bound hotseat verification failed");
        assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
    }
    fs::write(&contract_path, &contract_bytes).expect("restore exact source contract");

    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("hq-counter-only-premature-start", 0),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
}

#[test]
fn compiled_hotseat_records_and_reopens_the_commonwealth_together_supply_choice() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract_bytes = fs::read(&contract_path).expect("read source-verified contract");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse contract");
    let groups = contract["player_supply_groups"]["groups"]
        .as_array()
        .expect("verified player supply groups");
    assert_eq!(groups.len(), 5);
    let group = groups
        .iter()
        .find(|group| group["requirement_id"] == "setup.cw.supply.replaces.2.together-location")
        .expect("west-of-Mersa group remains available");
    assert_eq!(group["owner"], "cw");
    assert_eq!(group["count"], 3);
    assert_eq!(group["ammo_points"], 40);
    assert_eq!(group["fuel_points"], 30);
    assert_eq!(
        group["placement"],
        json!({"sheets": ["D"], "west_of": "D3714", "together": true})
    );
    let requirement = HotseatRequirement {
        id: group["requirement_id"].as_str().unwrap().to_owned(),
        side: "cw".to_owned(),
        value: group["location_options"][0].as_str().unwrap().to_owned(),
    };
    let choices = group["location_options"]
        .as_array()
        .expect("source-derived locations");
    assert!(
        choices.len() > 512,
        "real map offers every verified location"
    );
    assert!(choices.iter().any(|choice| choice == "D3713"));
    assert!(!choices.iter().any(|choice| choice == "D3714"));
    assert!(!choices.iter().any(|choice| choice == "D3715"));
    assert!(!choices.iter().any(|choice| choice == "C3713"));
    assert!(choices.iter().any(|choice| choice == "D3613"));
    assert!(!choices.iter().any(|choice| choice == "D3614"));
    assert!(choices.iter().any(|choice| choice == "D3813"));
    assert!(!choices.iter().any(|choice| choice == "D3814"));
    assert_ne!(
        requirement.id,
        "setup.cw.supply.replaces.3.together-location"
    );

    let save_dir = temporary.path().join("commonwealth-supply-choice");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound setup");
    let before = capture_tree(&save_dir).expect("capture initial source-bound setup");
    let snapshot_path = before
        .keys()
        .find(|path| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .unwrap();
    let initial_snapshot: Value =
        serde_json::from_slice(&before[snapshot_path]).expect("parse initial snapshot");
    let initial_stock = initial_snapshot["initial_state"]["policy"]["initial_supplies"].clone();
    let initial_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&initial_view, "show initial supply before player choice");
    let initial_view: Value = serde_json::from_slice(&initial_view.stdout).unwrap();
    assert_eq!(
        initial_view["schema"],
        expected_hotseat_view_schema(&contract)
    );
    let visible_groups = initial_view["own"]["player_supply_groups"]
        .as_array()
        .expect("owner view contains all source-backed choices");
    assert_eq!(visible_groups.len(), 3);
    let together_view = visible_groups
        .iter()
        .find(|candidate| candidate["requirement_id"] == requirement.id)
        .expect("west-of-Mersa choice is visible");
    assert_eq!(together_view["owner"], "cw");
    assert_eq!(together_view["count"], 3);
    assert_eq!(together_view["ammo_points"], 40);
    assert_eq!(together_view["fuel_points"], 30);
    assert_eq!(together_view["location_options"], group["location_options"]);
    assert_eq!(together_view["distribution_options"], json!([]));
    assert_eq!(together_view["recorded_value"], Value::Null);
    assert!(
        initial_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| !supply["inventory_id"]
                .as_str()
                .is_some_and(|id| id.starts_with(&format!("{}:counter:", requirement.id))))
    );

    let wrong_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &requirement,
            "cw-supply-wrong-owner",
            0,
            "axis",
            &requirement.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    for (request, invalid_location) in [
        ("cw-supply-wrong-sheet", "C3713"),
        ("cw-supply-equal-boundary", "D3714"),
        ("cw-supply-east-of-boundary", "D3715"),
    ] {
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &hotseat_record_arguments(&requirement, request, 0, "cw", invalid_location),
        );
        assert_failure_contains(&rejected, "is not allowed for setup requirement");
        assert_eq!(capture_tree(&save_dir).unwrap(), before);
    }

    let command_path = temporary.path().join("prepared-supply-command.json");
    let command = json!({
        "schema": "cna-local-hotseat-command/v3",
        "operation": "player-supply-group-location",
        "session": initial_view["session_binding"].clone(),
        "actor": "cw",
        "requirement_id": requirement.id,
        "request_id": "cw-supply-choice-command",
        "location": requirement.value,
    });
    let mut wrong_side_command = command.clone();
    wrong_side_command["actor"] = json!("axis");
    fs::write(
        &command_path,
        serde_json::to_vec(&wrong_side_command).unwrap(),
    )
    .unwrap();
    let wrong_side = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&wrong_side, "not an offered choice for its owner");
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    let mut stale_command = command.clone();
    stale_command["session"]["snapshot_digest"] = json!("sha256:stale");
    fs::write(&command_path, serde_json::to_vec(&stale_command).unwrap()).unwrap();
    let stale = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&stale, "different or stale verified session generation");
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    let mut mismatched_bundle_command = command.clone();
    mismatched_bundle_command["session"]["bundle_id"] = json!(format!("sha256:{}", "0".repeat(64)));
    fs::write(
        &command_path,
        serde_json::to_vec(&mismatched_bundle_command).unwrap(),
    )
    .unwrap();
    let mismatched_bundle = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &mismatched_bundle,
        "different or stale verified session generation",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    let mut forged_location_command = command.clone();
    forged_location_command["location"] = json!("D3714");
    fs::write(
        &command_path,
        serde_json::to_vec(&forged_location_command).unwrap(),
    )
    .unwrap();
    let forged_location = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&forged_location, "not an offered choice for its owner");
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    let mut malformed_command = command.clone();
    malformed_command["unexpected"] = json!(true);
    fs::write(
        &command_path,
        serde_json::to_vec(&malformed_command).unwrap(),
    )
    .unwrap();
    let malformed = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&malformed, "prepared player-supply command is invalid");
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_success(&accepted, "apply the explicit UI-compatible supply command");
    let accepted_bytes = capture_tree(&save_dir).expect("capture accepted placement");
    let accepted_snapshot = accepted_bytes
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .map(|(_, bytes)| serde_json::from_slice::<Value>(bytes).expect("parse accepted snapshot"))
        .max_by_key(|snapshot| snapshot["version"].as_u64().unwrap_or_default())
        .expect("accepted save has a snapshot");
    assert_eq!(
        accepted_snapshot["state"]["policy"]["initial_supplies"], initial_stock,
        "the player choice does not rewrite or duplicate fixed opening stock"
    );
    let promoted = accepted_snapshot["state"]["promoted_player_supply_groups"][&requirement.id]
        .as_object()
        .expect("the choice atomically promotes a typed supply group");
    assert_eq!(promoted["actor"], "cw");
    assert_eq!(promoted["location"], requirement.value);
    assert_eq!(promoted["count"], 3);
    assert_eq!(promoted["ammo_points"], 40);
    assert_eq!(promoted["fuel_points"], 30);
    assert_eq!(
        promoted["source_pointer"],
        "/abstractions/air_and_logistics/replaces/cw/supply/2"
    );
    let latest_snapshot_relative = accepted_bytes
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .max_by_key(|(_, bytes)| {
            serde_json::from_slice::<Value>(bytes).expect("parse save snapshot")["version"]
                .as_u64()
                .unwrap_or_default()
        })
        .map(|(path, _)| path.clone())
        .expect("accepted save has a snapshot path");
    let tampered_dir = temporary.path().join("commonwealth-supply-tampered");
    let tampered = copy_with_snapshot_mutation(
        &accepted_bytes,
        &latest_snapshot_relative,
        &tampered_dir,
        |snapshot| {
            snapshot["state"]["promoted_player_supply_groups"][&requirement.id]["count"] = json!(4);
        },
    );
    let tampered_open = invoke_hotseat(
        &tampered_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(
        &tampered_open,
        "invalid save: saved state differs from deterministic replay",
    );
    assert_eq!(capture_tree(&tampered_dir).unwrap(), tampered);

    let duplicate = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &requirement,
            "cw-supply-repeat",
            1,
            "cw",
            &requirement.value,
        ),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let stale = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "cw-supply-stale", 0, "cw", &requirement.value),
    );
    assert_failure_contains(&stale, "stale");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let reopen = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &reopen,
        "reopen recorded supply choice in a separate process",
    );
    let view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&view, "show the recorded destination to its owning side");
    let view_text = String::from_utf8_lossy(&view.stdout);
    let parsed = validate_client_hotseat_view(root, &view_text, "cw");
    let visible_requirement = parsed["own"]["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == requirement.id)
        .expect("owner view contains the recorded source requirement");
    assert_eq!(visible_requirement["recorded_value"], requirement.value);
    assert_eq!(
        parsed["own"]["player_supply_groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|candidate| candidate["requirement_id"] == requirement.id)
            .unwrap()["recorded_value"],
        requirement.value
    );
    let mut repeated_command = command.clone();
    repeated_command["session"] = parsed["session_binding"].clone();
    repeated_command["request_id"] = json!("cw-supply-repeat-command");
    fs::write(
        &command_path,
        serde_json::to_vec(&repeated_command).unwrap(),
    )
    .unwrap();
    let repeated = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&repeated, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let visible_supply_group = parsed["own"]["initial_supplies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|supply| {
            supply["inventory_id"]
                .as_str()
                .is_some_and(|id| id.starts_with(&format!("{}:counter:", requirement.id)))
        })
        .collect::<Vec<_>>();
    assert_eq!(visible_supply_group.len(), 3);
    assert_eq!(
        visible_supply_group
            .iter()
            .map(|supply| supply["location"].as_str().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([requirement.value.as_str()])
    );
    assert!(visible_supply_group.iter().all(|supply| {
        supply["kind"] == "regular-supply-unit"
            && supply["ammo_points"] == 40
            && supply["fuel_points"] == 30
    }));
    assert_eq!(parsed["start_eligible"], false);
    let axis_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(
        &axis_view,
        "show only coarse readiness to the opposing side",
    );
    let axis_view: Value = serde_json::from_slice(&axis_view.stdout).unwrap();
    let axis_groups = axis_view["own"]["player_supply_groups"]
        .as_array()
        .expect("Axis sees its own pending Dump 1 group");
    assert_eq!(axis_groups.len(), 2);
    assert!(axis_groups.iter().all(|group| group["owner"] == "axis"));
    assert_eq!(
        axis_groups
            .iter()
            .map(|group| group["location_options"].clone())
            .collect::<Vec<_>>(),
        vec![json!(["C0101"]), json!(["C0102"])]
    );
    assert!(
        axis_view["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["id"] != requirement.id)
    );
    assert!(
        axis_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| !supply["inventory_id"]
                .as_str()
                .is_some_and(|id| id.starts_with(&format!("{}:counter:", requirement.id))))
    );
    assert!(!axis_view.to_string().contains(&requirement.value));
    assert!(!axis_view.to_string().contains(&requirement.id));
    assert_eq!(axis_view["start_eligible"], false);

    let blocked_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("cw-supply-premature-start", 1),
    );
    assert_failure_contains(
        &blocked_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
}

#[test]
fn compiled_hotseat_records_and_reopens_both_axis_dumps_at_verified_libyan_hexes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract: Value =
        serde_json::from_slice(&fs::read(&contract_path).expect("read verified hotseat contract"))
            .expect("parse verified hotseat contract");
    let group = contract["player_supply_groups"]["groups"]
        .as_array()
        .expect("verified player supply groups")
        .iter()
        .find(|group| group["requirement_id"] == "setup.axis.supply.replaces.5.dump1-location")
        .expect("source-verified Axis Dump 1 choice");
    let dump2_group = contract["player_supply_groups"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["requirement_id"] == "setup.axis.supply.replaces.6.dump2-location")
        .expect("source-verified Axis Dump 2 choice");
    assert_eq!(group["owner"], "axis");
    assert_eq!(
        group["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/5"
    );
    assert_eq!(group["location_options"], json!(["C0101"]));
    assert_eq!(group["count"], 3);
    assert_eq!(group["ammo_points"], 40);
    assert_eq!(group["fuel_points"], 50);
    assert_eq!(dump2_group["owner"], "axis");
    assert_eq!(
        dump2_group["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/6"
    );
    assert_eq!(dump2_group["location_options"], json!(["C0102"]));
    assert_eq!(dump2_group["count"], 3);
    assert_eq!(dump2_group["ammo_points"], 40);
    assert_eq!(dump2_group["fuel_points"], 50);
    assert_eq!(dump2_group["placement"], group["placement"]);
    let requirement = HotseatRequirement {
        id: group["requirement_id"].as_str().unwrap().to_owned(),
        side: "axis".to_owned(),
        value: "C0101".to_owned(),
    };
    let dump2_requirement = HotseatRequirement {
        id: dump2_group["requirement_id"].as_str().unwrap().to_owned(),
        side: "axis".to_owned(),
        value: "C0102".to_owned(),
    };
    let axis_dummy_groups = contract["opening_dummy_supply_groups"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|group| group["owner"] == "axis")
        .collect::<Vec<_>>();
    let axis_dummy_requirements = axis_dummy_groups
        .iter()
        .map(|group| HotseatRequirement {
            id: group["requirement_id"].as_str().unwrap().to_owned(),
            side: "axis".to_owned(),
            value: group["location_options"][0].as_str().unwrap().to_owned(),
        })
        .collect::<Vec<_>>();
    assert_eq!(axis_dummy_requirements.len(), 2);
    let mut prior_dump1_contract = contract.clone();
    remove_new_axis_attachment_group_extensions(&mut prior_dump1_contract);
    prior_dump1_contract["player_supply_groups"]["groups"]
        .as_array_mut()
        .unwrap()
        .retain(|group| {
            group["source_pointer"] != "/abstractions/air_and_logistics/replaces/axis/supply/6"
        });
    refresh_hotseat_contract_digest(&mut prior_dump1_contract);
    let prior_dump1_path = temporary.path().join("prior-dump1-contract.json");
    fs::write(
        &prior_dump1_path,
        serde_json::to_vec(&prior_dump1_contract).unwrap(),
    )
    .unwrap();
    let prior_dump1_save = temporary.path().join("prior-dump1-save");
    let prior_dump1_init = invoke_hotseat(
        &prior_dump1_save,
        &prior_dump1_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &prior_dump1_init,
        "initialize the prior Dump 1-only contract",
    );
    let prior_dump1_reopen = invoke_hotseat(
        &prior_dump1_save,
        &prior_dump1_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&prior_dump1_reopen, "reopen the prior Dump 1-only contract");
    let prior_dump1_view = invoke_hotseat(
        &prior_dump1_save,
        &prior_dump1_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&prior_dump1_view, "view the prior Dump 1-only contract");
    let prior_dump1_view: Value = serde_json::from_slice(&prior_dump1_view.stdout).unwrap();
    let prior_axis_groups = prior_dump1_view["own"]["player_supply_groups"]
        .as_array()
        .unwrap();
    assert_eq!(prior_axis_groups.len(), 1);
    assert_eq!(prior_axis_groups[0]["requirement_id"], requirement.id);
    assert!(!prior_dump1_view.to_string().contains(&dump2_requirement.id));
    assert!(!prior_dump1_view.to_string().contains("C0102"));

    let save_dir = temporary.path().join("axis-both-dump-choices");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound Axis setup");
    let initial_bytes = capture_tree(&save_dir).expect("capture initial Axis setup");
    let initial_snapshot: Value = initial_bytes
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .map(|(_, bytes)| serde_json::from_slice(bytes).expect("parse initial snapshot"))
        .max_by_key(|snapshot: &Value| snapshot["version"].as_u64().unwrap_or_default())
        .expect("initial save snapshot");
    let initial_stock = initial_snapshot["initial_state"]["policy"]["initial_supplies"].clone();
    assert!(
        initial_stock
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| supply["location"] != "C0101")
    );

    let axis_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&axis_view_output, "show the pending Axis Dump 1 choice");
    let axis_view: Value = serde_json::from_slice(&axis_view_output.stdout).unwrap();
    let visible_groups = axis_view["own"]["player_supply_groups"]
        .as_array()
        .expect("Axis-owned setup supply group");
    assert_eq!(visible_groups.len(), 2);
    let visible = visible_groups
        .iter()
        .find(|candidate| candidate["requirement_id"] == requirement.id)
        .expect("Axis sees its own Dump 1 option");
    assert_eq!(visible["owner"], "axis");
    assert_eq!(visible["location_options"], json!(["C0101"]));
    assert_eq!(visible["recorded_value"], Value::Null);
    let visible_dump2 = visible_groups
        .iter()
        .find(|candidate| candidate["requirement_id"] == dump2_requirement.id)
        .expect("Axis sees its own Dump 2 option");
    assert_eq!(visible_dump2["location_options"], json!(["C0102"]));
    assert_eq!(visible_dump2["recorded_value"], Value::Null);
    let initially_hidden_dummies = axis_view["own"]["opening_dummy_supply_groups"]
        .as_array()
        .expect("Axis sees its two pending dummy groups");
    assert_eq!(initially_hidden_dummies.len(), 2);
    assert!(initially_hidden_dummies.iter().all(|group| {
        group["location_options"] == json!([]) && group["recorded_value"].is_null()
    }));
    assert_eq!(axis_view["start_eligible"], false);
    let wrong_owner_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[0],
            "axis-dummy-wrong-owner",
            0,
            "cw",
            "C0103",
        ),
    );
    assert_failure_contains(&wrong_owner_dummy, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let cw_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&cw_view_output, "hide Axis Dump 1 from the opposing side");
    let cw_view_text = String::from_utf8_lossy(&cw_view_output.stdout);
    let cw_view: Value = serde_json::from_slice(&cw_view_output.stdout).unwrap();
    assert!(
        cw_view["own"]["player_supply_groups"]
            .as_array()
            .unwrap()
            .iter()
            .all(|candidate| {
                candidate["requirement_id"] != requirement.id
                    && candidate["requirement_id"] != dump2_requirement.id
            })
    );
    assert!(!cw_view_text.contains(&requirement.id));
    assert!(!cw_view_text.contains(&dump2_requirement.id));
    assert!(!cw_view_text.contains("C0101"));
    assert!(!cw_view_text.contains("C0102"));
    assert_eq!(cw_view["start_eligible"], false);

    let early_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[0],
            "axis-dummy-before-real-stock",
            0,
            "axis",
            "C0103",
        ),
    );
    assert_failure_contains(&early_dummy, "both Axis real supply groups");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let wrong_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "axis-dump1-wrong-owner", 0, "cw", "C0101"),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
    let wrong_hex = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "axis-dump1-wrong-hex", 0, "axis", "C0102"),
    );
    assert_failure_contains(&wrong_hex, "is not allowed for setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
    let dump2_wrong_hex = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &dump2_requirement,
            "axis-dump2-overlaps-dump1",
            0,
            "axis",
            "C0101",
        ),
    );
    assert_failure_contains(&dump2_wrong_hex, "is not allowed for setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let command_path = temporary.path().join("axis-dump1-command.json");
    let mut command = json!({
        "schema": "cna-local-hotseat-command/v3",
        "operation": "player-supply-group-location",
        "session": axis_view["session_binding"].clone(),
        "actor": "axis",
        "requirement_id": requirement.id,
        "request_id": "axis-dump1-stale",
        "location": "C0101",
    });
    command["session"]["snapshot_digest"] = json!("sha256:stale");
    fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();
    let stale_command = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &stale_command,
        "different or stale verified session generation",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "axis-dump1-choice", 0, "axis", "C0101"),
    );
    assert_success(&accepted, "record the explicit Axis Dump 1 destination");
    let accepted_bytes = capture_tree(&save_dir).expect("capture recorded Axis choice");
    let accepted_snapshot: Value = accepted_bytes
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .map(|(_, bytes)| serde_json::from_slice(bytes).expect("parse accepted snapshot"))
        .max_by_key(|snapshot: &Value| snapshot["version"].as_u64().unwrap_or_default())
        .expect("accepted save snapshot");
    assert_eq!(
        accepted_snapshot["state"]["policy"]["initial_supplies"], initial_stock,
        "the explicit choice does not alter source-fixed opening stock"
    );
    let promoted = &accepted_snapshot["state"]["promoted_player_supply_groups"][&requirement.id];
    assert_eq!(promoted["actor"], "axis");
    assert_eq!(promoted["location"], "C0101");
    assert_eq!(promoted["count"], 3);
    assert_eq!(promoted["ammo_points"], 40);
    assert_eq!(promoted["fuel_points"], 50);
    assert_eq!(
        promoted["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/5"
    );

    let duplicate = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "axis-dump1-repeat", 1, "axis", "C0101"),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let dump2_accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&dump2_requirement, "axis-dump2-choice", 1, "axis", "C0102"),
    );
    assert_success(
        &dump2_accepted,
        "record the explicit Axis Dump 2 destination",
    );
    let accepted_bytes = capture_tree(&save_dir).expect("capture both Axis dump choices");
    let both_dump_snapshot: Value = accepted_bytes
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .map(|(_, bytes)| serde_json::from_slice(bytes).expect("parse accepted snapshot"))
        .max_by_key(|snapshot: &Value| snapshot["version"].as_u64().unwrap_or_default())
        .expect("accepted save snapshot");
    assert_eq!(
        both_dump_snapshot["state"]["policy"]["initial_supplies"], initial_stock,
        "both explicit choices leave source-fixed opening stock unchanged"
    );
    let dump2_promoted =
        &both_dump_snapshot["state"]["promoted_player_supply_groups"][&dump2_requirement.id];
    assert_eq!(dump2_promoted["actor"], "axis");
    assert_eq!(dump2_promoted["location"], "C0102");
    assert_eq!(dump2_promoted["count"], 3);
    assert_eq!(dump2_promoted["ammo_points"], 40);
    assert_eq!(dump2_promoted["fuel_points"], 50);
    assert_eq!(
        dump2_promoted["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/6"
    );
    let before_dummy_bytes = accepted_bytes.clone();
    let stale_dummy_path = temporary.path().join("stale-axis-dummy-command.json");
    let stale_dummy_command = json!({
        "schema": "cna-local-hotseat-command/v1",
        "operation": "opening-dummy-supply-group-location",
        "session": axis_view["session_binding"].clone(),
        "actor": "axis",
        "requirement_id": axis_dummy_requirements[0].id,
        "request_id": "axis-dummy-stale-choice",
        "value": "C0103",
    });
    fs::write(
        &stale_dummy_path,
        serde_json::to_vec(&stale_dummy_command).unwrap(),
    )
    .unwrap();
    let stale_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            stale_dummy_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &stale_dummy,
        "different or stale verified session generation",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), before_dummy_bytes);
    let overlapping_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[1],
            "axis-dummy-overlap-first-site",
            2,
            "axis",
            "C0103",
        ),
    );
    assert_failure_contains(&overlapping_dummy, "is not allowed for setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), before_dummy_bytes);

    let first_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[0],
            "axis-dummy-first-site",
            2,
            "axis",
            "C0103",
        ),
    );
    assert_success(&first_dummy, "record the first whole Axis dummy group");
    let after_first_dummy = capture_tree(&save_dir).expect("capture first Axis dummy choice");
    let stale_first_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[0],
            "axis-dummy-first-site-repeat",
            3,
            "axis",
            "C0103",
        ),
    );
    assert_failure_contains(&stale_first_dummy, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), after_first_dummy);
    let middle_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(
        &middle_view,
        "keep the second Axis dummy option after the first choice",
    );
    let middle_view: Value = serde_json::from_slice(&middle_view.stdout).unwrap();
    let middle_dummies = middle_view["own"]["opening_dummy_supply_groups"]
        .as_array()
        .unwrap();
    assert_eq!(middle_dummies.len(), 2);
    assert_eq!(
        middle_dummies
            .iter()
            .find(|group| group["requirement_id"] == axis_dummy_requirements[0].id)
            .unwrap()["recorded_value"],
        "C0103"
    );
    assert_eq!(
        middle_dummies
            .iter()
            .find(|group| group["requirement_id"] == axis_dummy_requirements[1].id)
            .unwrap()["location_options"],
        json!(["C0104"])
    );
    let second_dummy = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[1],
            "axis-dummy-second-site",
            3,
            "axis",
            "C0104",
        ),
    );
    assert_success(&second_dummy, "record the second whole Axis dummy group");
    let after_both_dummies = capture_tree(&save_dir).expect("capture both Axis dummy choices");
    let both_dummy_snapshot: Value = after_both_dummies
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .map(|(_, bytes)| serde_json::from_slice(bytes).expect("parse dummy snapshot"))
        .max_by_key(|snapshot: &Value| snapshot["version"].as_u64().unwrap_or_default())
        .expect("snapshot with both Axis dummy choices");
    assert_eq!(
        both_dummy_snapshot["state"]["policy"]["initial_supplies"], initial_stock,
        "non-spendable dummies do not alter regular opening stock"
    );
    assert_eq!(
        both_dummy_snapshot["state"]["promoted_player_supply_groups"],
        both_dump_snapshot["state"]["promoted_player_supply_groups"],
        "dummy choices do not promote or spend regular supply"
    );
    let dummy_records = &both_dummy_snapshot["state"]["records"];
    assert_eq!(
        dummy_records[&axis_dummy_requirements[0].id]["value"],
        "C0103"
    );
    assert_eq!(
        dummy_records[&axis_dummy_requirements[1].id]["value"],
        "C0104"
    );
    let accepted_bytes = after_both_dummies;
    let repeated_dump2 = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&dump2_requirement, "axis-dump2-repeat", 4, "axis", "C0102"),
    );
    assert_failure_contains(&repeated_dump2, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let reopen = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopen, "reopen the recorded Axis supply choice");
    let reopened_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&reopened_view, "show the reopened Axis stock to its owner");
    let parsed = validate_client_hotseat_view(
        root,
        &String::from_utf8_lossy(&reopened_view.stdout),
        "axis",
    );
    let recorded_group = parsed["own"]["player_supply_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|candidate| candidate["requirement_id"] == requirement.id)
        .expect("reopened Axis choice is visible");
    assert_eq!(recorded_group["recorded_value"], "C0101");
    let recorded_dump2 = parsed["own"]["player_supply_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|candidate| candidate["requirement_id"] == dump2_requirement.id)
        .expect("reopened Dump 2 choice is visible");
    assert_eq!(recorded_dump2["recorded_value"], "C0102");
    let promoted_stock = parsed["own"]["initial_supplies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|supply| {
            supply["inventory_id"]
                .as_str()
                .is_some_and(|id| id.starts_with(&format!("{}:counter:", requirement.id)))
        })
        .collect::<Vec<_>>();
    assert_eq!(promoted_stock.len(), 3);
    assert!(promoted_stock.iter().all(|supply| {
        supply["location"] == "C0101"
            && supply["kind"] == "regular-supply-unit"
            && supply["ammo_points"] == 40
            && supply["fuel_points"] == 50
    }));
    let promoted_dump2_stock = parsed["own"]["initial_supplies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|supply| {
            supply["inventory_id"]
                .as_str()
                .is_some_and(|id| id.starts_with(&format!("{}:counter:", dump2_requirement.id)))
        })
        .collect::<Vec<_>>();
    assert_eq!(promoted_dump2_stock.len(), 3);
    assert!(promoted_dump2_stock.iter().all(|supply| {
        supply["location"] == "C0102"
            && supply["kind"] == "regular-supply-unit"
            && supply["ammo_points"] == 40
            && supply["fuel_points"] == 50
    }));
    let visible_axis_dummies = parsed["own"]["opening_dummy_supply_groups"]
        .as_array()
        .expect("Axis owner view includes both dummy choices");
    assert_eq!(visible_axis_dummies.len(), 2);
    for (requirement, expected_location) in [
        (&axis_dummy_requirements[0], "C0103"),
        (&axis_dummy_requirements[1], "C0104"),
    ] {
        let visible = visible_axis_dummies
            .iter()
            .find(|group| group["requirement_id"] == requirement.id)
            .expect("own Axis dummy group survives reopening");
        assert_eq!(visible["owner"], "axis");
        assert_eq!(visible["count"], 3);
        assert_eq!(visible["kind"], "dummy-supply-unit");
        assert_eq!(visible["non_spendable"], true);
        assert_eq!(visible["recorded_value"], expected_location);
        assert_eq!(visible["location_options"], json!([]));
        assert_eq!(visible["marker_ids"].as_array().unwrap().len(), 3);
        assert_eq!(
            visible["marker_ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|marker| marker.as_str().unwrap())
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            3
        );
    }
    assert_eq!(
        parsed["own"]["initial_supplies"].as_array().unwrap().len(),
        21,
        "15 fixed plus six promoted regular counters; dummy markers are not inventory"
    );
    assert!(
        parsed["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| {
                !supply["inventory_id"]
                    .as_str()
                    .unwrap()
                    .contains("dummy-location")
            })
    );
    assert_eq!(parsed["start_eligible"], false);
    let cw_reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&cw_reopened, "keep the opponent view redacted after replay");
    let cw_reopened_text = String::from_utf8_lossy(&cw_reopened.stdout);
    assert!(!cw_reopened_text.contains(&requirement.id));
    assert!(!cw_reopened_text.contains(&dump2_requirement.id));
    assert!(!cw_reopened_text.contains("C0101"));
    assert!(!cw_reopened_text.contains("C0102"));
    for requirement in &axis_dummy_requirements {
        assert!(!cw_reopened_text.contains(&requirement.id));
    }
    assert!(!cw_reopened_text.contains("C0103"));
    assert!(!cw_reopened_text.contains("C0104"));
    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("axis-dump1-premature-start", 4),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let reverse_save_dir = temporary.path().join("axis-both-dumps-reverse-order");
    let reverse_init = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &reverse_init,
        "initialize reversed Axis dump confirmation order",
    );
    let reverse_dump2 = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&dump2_requirement, "axis-dump2-first", 0, "axis", "C0102"),
    );
    assert_success(&reverse_dump2, "record Dump 2 before Dump 1");
    let reverse_dump1 = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "axis-dump1-second", 1, "axis", "C0101"),
    );
    assert_success(&reverse_dump1, "record Dump 1 after Dump 2");
    let reverse_reopen = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reverse_reopen, "reopen the reversed Axis dump choices");
    let reverse_view = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&reverse_view, "view both reversed Axis dump choices");
    let reverse_view: Value = serde_json::from_slice(&reverse_view.stdout).unwrap();
    let reverse_groups = reverse_view["own"]["player_supply_groups"]
        .as_array()
        .unwrap();
    assert_eq!(reverse_groups.len(), 2);
    assert_eq!(
        reverse_groups
            .iter()
            .find(|candidate| candidate["requirement_id"] == requirement.id)
            .unwrap()["recorded_value"],
        "C0101"
    );
    assert_eq!(
        reverse_groups
            .iter()
            .find(|candidate| candidate["requirement_id"] == dump2_requirement.id)
            .unwrap()["recorded_value"],
        "C0102"
    );
    assert_eq!(reverse_view["start_eligible"], false);
    let reverse_dummy2 = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[1],
            "axis-dummy-second-before-first",
            2,
            "axis",
            "C0104",
        ),
    );
    assert_success(
        &reverse_dummy2,
        "record the second Axis dummy before the first",
    );
    let reverse_dummy1 = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &axis_dummy_requirements[0],
            "axis-dummy-first-after-second",
            3,
            "axis",
            "C0103",
        ),
    );
    assert_success(
        &reverse_dummy1,
        "record the first Axis dummy after the second",
    );
    let reverse_dummy_bytes = capture_tree(&reverse_save_dir).unwrap();
    let reverse_dummy_reopen = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &reverse_dummy_reopen,
        "reopen the reversed dummy-group order",
    );
    assert_eq!(
        capture_tree(&reverse_save_dir).unwrap(),
        reverse_dummy_bytes
    );
    let reverse_dummy_view = invoke_hotseat(
        &reverse_save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&reverse_dummy_view, "view both reversed Axis dummy choices");
    let reverse_dummy_view: Value = serde_json::from_slice(&reverse_dummy_view.stdout).unwrap();
    for (requirement, expected_location) in [
        (&axis_dummy_requirements[0], "C0103"),
        (&axis_dummy_requirements[1], "C0104"),
    ] {
        assert_eq!(
            reverse_dummy_view["own"]["opening_dummy_supply_groups"]
                .as_array()
                .unwrap()
                .iter()
                .find(|group| group["requirement_id"] == requirement.id)
                .unwrap()["recorded_value"],
            expected_location
        );
    }
}

#[test]
fn compiled_hotseat_records_and_reopens_cairo_supply_distribution() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract: Value = serde_json::from_slice(
        &fs::read(&contract_path).expect("read source-verified Cairo contract"),
    )
    .expect("parse source-verified Cairo contract");
    let groups = contract["player_supply_groups"]["groups"]
        .as_array()
        .expect("verified player supply groups");
    assert_eq!(
        groups.len(),
        5,
        "Axis Dumps 1 and 2 are separate source rows"
    );
    let alexandria = groups
        .iter()
        .find(|group| group["requirement_id"] == "setup.cw.supply.adds.0.alexandria-distribution")
        .expect("Alexandria source row has a separate player distribution requirement");
    assert_eq!(
        alexandria["distribution_options"],
        json!(["E3613x1.E3714x2", "E3613x2.E3714x1", "E3613x3", "E3714x3"])
    );
    let cairo = groups
        .iter()
        .find(|group| group["requirement_id"] == "setup.cw.supply.adds.1.cairo-distribution")
        .expect("Cairo source row has a player distribution requirement");
    assert_eq!(
        cairo["source_pointer"],
        "/abstractions/air_and_logistics/adds/cw/supply/1"
    );
    assert_eq!(cairo["placement"], json!({"place": "cairo"}));
    assert_eq!(cairo["count"], 3);
    assert_eq!(cairo["ammo_points"], 40);
    assert_eq!(cairo["fuel_points"], 60);
    assert_eq!(
        cairo["location_options"],
        json!(["E1730", "E1829", "E1830", "E1930", "E1931"])
    );
    let options = cairo["distribution_options"]
        .as_array()
        .expect("source- and cap-derived Cairo distributions");
    assert_eq!(options.len(), 35);
    let choice = "E1730x2.E1829x1";
    assert!(options.iter().any(|option| option == choice));
    let requirement = HotseatRequirement {
        id: cairo["requirement_id"].as_str().unwrap().to_owned(),
        side: "cw".to_owned(),
        value: choice.to_owned(),
    };

    let save_dir = temporary.path().join("cairo-supply-choice");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound Cairo setup");
    let before = capture_tree(&save_dir).expect("capture initial Cairo setup");
    let snapshot_path = before
        .keys()
        .find(|path| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .unwrap();
    let initial_snapshot: Value = serde_json::from_slice(&before[snapshot_path]).unwrap();
    let initial_stock = initial_snapshot["initial_state"]["policy"]["initial_supplies"].clone();
    assert!(
        initial_stock
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| !cairo["location_options"]
                .as_array()
                .unwrap()
                .iter()
                .any(|cell| supply["location"] == *cell)),
        "the Cairo source row does not become opening stock before player choice"
    );
    let initial_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&initial_view, "show pending Cairo distribution to owner");
    let initial_view: Value = serde_json::from_slice(&initial_view.stdout).unwrap();
    let visible = initial_view["own"]["player_supply_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["requirement_id"] == requirement.id)
        .expect("Cairo group appears in the Commonwealth view");
    assert_eq!(
        visible["distribution_options"],
        cairo["distribution_options"]
    );
    assert_eq!(visible["recorded_value"], Value::Null);

    let command_path = temporary.path().join("prepared-cairo-command.json");
    let command = json!({
        "schema": "cna-local-hotseat-command/v3",
        "operation": "player-supply-group-distribution",
        "session": initial_view["session_binding"].clone(),
        "actor": "cw",
        "requirement_id": requirement.id,
        "request_id": "cw-cairo-choice-command",
        "distribution": choice,
    });
    for (request_id, actor, distribution, expected_error) in [
        (
            "cw-cairo-wrong-owner",
            "axis",
            choice,
            "not offered for its owner",
        ),
        (
            "cw-cairo-over-count",
            "cw",
            "E1730x4",
            "not offered for its owner",
        ),
        (
            "cw-cairo-unknown-hex",
            "cw",
            "E1730x2.E1831x1",
            "not offered for its owner",
        ),
        (
            "cw-cairo-incomplete",
            "cw",
            "E1730x2",
            "not offered for its owner",
        ),
    ] {
        let mut rejected_command = command.clone();
        rejected_command["request_id"] = json!(request_id);
        rejected_command["actor"] = json!(actor);
        rejected_command["distribution"] = json!(distribution);
        fs::write(
            &command_path,
            serde_json::to_vec(&rejected_command).unwrap(),
        )
        .unwrap();
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-apply-command",
            &[
                "--command-file".to_owned(),
                command_path.display().to_string(),
            ],
        );
        assert_failure_contains(&rejected, expected_error);
        assert_eq!(capture_tree(&save_dir).unwrap(), before);
    }

    let stale_command = {
        let mut stale = command.clone();
        stale["session"]["snapshot_digest"] = json!(format!("sha256:{}", "0".repeat(64)));
        stale["request_id"] = json!("cw-cairo-stale-command");
        stale
    };
    fs::write(&command_path, serde_json::to_vec(&stale_command).unwrap()).unwrap();
    let stale = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&stale, "different or stale verified session generation");
    assert_eq!(capture_tree(&save_dir).unwrap(), before);

    fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_success(&accepted, "apply an explicit Cairo distribution command");
    let accepted_bytes = capture_tree(&save_dir).expect("capture accepted Cairo distribution");
    let accepted_snapshot = accepted_bytes
        .iter()
        .filter(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .map(|(_, bytes)| serde_json::from_slice::<Value>(bytes).unwrap())
        .max_by_key(|snapshot| snapshot["version"].as_u64().unwrap_or_default())
        .expect("accepted save has a snapshot");
    assert_eq!(
        accepted_snapshot["state"]["policy"]["initial_supplies"], initial_stock,
        "player selection leaves authored fixed stock unchanged"
    );
    let promoted = &accepted_snapshot["state"]["promoted_player_supply_groups"][&requirement.id];
    assert_eq!(promoted["location"], choice);
    assert_eq!(
        promoted["allocations"],
        json!([
            {"location": "E1730", "count": 2},
            {"location": "E1829", "count": 1}
        ])
    );

    let tampered_relative = accepted_bytes
        .keys()
        .filter(|path| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .max_by_key(|path| {
            serde_json::from_slice::<Value>(&accepted_bytes[*path])
                .expect("parse accepted snapshots")["version"]
                .as_u64()
                .unwrap_or_default()
        })
        .unwrap()
        .clone();
    let tampered_dir = temporary.path().join("cairo-supply-tampered");
    let tampered = copy_with_snapshot_mutation(
        &accepted_bytes,
        &tampered_relative,
        &tampered_dir,
        |snapshot| {
            snapshot["state"]["promoted_player_supply_groups"][&requirement.id]["allocations"][0]
                ["count"] = json!(3);
        },
    );
    let tampered_open = invoke_hotseat(
        &tampered_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert!(
        !tampered_open.status.success(),
        "tampered allocations reject on replay"
    );
    assert_eq!(capture_tree(&tampered_dir).unwrap(), tampered);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen Cairo stock in a separate process");
    let reopened_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&reopened_view, "show restored Cairo stock to Commonwealth");
    let reopened_text = String::from_utf8_lossy(&reopened_view.stdout);
    let parsed = validate_client_hotseat_view(root, &reopened_text, "cw");
    let recorded_group = parsed["own"]["player_supply_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["requirement_id"] == requirement.id)
        .unwrap();
    assert_eq!(recorded_group["recorded_value"], choice);
    let inventory = parsed["own"]["initial_supplies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            item["inventory_id"]
                .as_str()
                .unwrap()
                .starts_with(&format!("{}:counter:", requirement.id))
        })
        .collect::<Vec<_>>();
    assert_eq!(inventory.len(), 3);
    assert_eq!(inventory[0]["location"], "E1730");
    assert_eq!(inventory[1]["location"], "E1730");
    assert_eq!(inventory[2]["location"], "E1829");
    assert!(inventory.iter().all(|item| {
        item["kind"] == "regular-supply-unit"
            && item["ammo_points"] == 40
            && item["fuel_points"] == 60
    }));
    assert_eq!(parsed["start_eligible"], false);

    let axis_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&axis_view, "hide Commonwealth Cairo detail from Axis");
    let axis_view: Value = serde_json::from_slice(&axis_view.stdout).unwrap();
    let axis_groups = axis_view["own"]["player_supply_groups"]
        .as_array()
        .expect("Axis sees only its own supply group");
    assert_eq!(axis_groups.len(), 2);
    assert!(axis_groups.iter().all(|group| group["owner"] == "axis"));
    assert_eq!(
        axis_groups
            .iter()
            .map(|group| group["location_options"].clone())
            .collect::<Vec<_>>(),
        vec![json!(["C0101"]), json!(["C0102"])]
    );
    assert!(!axis_view.to_string().contains(&requirement.id));
    assert!(!axis_view.to_string().contains(choice));
    assert_eq!(axis_view["start_eligible"], false);

    let repeated = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "cw-cairo-repeat", 1, "cw", choice),
    );
    assert_failure_contains(&repeated, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let blocked_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("cw-cairo-premature-start", 1),
    );
    assert_failure_contains(
        &blocked_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
}

#[test]
fn compiled_hotseat_records_and_reopens_alexandria_and_cairo_in_either_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract: Value = serde_json::from_slice(
        &fs::read(&contract_path).expect("read source-verified city supply contract"),
    )
    .expect("parse source-verified city supply contract");
    let groups = contract["player_supply_groups"]["groups"]
        .as_array()
        .expect("verified player supply groups");
    let find_group = |id: &str| {
        groups
            .iter()
            .find(|group| group["requirement_id"] == id)
            .unwrap_or_else(|| panic!("source contract contains {id}"))
    };
    let alexandria = find_group("setup.cw.supply.adds.0.alexandria-distribution");
    let cairo = find_group("setup.cw.supply.adds.1.cairo-distribution");
    let alexandria_choice = "E3613x2.E3714x1";
    let cairo_choice = "E1730x1.E1829x2";
    assert_eq!(
        alexandria["source_pointer"],
        "/abstractions/air_and_logistics/adds/cw/supply/0"
    );
    assert_eq!(alexandria["count"], 3);
    assert_eq!(alexandria["ammo_points"], 40);
    assert_eq!(alexandria["fuel_points"], 60);
    assert!(
        alexandria["distribution_options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|option| option == alexandria_choice)
    );
    assert!(
        cairo["distribution_options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|option| option == cairo_choice)
    );

    for (save_name, order) in [
        (
            "alexandria-then-cairo",
            [
                (
                    "setup.cw.supply.adds.0.alexandria-distribution",
                    alexandria_choice,
                ),
                ("setup.cw.supply.adds.1.cairo-distribution", cairo_choice),
            ],
        ),
        (
            "cairo-then-alexandria",
            [
                ("setup.cw.supply.adds.1.cairo-distribution", cairo_choice),
                (
                    "setup.cw.supply.adds.0.alexandria-distribution",
                    alexandria_choice,
                ),
            ],
        ),
    ] {
        let save_dir = temporary.path().join(save_name);
        let initialized = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        );
        assert_success(&initialized, "initialize two-city supply setup");
        let initial_bytes = capture_tree(&save_dir).expect("capture unmodified setup");
        let initial_snapshot: Value = serde_json::from_slice(
            initial_bytes
                .iter()
                .find(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
                .map(|(_, bytes)| bytes.as_slice())
                .expect("initial save has a snapshot"),
        )
        .expect("parse initial snapshot");
        let initial_stock = initial_snapshot["initial_state"]["policy"]["initial_supplies"].clone();

        let before_choice = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments("cw"),
        );
        assert_success(
            &before_choice,
            "show both pending city choices to Commonwealth",
        );
        let before_view: Value = serde_json::from_slice(&before_choice.stdout).unwrap();
        assert_eq!(
            before_view["own"]["player_supply_groups"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(before_view["start_eligible"], false);

        for (index, (requirement_id, choice)) in order.into_iter().enumerate() {
            let current_view = if index == 0 {
                before_view.clone()
            } else {
                let output = invoke_hotseat(
                    &save_dir,
                    &contract_path,
                    &selection,
                    "source-hotseat-view",
                    &viewer_side_arguments("cw"),
                );
                assert_success(&output, "refresh binding after the first city allocation");
                serde_json::from_slice::<Value>(&output.stdout).unwrap()
            };
            let visible = current_view["own"]["player_supply_groups"]
                .as_array()
                .unwrap()
                .iter()
                .find(|group| group["requirement_id"] == requirement_id)
                .expect("selected city group remains independently visible");
            assert_eq!(visible["recorded_value"], Value::Null);
            assert!(
                visible["distribution_options"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|option| option == choice)
            );

            if index == 0 {
                let mut invalid = json!({
                    "schema": "cna-local-hotseat-command/v3",
                    "operation": "player-supply-group-distribution",
                    "session": current_view["session_binding"].clone(),
                    "actor": "cw",
                    "requirement_id": requirement_id,
                    "request_id": format!("{save_name}-over-capacity"),
                    "distribution": "E3613x4",
                });
                if requirement_id == "setup.cw.supply.adds.1.cairo-distribution" {
                    invalid["distribution"] = json!("E1730x4");
                }
                let command_path = temporary.path().join(format!("{save_name}-invalid.json"));
                fs::write(&command_path, serde_json::to_vec(&invalid).unwrap()).unwrap();
                let rejected = invoke_hotseat(
                    &save_dir,
                    &contract_path,
                    &selection,
                    "source-hotseat-apply-command",
                    &[
                        "--command-file".to_owned(),
                        command_path.display().to_string(),
                    ],
                );
                assert_failure_contains(&rejected, "not offered for its owner");
                assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
            }

            let command_path = temporary.path().join(format!("{save_name}-{index}.json"));
            let command = json!({
                "schema": "cna-local-hotseat-command/v3",
                "operation": "player-supply-group-distribution",
                "session": current_view["session_binding"].clone(),
                "actor": "cw",
                "requirement_id": requirement_id,
                "request_id": format!("{save_name}-{index}-choice"),
                "distribution": choice,
            });
            fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();
            let accepted = invoke_hotseat(
                &save_dir,
                &contract_path,
                &selection,
                "source-hotseat-apply-command",
                &[
                    "--command-file".to_owned(),
                    command_path.display().to_string(),
                ],
            );
            assert_success(&accepted, "apply one offered city distribution");
        }

        let reopened = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-open",
            &[],
        );
        assert_success(&reopened, "reopen both city allocations in a new process");
        let owner_view = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments("cw"),
        );
        assert_success(&owner_view, "show both recorded city groups to their owner");
        let owner_view =
            validate_client_hotseat_view(root, &String::from_utf8_lossy(&owner_view.stdout), "cw");
        assert_eq!(owner_view["start_eligible"], false);
        let supplies = owner_view["own"]["initial_supplies"]
            .as_array()
            .expect("owner view contains typed starting supplies");
        for (requirement_id, choice, expected_locations) in [
            (
                "setup.cw.supply.adds.0.alexandria-distribution",
                alexandria_choice,
                [("E3613", 2), ("E3714", 1)],
            ),
            (
                "setup.cw.supply.adds.1.cairo-distribution",
                cairo_choice,
                [("E1730", 1), ("E1829", 2)],
            ),
        ] {
            let visible = owner_view["own"]["player_supply_groups"]
                .as_array()
                .unwrap()
                .iter()
                .find(|group| group["requirement_id"] == requirement_id)
                .expect("group remains visible after replay");
            assert_eq!(visible["recorded_value"], choice);
            let group_stock = supplies
                .iter()
                .filter(|supply| {
                    supply["inventory_id"]
                        .as_str()
                        .is_some_and(|id| id.starts_with(&format!("{requirement_id}:counter:")))
                })
                .collect::<Vec<_>>();
            assert_eq!(group_stock.len(), 3);
            assert!(group_stock.iter().all(|supply| {
                supply["kind"] == "regular-supply-unit"
                    && supply["ammo_points"] == 40
                    && supply["fuel_points"] == 60
            }));
            for (location, count) in expected_locations {
                assert_eq!(
                    group_stock
                        .iter()
                        .filter(|supply| supply["location"] == location)
                        .count(),
                    count,
                    "the reopened group preserves its exact player-selected hex allocation"
                );
            }
        }
        let current_bytes = capture_tree(&save_dir).expect("capture reopened two-city save");
        let current_snapshot: Value = serde_json::from_slice(
            current_bytes
                .iter()
                .find(|(path, _)| path.file_name().is_some_and(|name| name == "snapshot.json"))
                .map(|(_, bytes)| bytes.as_slice())
                .expect("reopened save has a snapshot"),
        )
        .expect("parse reopened two-city snapshot");
        assert_eq!(
            current_snapshot["state"]["policy"]["initial_supplies"], initial_stock,
            "player-selected stocks do not overwrite source-fixed stocks"
        );

        let axis_view = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments("axis"),
        );
        assert_success(&axis_view, "hide Commonwealth city detail from Axis");
        let axis_view: Value = serde_json::from_slice(&axis_view.stdout).unwrap();
        let axis_groups = axis_view["own"]["player_supply_groups"]
            .as_array()
            .expect("Axis sees only its own supply group");
        assert_eq!(axis_groups.len(), 2);
        assert!(axis_groups.iter().all(|group| group["owner"] == "axis"));
        assert_eq!(
            axis_groups
                .iter()
                .map(|group| group["location_options"].clone())
                .collect::<Vec<_>>(),
            vec![json!(["C0101"]), json!(["C0102"])]
        );
        assert!(!axis_view.to_string().contains("alexandria-distribution"));
        assert!(!axis_view.to_string().contains("cairo-distribution"));
        assert_eq!(axis_view["start_eligible"], false);
        let blocked_start = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-start",
            &start_arguments(&format!("{save_name}-premature-start"), 1),
        );
        assert_failure_contains(
            &blocked_start,
            "partial source-bound setup contract is not Start-eligible",
        );
        assert_eq!(capture_tree(&save_dir).unwrap(), current_bytes);
    }

    let mut prior_contract = contract.clone();
    // Match Python's historical projection: the Cairo-only contract predates
    // Alexandria, the dummy-group extension, and the rail fact. Do not test a
    // hybrid current contract as though it were a valid prior schema.
    remove_opening_dummy_and_rail_extensions(&mut prior_contract);
    prior_contract["player_supply_groups"]["groups"] = json!(
        groups
            .iter()
            .filter(|group| {
                group["requirement_id"] != "setup.cw.supply.adds.0.alexandria-distribution"
                    && group["requirement_id"] != "setup.axis.supply.replaces.5.dump1-location"
                    && group["requirement_id"] != "setup.axis.supply.replaces.6.dump2-location"
            })
            .cloned()
            .collect::<Vec<_>>()
    );
    assert!(prior_contract.get("opening_dummy_supply_groups").is_none());
    assert!(prior_contract.get("opening_rail_terminal").is_none());
    assert_eq!(
        prior_contract["player_supply_groups"]["groups"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "the historical projection retains the together-supply and Cairo choices only"
    );
    refresh_hotseat_contract_digest(&mut prior_contract);
    let prior_contract_path = temporary.path().join("prior-cairo-hotseat-contract.json");
    fs::write(
        &prior_contract_path,
        serde_json::to_vec(&prior_contract).unwrap(),
    )
    .unwrap();
    let prior_save = temporary.path().join("prior-cairo-save");
    let prior_init = invoke_hotseat(
        &prior_save,
        &prior_contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&prior_init, "initialize a preserved earlier Cairo contract");
    let prior_initial_bytes = capture_tree(&prior_save).expect("capture historical Cairo setup");
    let prior_initial_view = invoke_hotseat(
        &prior_save,
        &prior_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&prior_initial_view, "show the earlier Cairo-only offer");
    let prior_initial_view: Value = serde_json::from_slice(&prior_initial_view.stdout).unwrap();
    assert_eq!(prior_initial_view["schema"], "cna-local-hotseat-view/v10");
    assert!(
        prior_initial_view["own"]
            .get("opening_rail_terminal")
            .is_none()
    );
    let prior_cairo = prior_initial_view["own"]["player_supply_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["requirement_id"] == "setup.cw.supply.adds.1.cairo-distribution")
        .expect("the earlier Cairo group remains offered");
    let mut hybrid_contract = prior_contract.clone();
    hybrid_contract["opening_rail_terminal"] = contract["opening_rail_terminal"].clone();
    refresh_hotseat_contract_digest(&mut hybrid_contract);
    let hybrid_contract_path = temporary.path().join("hybrid-cairo-hotseat-contract.json");
    fs::write(
        &hybrid_contract_path,
        serde_json::to_vec(&hybrid_contract).unwrap(),
    )
    .unwrap();
    let rejected_hybrid = invoke_hotseat(
        &prior_save,
        &hybrid_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(&rejected_hybrid, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&prior_save).unwrap(),
        prior_initial_bytes,
        "a historical Cairo contract carrying the newer rail extension must be rejected without rewriting"
    );
    let prior_choice = prior_cairo["distribution_options"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let prior_command_path = temporary.path().join("prior-cairo-choice.json");
    let prior_command = json!({
        "schema": "cna-local-hotseat-command/v3",
        "operation": "player-supply-group-distribution",
        "session": prior_initial_view["session_binding"].clone(),
        "actor": "cw",
        "requirement_id": "setup.cw.supply.adds.1.cairo-distribution",
        "request_id": "prior-cairo-choice",
        "distribution": prior_choice,
    });
    fs::write(
        &prior_command_path,
        serde_json::to_vec(&prior_command).unwrap(),
    )
    .unwrap();
    let prior_recorded = invoke_hotseat(
        &prior_save,
        &prior_contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            prior_command_path.display().to_string(),
        ],
    );
    assert_success(
        &prior_recorded,
        "record the existing Cairo choice in the prior format",
    );
    let prior_recorded_bytes = capture_tree(&prior_save).expect("capture earlier Cairo choice");
    let prior_open = invoke_hotseat(
        &prior_save,
        &prior_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&prior_open, "reopen the earlier Cairo-only contract");
    assert_eq!(
        capture_tree(&prior_save).unwrap(),
        prior_recorded_bytes,
        "reopening an earlier contract must not rewrite its saved Cairo choice"
    );
    let prior_view = invoke_hotseat(
        &prior_save,
        &prior_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&prior_view, "show the preserved earlier city setup");
    let prior_view: Value = serde_json::from_slice(&prior_view.stdout).unwrap();
    assert_eq!(
        prior_view["own"]["player_supply_groups"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        prior_view["own"]["player_supply_groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|group| {
                group["requirement_id"] == "setup.cw.supply.adds.1.cairo-distribution"
            })
            .unwrap()["recorded_value"],
        prior_choice
    );
    assert!(!prior_view.to_string().contains("alexandria-distribution"));
    assert_eq!(
        prior_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|supply| {
                supply["inventory_id"].as_str().is_some_and(|id| {
                    id.starts_with("setup.cw.supply.adds.0.alexandria-distribution:counter:")
                })
            })
            .count(),
        0
    );
    assert_eq!(prior_view["start_eligible"], false);
}

#[test]
fn compiled_hotseat_records_and_reopens_three_nonspendable_dummy_markers_after_real_supply() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract: Value = serde_json::from_slice(
        &fs::read(&contract_path).expect("read source-verified dummy projection"),
    )
    .expect("parse source-verified dummy projection");
    let dummy = &contract["opening_dummy_supply_groups"]["groups"][0];
    let dummy_id = "setup.cw.supply.replaces.3.dummy-location";
    assert_eq!(dummy["requirement_id"], dummy_id);
    assert_eq!(dummy["owner"], "cw");
    assert_eq!(dummy["count"], 3);
    assert_eq!(
        dummy["source_pointer"],
        "/abstractions/air_and_logistics/replaces/cw/supply/3"
    );
    assert_eq!(dummy["location_options"], json!(["D3613"]));
    assert_eq!(
        dummy["source"]["rule_references"],
        json!([
            "CNA1979:60.92",
            "CNA1979:32.11",
            "CNA1979:32.14",
            "CNA1979:32.18",
            "R-128"
        ])
    );
    let axis_dummies = contract["opening_dummy_supply_groups"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|group| group["owner"] == "axis")
        .collect::<Vec<_>>();
    assert_eq!(axis_dummies.len(), 2);
    assert_eq!(
        axis_dummies[0]["requirement_id"],
        "setup.axis.supply.replaces.8.dummy-location"
    );
    assert_eq!(
        axis_dummies[0]["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/8"
    );
    assert_eq!(axis_dummies[0]["location_options"], json!(["C0103"]));
    assert_eq!(
        axis_dummies[1]["requirement_id"],
        "setup.axis.supply.replaces.9.dummy-location"
    );
    assert_eq!(
        axis_dummies[1]["source_pointer"],
        "/abstractions/air_and_logistics/replaces/axis/supply/9"
    );
    assert_eq!(axis_dummies[1]["location_options"], json!(["C0104"]));
    assert!(axis_dummies.iter().all(|group| group["count"] == 3));
    let rail_terminal = &contract["opening_rail_terminal"];
    assert_eq!(
        rail_terminal["kind"],
        "source-defined-operational-rail-terminal"
    );
    assert_eq!(rail_terminal["status"], "operational");
    assert_eq!(rail_terminal["place_id"], "mersa-matruh");
    assert_eq!(rail_terminal["place_name"], "Mersa Matruh");
    assert_eq!(rail_terminal["hex_id"], "D3714");
    assert_eq!(
        rail_terminal["source_pointer"],
        "/construction/railroad_ends"
    );
    assert_eq!(rail_terminal["rule_reference"], "CNA1979:60.7");
    assert_eq!(
        rail_terminal["source"]["rule_path"],
        "rules/scenarios/10-the-italians.md"
    );
    for field in [
        "scenario_sha256",
        "rule_sha256",
        "map_sha256",
        "places_sha256",
    ] {
        assert!(rail_terminal["source"][field].as_str().unwrap().len() == 64);
    }

    let mut previous_contract = contract.clone();
    // Reconstruct the exact previously accepted projection. Retaining the new
    // Axis choice while dropping newer fields would create an unsupported
    // hybrid contract, not a legacy save.
    remove_opening_dummy_and_rail_extensions(&mut previous_contract);
    refresh_hotseat_contract_digest(&mut previous_contract);
    let previous_contract_path = temporary.path().join("previous-v10-hotseat.json");
    fs::write(
        &previous_contract_path,
        serde_json::to_vec_pretty(&previous_contract).expect("encode prior hotseat contract"),
    )
    .expect("write prior hotseat contract");
    let previous_save_dir = temporary.path().join("previous-v10-hotseat-save");
    let previous_initialized = invoke_hotseat(
        &previous_save_dir,
        &previous_contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &previous_initialized,
        "initialize the previously supported v10 contract without dummy support",
    );
    let previous_bytes = capture_tree(&previous_save_dir).expect("capture prior v10 save");
    let previous_reopened = invoke_hotseat(
        &previous_save_dir,
        &previous_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &previous_reopened,
        "reopen the previously supported v10 contract without dummy support",
    );
    assert_eq!(
        capture_tree(&previous_save_dir).unwrap(),
        previous_bytes,
        "prior v10 replay must not add a dummy group or rewrite the save"
    );
    let previous_view = invoke_hotseat(
        &previous_save_dir,
        &previous_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(
        &previous_view,
        "keep the new dummy choice absent from a prior v10 owner view",
    );
    let previous_view: Value = serde_json::from_slice(&previous_view.stdout).unwrap();
    assert_eq!(previous_view["schema"], "cna-local-hotseat-view/v10");
    assert!(
        previous_view["own"]
            .get("opening_dummy_supply_groups")
            .is_none()
    );
    assert!(previous_view["own"].get("opening_rail_terminal").is_none());
    assert!(!previous_view.to_string().contains(dummy_id));

    let mut previous_commonwealth_dummy = contract.clone();
    previous_commonwealth_dummy["opening_dummy_supply_groups"]["groups"]
        .as_array_mut()
        .unwrap()
        .retain(|group| group["owner"] == "cw");
    remove_new_axis_attachment_group_extensions(&mut previous_commonwealth_dummy);
    refresh_hotseat_contract_digest(&mut previous_commonwealth_dummy);
    let previous_commonwealth_dummy_path = temporary
        .path()
        .join("previous-commonwealth-dummy-hotseat.json");
    fs::write(
        &previous_commonwealth_dummy_path,
        serde_json::to_vec(&previous_commonwealth_dummy).unwrap(),
    )
    .unwrap();
    let previous_commonwealth_dummy_save =
        temporary.path().join("previous-commonwealth-dummy-session");
    let previous_commonwealth_dummy_init = invoke_hotseat(
        &previous_commonwealth_dummy_save,
        &previous_commonwealth_dummy_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &previous_commonwealth_dummy_init,
        "initialize the prior Commonwealth-only dummy contract",
    );
    let previous_commonwealth_dummy_bytes =
        capture_tree(&previous_commonwealth_dummy_save).unwrap();
    let previous_commonwealth_dummy_reopen = invoke_hotseat(
        &previous_commonwealth_dummy_save,
        &previous_commonwealth_dummy_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &previous_commonwealth_dummy_reopen,
        "reopen the prior Commonwealth-only dummy contract",
    );
    assert_eq!(
        capture_tree(&previous_commonwealth_dummy_save).unwrap(),
        previous_commonwealth_dummy_bytes,
        "old replay does not add the two Axis dummy choices"
    );
    let previous_axis_view = invoke_hotseat(
        &previous_commonwealth_dummy_save,
        &previous_commonwealth_dummy_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(
        &previous_axis_view,
        "keep prior Axis owner view without new dummy choices",
    );
    let previous_axis_view: Value = serde_json::from_slice(&previous_axis_view.stdout).unwrap();
    assert_eq!(
        previous_axis_view["own"]["opening_dummy_supply_groups"],
        json!([])
    );
    assert!(!previous_axis_view.to_string().contains("C0103"));
    assert!(!previous_axis_view.to_string().contains("C0104"));

    let save_dir = temporary.path().join("dummy-supply-opening");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound dummy setup");
    let initial_bytes = capture_tree(&save_dir).expect("capture empty starting setup");

    let mut changed_terminal = contract.clone();
    changed_terminal["opening_rail_terminal"]["hex_id"] = json!("D3715");
    refresh_hotseat_contract_digest(&mut changed_terminal);
    let changed_contract_path = temporary.path().join("changed-rail-terminal-contract.json");
    fs::write(
        &changed_contract_path,
        serde_json::to_vec_pretty(&changed_terminal).expect("encode changed rail terminal"),
    )
    .expect("write changed rail terminal contract");
    let changed_terminal_reopen = invoke_hotseat(
        &save_dir,
        &changed_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(
        &changed_terminal_reopen,
        "source-bound hotseat verification failed",
    );
    assert_eq!(
        capture_tree(&save_dir).unwrap(),
        initial_bytes,
        "a changed rail terminal must not rewrite the saved setup"
    );
    let initial_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&initial_view, "show pending dummy group to its owner");
    let initial_view =
        validate_client_hotseat_view(root, &String::from_utf8_lossy(&initial_view.stdout), "cw");
    assert_eq!(
        initial_view["schema"],
        expected_hotseat_view_schema(&contract)
    );
    assert_eq!(
        initial_view["own"]["opening_rail_terminal"]["hex_id"],
        "D3714"
    );
    assert_eq!(
        initial_view["own"]["opening_rail_terminal"]["rule_reference"],
        "CNA1979:60.7"
    );
    assert_eq!(
        initial_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    let initial_regular_supply = initial_view["own"]["initial_supplies"].as_array().unwrap();
    let mersa = initial_regular_supply
        .iter()
        .filter(|supply| {
            supply["inventory_id"]
                .as_str()
                .is_some_and(|id| id.starts_with("starting-supply-cw-replaces-0-"))
        })
        .collect::<Vec<_>>();
    assert_eq!(mersa.len(), 5);
    assert!(mersa.iter().all(|supply| {
        supply["kind"] == "regular-supply-unit"
            && supply["location"] == "D3714"
            && supply["ammo_points"] == 40
            && supply["fuel_points"] == 60
    }));
    let sidi = initial_regular_supply
        .iter()
        .filter(|supply| supply["inventory_id"] == "starting-supply-cw-replaces-1-1")
        .collect::<Vec<_>>();
    assert_eq!(sidi.len(), 1);
    assert_eq!(sidi[0]["kind"], "regular-supply-unit");
    assert_eq!(sidi[0]["location"], "C4131");
    assert_eq!(sidi[0]["ammo_points"], 40);
    assert_eq!(sidi[0]["fuel_points"], 60);
    let initial_dummy = &initial_view["own"]["opening_dummy_supply_groups"][0];
    assert_eq!(initial_dummy["location_options"], json!([]));
    assert_eq!(initial_dummy["recorded_value"], Value::Null);
    assert_eq!(initial_dummy["marker_ids"], json!([]));
    let premature = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &HotseatRequirement {
                id: dummy_id.to_owned(),
                side: "cw".to_owned(),
                value: "D3613".to_owned(),
            },
            "dummy-before-real-stock",
            0,
            "cw",
            "D3613",
        ),
    );
    assert_failure_contains(&premature, "all three real supply groups");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let real_groups = [
        ("setup.cw.supply.replaces.2.together-location", "D3713"),
        (
            "setup.cw.supply.adds.0.alexandria-distribution",
            "E3613x2.E3714x1",
        ),
        (
            "setup.cw.supply.adds.1.cairo-distribution",
            "E1730x1.E1829x2",
        ),
    ];
    let source_groups = contract["player_supply_groups"]["groups"]
        .as_array()
        .unwrap();
    for (version, (requirement_id, location)) in real_groups.iter().enumerate() {
        assert!(source_groups.iter().any(|group| {
            group["requirement_id"] == *requirement_id
                && (group["location_options"]
                    .as_array()
                    .is_some_and(|values| values.iter().any(|value| value == location))
                    || group["distribution_options"]
                        .as_array()
                        .is_some_and(|values| values.iter().any(|value| value == location)))
        }));
        let accepted = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &hotseat_record_arguments(
                &HotseatRequirement {
                    id: (*requirement_id).to_owned(),
                    side: "cw".to_owned(),
                    value: (*location).to_owned(),
                },
                &format!("real-supply-{version}"),
                version as u64,
                "cw",
                location,
            ),
        );
        assert_success(&accepted, "record one verified real opening supply group");
    }
    let ready_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(
        &ready_view,
        "recompute dummy eligibility from the saved real stock",
    );
    let ready_view =
        validate_client_hotseat_view(root, &String::from_utf8_lossy(&ready_view.stdout), "cw");
    let ready_dummy = &ready_view["own"]["opening_dummy_supply_groups"][0];
    assert_eq!(
        ready_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .len(),
        15
    );
    let verified_stock = ready_view["own"]["initial_supplies"].as_array().unwrap();
    for (requirement_id, expected_count, expected_location, expected_ammo, expected_fuel) in [
        (
            "setup.cw.supply.replaces.2.together-location",
            3,
            "D3713",
            40,
            30,
        ),
        (
            "setup.cw.supply.adds.0.alexandria-distribution",
            3,
            "",
            40,
            60,
        ),
        ("setup.cw.supply.adds.1.cairo-distribution", 3, "", 40, 60),
    ] {
        let units = verified_stock
            .iter()
            .filter(|supply| {
                supply["inventory_id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with(&format!("{requirement_id}:counter:")))
            })
            .collect::<Vec<_>>();
        assert_eq!(units.len(), expected_count);
        assert!(units.iter().all(|supply| {
            supply["kind"] == "regular-supply-unit"
                && (expected_location.is_empty() || supply["location"] == expected_location)
                && supply["ammo_points"] == expected_ammo
                && supply["fuel_points"] == expected_fuel
        }));
    }
    assert_eq!(
        verified_stock
            .iter()
            .filter(|supply| {
                supply["inventory_id"].as_str().is_some_and(|id| {
                    id.starts_with("setup.cw.supply.adds.0.alexandria-distribution:counter:")
                })
            })
            .map(|supply| supply["location"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from(["E3613", "E3714"])
    );
    assert_eq!(
        verified_stock
            .iter()
            .filter(|supply| {
                supply["inventory_id"].as_str().is_some_and(|id| {
                    id.starts_with("setup.cw.supply.adds.1.cairo-distribution:counter:")
                })
            })
            .map(|supply| supply["location"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>(),
        std::collections::BTreeSet::from(["E1730", "E1829"])
    );
    assert_eq!(ready_dummy["location_options"], json!(["D3613"]));
    assert_eq!(ready_dummy["recorded_value"], Value::Null);
    let unchanged_stock = ready_view["own"]["initial_supplies"].clone();
    let ready_bytes = capture_tree(&save_dir).expect("capture complete real opening stock");

    for (request, actor, location, expected_error) in [
        (
            "dummy-wrong-owner",
            "axis",
            "D3613",
            "does not own setup requirement",
        ),
        (
            "dummy-wrong-hex",
            "cw",
            "D3614",
            "is not allowed for setup requirement",
        ),
    ] {
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &hotseat_record_arguments(
                &HotseatRequirement {
                    id: dummy_id.to_owned(),
                    side: "cw".to_owned(),
                    value: "D3613".to_owned(),
                },
                request,
                3,
                actor,
                location,
            ),
        );
        assert_failure_contains(&rejected, expected_error);
        assert_eq!(capture_tree(&save_dir).unwrap(), ready_bytes);
    }

    let command_path = temporary.path().join("dummy-choice-command.json");
    let command = json!({
        "schema": "cna-local-hotseat-command/v1",
        "operation": "opening-dummy-supply-group-location",
        "session": ready_view["session_binding"].clone(),
        "actor": "cw",
        "requirement_id": dummy_id,
        "request_id": "dummy-choice",
        "value": "D3613"
    });
    fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_success(&accepted, "apply explicit owner dummy-group command");
    let accepted_bytes = capture_tree(&save_dir).expect("capture dummy choice");
    let stale = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&stale, "different or stale verified session generation");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let duplicate = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &HotseatRequirement {
                id: dummy_id.to_owned(),
                side: "cw".to_owned(),
                value: "D3613".to_owned(),
            },
            "dummy-repeat",
            4,
            "cw",
            "D3613",
        ),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &reopened,
        "reopen three dummy markers in a separate process",
    );
    let owner_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(
        &owner_view,
        "show recorded dummy markers only to Commonwealth",
    );
    let owner_view =
        validate_client_hotseat_view(root, &String::from_utf8_lossy(&owner_view.stdout), "cw");
    let recorded_dummy = &owner_view["own"]["opening_dummy_supply_groups"][0];
    assert_eq!(
        owner_view["schema"],
        expected_hotseat_view_schema(&contract)
    );
    assert_eq!(
        owner_view["own"]["opening_rail_terminal"]["hex_id"],
        "D3714"
    );
    assert_eq!(recorded_dummy["recorded_value"], "D3613");
    assert_eq!(recorded_dummy["location_options"], json!([]));
    assert_eq!(recorded_dummy["marker_ids"].as_array().unwrap().len(), 3);
    assert_eq!(
        recorded_dummy["marker_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|marker| marker.as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3
    );
    assert_eq!(owner_view["own"]["initial_supplies"], unchanged_stock);
    assert!(
        owner_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| supply["kind"] == "regular-supply-unit")
    );
    let axis_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(
        &axis_view,
        "keep Commonwealth dummy choice out of Axis view",
    );
    let axis_view: Value = serde_json::from_slice(&axis_view.stdout).unwrap();
    let axis_dummies = axis_view["own"]["opening_dummy_supply_groups"]
        .as_array()
        .expect("Axis sees only its own two pending dummy groups");
    assert_eq!(axis_dummies.len(), 2);
    assert!(axis_dummies.iter().all(|group| {
        group["owner"] == "axis"
            && group["recorded_value"].is_null()
            && group["location_options"] == json!([])
    }));
    assert_eq!(axis_view["own"]["opening_rail_terminal"]["hex_id"], "D3714");
    assert!(!axis_view.to_string().contains(dummy_id));
    assert!(!axis_view.to_string().contains("D3613"));
    assert_eq!(owner_view["start_eligible"], false);

    let blocked_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("dummy-premature-start", 4),
    );
    assert_failure_contains(
        &blocked_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let conflict_dir = temporary.path().join("dummy-conflict-at-dump");
    let conflict_init = invoke_hotseat(
        &conflict_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &conflict_init,
        "initialize competing real-supply location test",
    );
    for (version, (requirement_id, location)) in [
        ("setup.cw.supply.replaces.2.together-location", "D3613"),
        (
            "setup.cw.supply.adds.0.alexandria-distribution",
            "E3613x2.E3714x1",
        ),
        (
            "setup.cw.supply.adds.1.cairo-distribution",
            "E1730x1.E1829x2",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let accepted = invoke_hotseat(
            &conflict_dir,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &hotseat_record_arguments(
                &HotseatRequirement {
                    id: requirement_id.to_owned(),
                    side: "cw".to_owned(),
                    value: location.to_owned(),
                },
                &format!("conflict-real-{version}"),
                version as u64,
                "cw",
                location,
            ),
        );
        assert_success(
            &accepted,
            "record a real group before testing same-cell exclusion",
        );
    }
    let conflict_before = capture_tree(&conflict_dir).unwrap();
    let conflict_view = invoke_hotseat(
        &conflict_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(
        &conflict_view,
        "hide the dummy offer when regular stock occupies its cell",
    );
    let conflict_view: Value = serde_json::from_slice(&conflict_view.stdout).unwrap();
    assert_eq!(
        conflict_view["own"]["opening_dummy_supply_groups"][0]["location_options"],
        json!([])
    );
    let conflict_record = invoke_hotseat(
        &conflict_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &HotseatRequirement {
                id: dummy_id.to_owned(),
                side: "cw".to_owned(),
                value: "D3613".to_owned(),
            },
            "dummy-conflicts-with-real-stock",
            3,
            "cw",
            "D3613",
        ),
    );
    assert_failure_contains(&conflict_record, "all three real supply groups");
    assert_eq!(capture_tree(&conflict_dir).unwrap(), conflict_before);
}

#[test]
fn compiled_hotseat_records_and_reopens_a_source_derived_first_line_truck_split() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    assert_eq!(selection.scenario, "scenario:grazianis-offensive");
    assert_eq!(selection.mode, "land-only");
    let contract_bytes = fs::read(&contract_path).expect("read source-derived contract");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse contract");
    let allocations = contract["first_line_truck_splits"]["allocations"]
        .as_array()
        .expect("source-derived allocation candidates");
    assert!(allocations.len() >= 2);
    let split = &allocations[0];
    let group_id = split["group_id"].as_str().expect("fixed group ID");
    let side = split["side"].as_str().expect("allocation owner");
    let requirement_id = split["requirement_id"]
        .as_str()
        .expect("allocation requirement ID");
    let location = split["location"].as_str().expect("group location");
    let recipient_ids = split["recipients"]
        .as_array()
        .expect("two source-derived recipients")
        .iter()
        .map(|recipient| recipient["unit_id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(recipient_ids.len(), 2);
    assert_ne!(recipient_ids[0], recipient_ids[1]);
    let choices = split["choices"].as_array().expect("legal player choices");
    assert!(choices.len() >= 2);
    let total_points = split["motorisation_points"].as_u64().expect("pool points");
    assert!(choices.iter().all(|choice| {
        choice["allocations"].as_array().is_some_and(|entries| {
            entries.len() == 2
                && entries
                    .iter()
                    .map(|entry| entry["motorisation_points"].as_u64().unwrap())
                    .sum::<u64>()
                    == total_points
        })
    }));
    for recipient in split["recipients"].as_array().unwrap() {
        assert!(recipient["current_toe_points"].as_u64().unwrap() > 0);
        assert!(matches!(
            recipient["current_toe_basis"].as_str(),
            Some("oa-n-mark-equals-maximum") | Some("oa-explicit-toe-lines")
        ));
    }
    assert_eq!(contract["first_line_truck_splits"]["complete"], false);
    assert_eq!(contract["first_line_truck_splits"]["start_eligible"], false);

    let fixed_group = contract["fixed_groups"]["by_side"][side]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["id"] == group_id)
        .expect("allocation belongs to an actual source fixed group");
    assert_eq!(fixed_group["location"]["id"], location);
    let group_requirement = HotseatRequirement {
        id: group_id.to_owned(),
        side: side.to_owned(),
        value: location.to_owned(),
    };
    let split_requirement = HotseatRequirement {
        id: requirement_id.to_owned(),
        side: side.to_owned(),
        value: choices[0]["value"].as_str().unwrap().to_owned(),
    };
    let save_dir = temporary.path().join("first-line-truck-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-derived split session");
    let initial_bytes = capture_tree(&save_dir).expect("capture initialized session");

    let premature_split = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &split_requirement,
            "truck-split-before-group",
            0,
            side,
            &split_requirement.value,
        ),
    );
    assert_failure_contains(
        &premature_split,
        "record the fixed group location before its truck split",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let wrong_owner = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &split_requirement,
            "truck-split-wrong-owner",
            0,
            other_side(side),
            &split_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let wrong_location_requirement = HotseatRequirement {
        id: group_id.to_owned(),
        side: side.to_owned(),
        value: "invalid-fixed-location".to_owned(),
    };
    let wrong_location = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &wrong_location_requirement,
            "truck-group-wrong-location",
            0,
            side,
            &wrong_location_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_location, "is not allowed for setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let group_record = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(&group_requirement, "truck-group", 0, side, location),
    );
    assert_success(&group_record, "record co-located source fixed group");
    let group_bytes = capture_tree(&save_dir).expect("capture group placement");

    for (request_id, invalid_split) in [
        ("truck-split-underallocated", "split-0-0"),
        ("truck-split-overallocated", "split-999-999"),
    ] {
        let bad_split = invoke_hotseat_with_identity(
            &save_dir,
            &contract_path,
            "source-hotseat-record",
            &selection.scenario,
            &selection.mode,
            &hotseat_record_arguments(&split_requirement, request_id, 1, side, invalid_split),
        );
        assert_failure_contains(&bad_split, "is not allowed for setup requirement");
        assert_eq!(capture_tree(&save_dir).unwrap(), group_bytes);
    }

    let side_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(&side_view, "emit current compiled side snapshot");
    let view_text = String::from_utf8_lossy(&side_view.stdout);
    let pending_view: Value = serde_json::from_str(view_text.trim()).expect("parse readiness view");
    assert_eq!(
        pending_view["schema"],
        expected_hotseat_view_schema(&contract)
    );
    assert_eq!(pending_view["own"]["setup_coverage"]["complete"], false);
    assert_eq!(
        pending_view["own"]["setup_coverage"]["start_eligible"],
        false
    );
    assert_eq!(
        pending_view["own"]["setup_coverage"]["single_unit_deployment_rows"],
        contract["coverage"]["by_side"][side]["deployment_rows"]
    );
    assert_eq!(
        pending_view["own"]["setup_coverage"]["single_unit_supported_rows"],
        contract["coverage"]["by_side"][side]["supported_rows"]
    );
    assert_eq!(
        pending_view["own"]["setup_coverage"]["single_unit_uninterpreted_rows"],
        contract["coverage"]["by_side"][side]["uninterpreted_rows"]
    );
    assert_eq!(
        pending_view["own"]["setup_coverage"]["verified_fixed_groups"],
        contract["fixed_groups"]["by_side"][side]
            .as_array()
            .unwrap()
            .len()
    );
    let pending_reasons = pending_view["own"]["readiness_reasons"]
        .as_array()
        .expect("typed own-side readiness reasons");
    assert!(pending_reasons.iter().any(|reason| {
        reason["code"] == "modeled_opening_choice_pending"
            && reason["reference_id"] == requirement_id
    }));
    assert!(pending_reasons.iter().any(|reason| {
        reason["code"] == "setup_coverage_unverified" && reason["reference_id"].is_null()
    }));
    let own_reserve_ids = contract["conditional_opening_reserve_candidates"]
        .as_array()
        .expect("verified source-choice candidates")
        .iter()
        .filter(|candidate| candidate["owner"] == side)
        .map(|candidate| candidate["candidate_id"].as_str().unwrap())
        .collect::<Vec<_>>();
    for candidate_id in own_reserve_ids {
        assert!(pending_reasons.iter().any(|reason| {
            reason["code"] == "known_source_choice_unresolved"
                && reason["reference_id"] == candidate_id
        }));
    }
    validate_client_hotseat_view(root, &view_text, side);
    let command = prepare_client_hotseat_command(
        root,
        &view_text,
        side,
        requirement_id,
        &split_requirement.value,
        "truck-split-accepted",
    );
    assert_eq!(command["schema"], "cna-local-hotseat-command/v1");
    assert_eq!(command["operation"], "first-line-truck-split");
    assert_eq!(command["session"]["store_version"], 1);

    let command_path = temporary.path().join("prepared-command.json");
    let mut wrong_side_command = command.clone();
    wrong_side_command["actor"] = Value::String(other_side(side).to_owned());
    fs::write(
        &command_path,
        serde_json::to_vec(&wrong_side_command).unwrap(),
    )
    .unwrap();
    let wrong_side = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&wrong_side, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), group_bytes);

    let mut stale_command = command.clone();
    stale_command["session"]["snapshot_digest"] = Value::String("sha256:stale".to_owned());
    fs::write(&command_path, serde_json::to_vec(&stale_command).unwrap()).unwrap();
    let stale_file = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &stale_file,
        "different or stale verified session generation",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), group_bytes);

    let mut mixed_session_command = command.clone();
    mixed_session_command["session"]["mode"] = Value::String("land-air".to_owned());
    fs::write(
        &command_path,
        serde_json::to_vec(&mixed_session_command).unwrap(),
    )
    .unwrap();
    let mixed_session = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &mixed_session,
        "different or stale verified session generation",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), group_bytes);

    let mut mixed_command = command.clone();
    mixed_command["unexpected"] = Value::Bool(true);
    fs::write(&command_path, serde_json::to_vec(&mixed_command).unwrap()).unwrap();
    let mixed_file = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&mixed_file, "prepared hotseat command is invalid");
    assert_eq!(capture_tree(&save_dir).unwrap(), group_bytes);

    fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_success(&accepted, "apply the explicit client-prepared command");
    let accepted_output = String::from_utf8_lossy(&accepted.stdout);
    assert!(accepted_output.contains("accepted version=2 phase=session.setup started=false"));
    let accepted_bytes = capture_tree(&save_dir).expect("capture accepted split");
    let reopened_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(
        &reopened_view,
        "read current snapshot after applying command",
    );
    let current_view =
        validate_client_hotseat_view(root, &String::from_utf8_lossy(&reopened_view.stdout), side);
    let current_reasons = current_view["own"]["readiness_reasons"]
        .as_array()
        .expect("reopened readiness reasons");
    assert!(!current_reasons.iter().any(|reason| {
        reason["code"] == "modeled_opening_choice_pending"
            && reason["reference_id"] == requirement_id
    }));
    assert!(current_reasons.iter().any(|reason| {
        reason["code"] == "setup_coverage_unverified" && reason["reference_id"].is_null()
    }));
    for candidate_id in contract["conditional_opening_reserve_candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|candidate| candidate["owner"] == side)
        .map(|candidate| candidate["candidate_id"].as_str().unwrap())
    {
        assert!(current_reasons.iter().any(|reason| {
            reason["code"] == "known_source_choice_unresolved"
                && reason["reference_id"] == candidate_id
        }));
    }
    let mut duplicate_command = command.clone();
    duplicate_command["session"] = current_view["session_binding"].clone();
    fs::write(
        &command_path,
        serde_json::to_vec(&duplicate_command).unwrap(),
    )
    .unwrap();
    let duplicate = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(&duplicate, "request id has already been used");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let snapshot_relative = accepted_bytes
        .keys()
        .rfind(|path| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .expect("committed snapshot")
        .clone();
    let snapshot: Value = serde_json::from_slice(&accepted_bytes[&snapshot_relative]).unwrap();
    assert_eq!(
        snapshot["state"]["records"][requirement_id]["value"],
        split_requirement.value
    );
    assert_eq!(snapshot["state"]["records"][requirement_id]["actor"], side);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen the split in a separate process");
    assert_eq!(
        state_hash(&accepted_output),
        state_hash(&String::from_utf8_lossy(&reopened.stdout))
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    for viewer in [side, other_side(side)] {
        let output = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(viewer),
        );
        assert_success(&output, "read explicit side-scoped split view");
        let view_text = String::from_utf8_lossy(&output.stdout);
        let view: Value = serde_json::from_str(view_text.trim()).unwrap();
        if viewer == side {
            let shown_splits = view["own"]["first_line_truck_splits"].as_array().unwrap();
            let own_allocations = allocations
                .iter()
                .filter(|allocation| allocation["side"].as_str() == Some(side))
                .collect::<Vec<_>>();
            assert_eq!(shown_splits.len(), own_allocations.len());
            let shown = shown_splits
                .iter()
                .find(|candidate| candidate["requirement_id"].as_str() == Some(requirement_id))
                .expect("selected group's truck choice is visible to its owner");
            assert_eq!(shown["recorded_value"], split_requirement.value);
            assert_eq!(shown["choices"].as_array().unwrap().len(), choices.len());
            assert!(recipient_ids.iter().all(|id| view_text.contains(id)));
            for allocation in own_allocations
                .iter()
                .filter(|allocation| allocation["requirement_id"].as_str() != Some(requirement_id))
            {
                assert_eq!(
                    shown_splits
                        .iter()
                        .find(
                            |candidate| candidate["requirement_id"] == allocation["requirement_id"]
                        )
                        .expect("other validated group is visible to its owner")["recorded_value"],
                    Value::Null
                );
            }
            let client = validate_client_hotseat_view(root, &view_text, viewer);
            assert_eq!(client, view);
        } else {
            assert!(
                view["own"]["first_line_truck_splits"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
            assert!(recipient_ids.iter().all(|id| !view_text.contains(id)));
            assert!(!view_text.contains(requirement_id));
            for candidate in contract["conditional_opening_reserve_candidates"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|candidate| candidate["owner"] == side)
            {
                assert!(!view_text.contains(candidate["candidate_id"].as_str().unwrap()));
            }
            let opponent_keys = view["opponent_readiness"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>();
            assert_eq!(
                opponent_keys,
                BTreeSet::from(["complete", "recorded", "required"])
            );
        }
        assert_eq!(view["started"], false);
        assert_eq!(view["start_eligible"], false);
        assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    }

    let duplicate = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &split_requirement,
            "truck-split-duplicate",
            2,
            side,
            &split_requirement.value,
        ),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let stale = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &split_requirement,
            "truck-split-stale",
            1,
            side,
            &split_requirement.value,
        ),
    );
    assert_failure_contains(&stale, "expected version");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("truck-split-premature-start", 2),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let mut altered_contract: Value = serde_json::from_slice(&contract_bytes).unwrap();
    altered_contract["first_line_truck_splits"]["allocations"][0]["recipients"][0]["current_toe_points"] =
        Value::from(999999u64);
    fs::write(
        &contract_path,
        serde_json::to_vec_pretty(&altered_contract).unwrap(),
    )
    .unwrap();
    let rejected = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-open",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_failure_contains(&rejected, "source-bound hotseat verification failed");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
}

#[test]
fn compiled_hotseat_keeps_two_source_derived_truck_splits_bound_to_their_groups() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("two-truck-groups-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract_bytes = fs::read(&contract_path).expect("read source-derived contract");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse contract");
    let allocations = contract["first_line_truck_splits"]["allocations"]
        .as_array()
        .expect("source-derived allocation candidates");
    let pair = allocations.iter().enumerate().find_map(|(index, first)| {
        allocations.iter().skip(index + 1).find_map(|second| {
            if first["side"] != second["side"] {
                return None;
            }
            let cross_group_value = first["choices"]
                .as_array()?
                .iter()
                .filter_map(|choice| choice["value"].as_str())
                .find(|value| {
                    !second["choices"].as_array().is_some_and(|choices| {
                        choices
                            .iter()
                            .any(|choice| choice["value"].as_str() == Some(value))
                    })
                })?;
            Some((first, second, cross_group_value))
        })
    });
    let (first, second, cross_group_value) =
        pair.expect("two same-side source groups have non-crossing split options");
    let side = first["side"].as_str().expect("first allocation owner");
    assert_eq!(second["side"].as_str(), Some(side));
    assert_ne!(first["group_id"], second["group_id"]);

    let requirement = |allocation: &Value| HotseatRequirement {
        id: allocation["requirement_id"]
            .as_str()
            .expect("source-derived requirement ID")
            .to_owned(),
        side: allocation["side"]
            .as_str()
            .expect("source-derived owner")
            .to_owned(),
        value: allocation["choices"][0]["value"]
            .as_str()
            .expect("source-derived choice")
            .to_owned(),
    };
    let split_one = requirement(first);
    let split_two = requirement(second);
    let group_requirement = |allocation: &Value| HotseatRequirement {
        id: allocation["group_id"].as_str().unwrap().to_owned(),
        side: allocation["side"].as_str().unwrap().to_owned(),
        value: allocation["location"].as_str().unwrap().to_owned(),
    };
    let group_one = group_requirement(first);
    let group_two = group_requirement(second);
    let save_dir = temporary.path().join("two-truck-groups-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize two-group truck session");

    for (requirement, request_id, value, version) in [
        (
            &group_one,
            "two-group-place-first",
            group_one.value.as_str(),
            0,
        ),
        (
            &split_one,
            "two-group-split-first",
            split_one.value.as_str(),
            1,
        ),
        (
            &group_two,
            "two-group-place-second",
            group_two.value.as_str(),
            2,
        ),
    ] {
        let accepted = invoke_hotseat_with_identity(
            &save_dir,
            &contract_path,
            "source-hotseat-record",
            &selection.scenario,
            &selection.mode,
            &hotseat_record_arguments(requirement, request_id, version, side, value),
        );
        assert_success(&accepted, "record source-derived group choice");
    }
    let after_second_group = capture_tree(&save_dir).expect("capture both group placements");

    let cross_group = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &split_two,
            "two-group-crossed-split",
            3,
            side,
            cross_group_value,
        ),
    );
    assert_failure_contains(&cross_group, "is not allowed for setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), after_second_group);

    let accepted = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &split_two,
            "two-group-split-second",
            3,
            side,
            &split_two.value,
        ),
    );
    assert_success(&accepted, "record second group truck choice");
    let accepted_bytes = capture_tree(&save_dir).expect("capture both truck splits");
    let accepted_output = String::from_utf8_lossy(&accepted.stdout);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen both group allocations in a new process");
    assert_eq!(
        state_hash(&accepted_output),
        state_hash(&String::from_utf8_lossy(&reopened.stdout))
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let own_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(&own_view_output, "read owning-side split view");
    let own_view_text = String::from_utf8_lossy(&own_view_output.stdout);
    let own_view = validate_client_hotseat_view(root, &own_view_text, side);
    let visible_splits = own_view["own"]["first_line_truck_splits"]
        .as_array()
        .expect("owner-scoped choices");
    assert_eq!(
        visible_splits.len(),
        allocations
            .iter()
            .filter(|allocation| allocation["side"].as_str() == Some(side))
            .count()
    );
    for (allocation, split) in [(first, &split_one), (second, &split_two)] {
        let requirement_id = allocation["requirement_id"].as_str().unwrap();
        let recorded = visible_splits
            .iter()
            .find(|item| item["requirement_id"].as_str() == Some(requirement_id))
            .expect("each saved split remains bound to its own group");
        assert_eq!(recorded["recorded_value"], split.value);
        assert_eq!(recorded["group_id"], allocation["group_id"]);
        assert_eq!(recorded["location"], allocation["location"]);
    }
    assert_eq!(own_view["started"], false);
    assert_eq!(own_view["start_eligible"], false);

    let opponent_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(other_side(side)),
    );
    assert_success(&opponent_output, "read opposing-side redacted view");
    let opponent_text = String::from_utf8_lossy(&opponent_output.stdout);
    for allocation in [first, second] {
        assert!(!opponent_text.contains(allocation["requirement_id"].as_str().unwrap()));
        for recipient in allocation["recipients"].as_array().unwrap() {
            assert!(!opponent_text.contains(recipient["unit_id"].as_str().unwrap()));
        }
    }
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let snapshot_path = accepted_bytes
        .keys()
        .rfind(|path| path.file_name().is_some_and(|name| name == "snapshot.json"))
        .expect("committed snapshot")
        .clone();
    let snapshot: Value = serde_json::from_slice(&accepted_bytes[&snapshot_path]).unwrap();
    for (allocation, split) in [(first, &split_one), (second, &split_two)] {
        let requirement_id = allocation["requirement_id"].as_str().unwrap();
        assert_eq!(
            snapshot["state"]["records"][requirement_id]["value"],
            split.value
        );
        assert_eq!(snapshot["state"]["records"][requirement_id]["actor"], side);
    }
}

#[test]
fn compiled_hotseat_batches_same_side_source_ordered_truck_splits_atomically() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("batched-truck-groups-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    let contract: Value = serde_json::from_slice(
        &fs::read(&contract_path).expect("read source-derived batch contract"),
    )
    .expect("parse source-derived batch contract");
    let allocations = contract["first_line_truck_splits"]["allocations"]
        .as_array()
        .expect("source-derived allocation candidates");
    let side = allocations[0]["side"].as_str().expect("allocation owner");
    let side_allocations = allocations
        .iter()
        .filter(|allocation| allocation["side"].as_str() == Some(side))
        .collect::<Vec<_>>();
    assert!(side_allocations.len() >= 2);
    assert_eq!(
        side_allocations.len(),
        allocations.len(),
        "all currently authored first-line splits in this source are offered to the same side"
    );
    assert_eq!(
        side_allocations
            .iter()
            .map(|allocation| allocation["group_id"].as_str().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        side_allocations.len(),
        "each split belongs to a distinct source group"
    );

    let save_dir = temporary.path().join("batched-truck-groups-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-derived batch session");
    let first_group = side_allocations[0];
    let first_group_choice = HotseatRequirement {
        id: first_group["group_id"].as_str().unwrap().to_owned(),
        side: side.to_owned(),
        value: first_group["location"].as_str().unwrap().to_owned(),
    };
    let first_placement = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &first_group_choice,
            "batch-place-first-group",
            0,
            side,
            &first_group_choice.value,
        ),
    );
    assert_success(
        &first_placement,
        "record first source-derived group placement",
    );

    let pending_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(&pending_view_output, "read current owner-side batch offers");
    let pending_view: Value = serde_json::from_slice(&pending_view_output.stdout)
        .expect("parse current compiled owner-side view");
    let pending_splits = pending_view["own"]["first_line_truck_splits"]
        .as_array()
        .expect("current same-side split offers");
    assert_eq!(pending_splits.len(), side_allocations.len());
    for (view_split, allocation) in pending_splits.iter().zip(&side_allocations) {
        assert_eq!(view_split["requirement_id"], allocation["requirement_id"]);
        assert_eq!(view_split["recorded_value"], Value::Null);
    }
    assert_eq!(pending_view["session_binding"]["store_version"], 1);

    let make_batch = |view: &Value, request_id: &str| {
        json!({
            "schema": "cna-local-hotseat-command/v2",
            "operation": "first-line-truck-splits",
            "session": view["session_binding"].clone(),
            "actor": side,
            "request_id": request_id,
            "splits": side_allocations.iter().map(|allocation| json!({
                "requirement_id": allocation["requirement_id"].as_str().unwrap(),
                "value": allocation["choices"][0]["value"].as_str().unwrap(),
            })).collect::<Vec<_>>(),
        })
    };
    let command_path = temporary.path().join("batched-truck-command.json");
    let command = make_batch(&pending_view, "two-source-splits-one-transaction");
    fs::write(&command_path, serde_json::to_vec(&command).unwrap()).unwrap();

    // The second event is source-valid but must fail until its own group is placed.
    // The transaction boundary must leave the first split unrecorded as well.
    let before_rejected_batch = capture_tree(&save_dir).expect("capture pre-batch save");
    let rejected_batch = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &rejected_batch,
        "record the fixed group location before its truck split",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), before_rejected_batch);

    let second_group = side_allocations[1];
    let second_group_choice = HotseatRequirement {
        id: second_group["group_id"].as_str().unwrap().to_owned(),
        side: side.to_owned(),
        value: second_group["location"].as_str().unwrap().to_owned(),
    };
    let second_placement = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &second_group_choice,
            "batch-place-second-group",
            1,
            side,
            &second_group_choice.value,
        ),
    );
    assert_success(
        &second_placement,
        "record second source-derived group placement",
    );
    let ready_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(&ready_view_output, "refresh same-side batch offers");
    let ready_view: Value = serde_json::from_slice(&ready_view_output.stdout)
        .expect("parse refreshed compiled owner-side view");
    assert_eq!(ready_view["session_binding"]["store_version"], 2);
    fs::write(
        &command_path,
        serde_json::to_vec(&make_batch(
            &ready_view,
            "two-source-splits-one-transaction",
        ))
        .unwrap(),
    )
    .unwrap();
    let before_batch = capture_tree(&save_dir).expect("capture save before atomic batch");
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_success(
        &accepted,
        "apply all current source-ordered splits as one batch",
    );
    let accepted_output = String::from_utf8_lossy(&accepted.stdout);
    assert!(
        accepted_output.contains("accepted version=3 phase=session.setup started=false"),
        "one batch transaction advances the save generation once while recording multiple events"
    );
    let accepted_bytes = capture_tree(&save_dir).expect("capture committed batch save");
    assert_ne!(accepted_bytes, before_batch);

    let stale_batch = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_failure_contains(
        &stale_batch,
        "different or stale verified session generation",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen atomic batch in a separate process");
    assert_eq!(
        state_hash(&accepted_output),
        state_hash(&String::from_utf8_lossy(&reopened.stdout))
    );
    let owner_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(&owner_view_output, "verify reopened batch in owner view");
    let owner_view: Value = serde_json::from_slice(&owner_view_output.stdout).unwrap();
    for (view_split, allocation) in owner_view["own"]["first_line_truck_splits"]
        .as_array()
        .unwrap()
        .iter()
        .zip(&side_allocations)
    {
        assert_eq!(view_split["requirement_id"], allocation["requirement_id"]);
        assert_eq!(
            view_split["recorded_value"],
            allocation["choices"][0]["value"]
        );
    }
    assert_eq!(owner_view["started"], false);
    assert_eq!(owner_view["start_eligible"], false);

    let opponent_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(other_side(side)),
    );
    assert_success(
        &opponent_view,
        "read redacted opposite-side view after batch",
    );
    let opponent_text = String::from_utf8_lossy(&opponent_view.stdout);
    for allocation in &side_allocations {
        assert!(!opponent_text.contains(allocation["requirement_id"].as_str().unwrap()));
        for recipient in allocation["recipients"].as_array().unwrap() {
            assert!(!opponent_text.contains(recipient["unit_id"].as_str().unwrap()));
        }
    }

    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &[
            "--request-id".to_owned(),
            "batch-start-stays-locked".to_owned(),
            "--expected-version".to_owned(),
            "3".to_owned(),
        ],
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
}

#[test]
fn compiled_hotseat_accepts_one_inherited_fixed_opening_row_and_reopens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("inherited-hotseat.json");
    let (selection, inherited_requirement_id) =
        produce_first_public_inherited_hotseat(root, &contract_path);
    let target = selection
        .requirements
        .iter()
        .find(|requirement| requirement.id == inherited_requirement_id)
        .expect("source-derived inherited requirement is in the contract");
    let mut contract: Value = serde_json::from_slice(
        &fs::read(&contract_path).expect("read inherited source-bound contract"),
    )
    .expect("parse inherited hotseat contract");
    let target_coverage = &contract["side_inputs"][&target.side]["coverage"];
    assert_eq!(target_coverage["kind"], "inherited-fixed-single-unit-rows");
    assert!(
        target_coverage["inherited_block"]["scenario_id"]
            .as_str()
            .is_some_and(|ancestor| ancestor != selection.scenario)
    );
    assert_eq!(contract["coverage"]["complete"], false);
    assert_eq!(contract["coverage"]["start_eligible"], false);

    let save_dir = temporary.path().join("inherited-hotseat-save");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &initialized,
        "initialize inherited source-bound hotseat save",
    );
    assert!(
        String::from_utf8_lossy(&initialized.stdout)
            .contains("side_coverage=axis=inherited-fixed-single-unit-rows,cw=inherited-fixed-single-unit-rows"),
        "the compiled status must identify inherited coverage accurately"
    );
    let initial_state = capture_tree(&save_dir).expect("capture initialized inherited save");

    let wrong_owner = other_side(&target.side);
    let invalid_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            target,
            "inherited-wrong-owner",
            0,
            wrong_owner,
            &target.value,
        ),
    );
    assert_failure_contains(&invalid_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after inherited wrong owner"),
        initial_state,
        "wrong-side inherited placement must not publish a generation"
    );

    let valid_contract_bytes = fs::read(&contract_path).expect("read original contract bytes");
    contract["side_inputs"][&target.side]["coverage"]["inherited_block"]["sha256"] =
        Value::String("0".repeat(64));
    let mut unsigned = contract.clone();
    unsigned
        .as_object_mut()
        .expect("hotseat contract object")
        .remove("contract_sha256");
    let altered_digest = canonical_state_hash(&unsigned).expect("rehash altered parent binding");
    contract["contract_sha256"] = Value::String(
        altered_digest
            .strip_prefix("sha256:")
            .expect("canonical state hash prefix")
            .to_owned(),
    );
    fs::write(
        &contract_path,
        serde_json::to_vec(&contract).expect("serialize altered source binding"),
    )
    .expect("write altered source binding");
    let changed_source = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(&changed_source, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after altered ancestor digest"),
        initial_state,
        "changed inherited source hash must not alter the save"
    );
    fs::write(&contract_path, valid_contract_bytes).expect("restore verified contract");

    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            target,
            "record-inherited-fixed-placement",
            0,
            &target.side,
            &target.value,
        ),
    );
    assert_success(&accepted, "record one inherited fixed placement");
    let accepted_output = String::from_utf8_lossy(&accepted.stdout);
    assert!(accepted_output.contains("started=false"));
    assert!(accepted_output.contains("start_eligible=false"));
    let accepted_state = capture_tree(&save_dir).expect("capture inherited accepted save");

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen inherited save in a separate process");
    let reopened_output = String::from_utf8_lossy(&reopened.stdout);
    assert_eq!(
        state_hash(&accepted_output),
        state_hash(&reopened_output),
        "reopen must reproduce the inherited placement state"
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after inherited reopen"),
        accepted_state,
        "read-only inherited reopen must not alter saved bytes"
    );

    let before_start = capture_tree(&save_dir).expect("capture before partial Start attempt");
    let start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("inherited-premature-start", 1),
    );
    assert_failure_contains(
        &start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after blocked Start"),
        before_start,
        "partial inherited setup must remain unchanged after Start rejection"
    );
}

#[test]
fn compiled_hotseat_records_fixed_group_as_one_durable_requirement() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_dir = temporary.path().join("contracts");
    fs::create_dir(&contract_dir).expect("create private test contract directory");
    let selection = produce_first_public_hotseat_group(root, &contract_dir);
    let group = &selection.group;
    let contract_path = &selection.contract_path;
    assert!(group.unit_ids.len() >= 2);
    let contract_bytes = fs::read(contract_path).expect("read source-bound group contract");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse group contract");
    let source_group = contract["fixed_groups"]["by_side"][group.side.as_str()]
        .as_array()
        .expect("side group list")
        .iter()
        .find(|item| item["id"].as_str() == Some(group.id.as_str()))
        .expect("contract contains selected group");
    assert_eq!(
        source_group["unit_ids"],
        Value::Array(group.unit_ids.iter().cloned().map(Value::String).collect())
    );
    assert_eq!(contract["fixed_groups"]["complete"].as_bool(), Some(false));
    assert_eq!(
        contract["fixed_groups"]["start_eligible"].as_bool(),
        Some(false)
    );
    let total_requirement_count = ["axis", "cw"]
        .iter()
        .map(|side| {
            contract["side_inputs"][*side]["requirements"]
                .as_array()
                .expect("side requirement list")
                .len()
        })
        .sum::<usize>()
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract["fixed_groups"]["by_side"][*side]
                    .as_array()
                    .expect("side group list")
                    .len()
            })
            .sum::<usize>()
        + contract["first_line_truck_splits"]["allocations"]
            .as_array()
            .expect("first-line split requirements")
            .len()
        + contract["player_supply_groups"]["groups"]
            .as_array()
            .expect("player supply group requirements")
            .len()
        + contract["opening_dummy_supply_groups"]["groups"]
            .as_array()
            .expect("opening dummy-supply requirements")
            .len()
        + contract["axis_free_placements"]["requirements"]
            .as_array()
            .map_or(0, Vec::len)
        + contract["cw_free_placements"]["requirements"]
            .as_array()
            .map_or(0, Vec::len)
        + usize::from(contract.get("saharan_opening_placement").is_some())
        + contract["cairo_opening_placements"]["groups"]
            .as_array()
            .map_or(0, Vec::len)
        + if contract.get("alexandria_opening_placements").is_some() {
            2
        } else {
            0
        }
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract["supplemental_fixed_rosters"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();

    let total_requirement_count = total_requirement_count
        + contract["opening_motorisation"]["by_side"]["cw"]
            .as_array()
            .map_or(0, Vec::len);
    let total_requirement_count = total_requirement_count
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract["opening_motorisation_distributions"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let total_requirement_count = total_requirement_count
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract["remaining_motorisation_distributions"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let total_requirement_count = total_requirement_count
        + ["axis", "cw"]
            .iter()
            .map(|side| {
                contract["unattached_motorisation_pools"]["by_side"][*side]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .sum::<usize>();
    let total_requirement_count = total_requirement_count
        + if contract.get("opening_completion").is_some() {
            4
        } else {
            0
        };
    let total_requirement_count = total_requirement_count
        + if contract.get("opening_organisation").is_some() {
            2
        } else {
            0
        };
    let total_requirement_count =
        total_requirement_count + usize::from(contract.get("opening_fleet").is_some());
    let save_dir = temporary.path().join("fixed-group-session");
    let initialized = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-init",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_success(&initialized, "initialize fixed-group session");
    assert_hotseat_output_redacted(&String::from_utf8_lossy(&initialized.stdout), &contract);
    let initial_bytes = capture_tree(&save_dir).expect("capture initialized group session");

    let group_requirement = HotseatRequirement {
        id: group.id.clone(),
        side: group.side.clone(),
        value: group.value.clone(),
    };
    let wrong_owner = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &group_requirement,
            "fixed-group-wrong-owner",
            0,
            other_side(&group.side),
            &group.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong group owner"),
        initial_bytes
    );

    let wrong_location = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &group_requirement,
            "fixed-group-wrong-location",
            0,
            &group.side,
            "Z9999",
        ),
    );
    assert_failure_contains(&wrong_location, "is not allowed for setup requirement");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after wrong group location"),
        initial_bytes
    );

    let accepted = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &group_requirement,
            "fixed-group-record",
            0,
            &group.side,
            &group.value,
        ),
    );
    assert_success(&accepted, "record complete fixed group at its declared hex");
    let accepted_output = String::from_utf8_lossy(&accepted.stdout);
    assert_hotseat_output_redacted(&accepted_output, &contract);
    assert!(accepted_output.contains("accepted version=1 phase=session.setup started=false"));
    assert!(accepted_output.contains(&format!("missing_count={}", total_requirement_count - 1)));
    let accepted_bytes = capture_tree(&save_dir).expect("capture fixed-group record");

    let mut mismatched_map_contract: Value =
        serde_json::from_slice(&contract_bytes).expect("parse source map contract");
    let side_groups = mismatched_map_contract["fixed_groups"]["by_side"][group.side.as_str()]
        .as_array_mut()
        .expect("mutable source group list");
    let saved_group = side_groups
        .iter_mut()
        .find(|candidate| candidate["id"].as_str() == Some(group.id.as_str()))
        .expect("source group exists");
    saved_group["location"]["id"] = Value::String("Z9999".to_owned());
    fs::write(
        contract_path,
        serde_json::to_vec_pretty(&mismatched_map_contract)
            .expect("encode mismatched map contract"),
    )
    .expect("write mismatched map contract for rejection check");
    let mismatched_map = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-open",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_failure_contains(&mismatched_map, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after map mismatch rejection"),
        accepted_bytes,
        "a map/contract mismatch must not change the saved session"
    );
    fs::write(contract_path, &contract_bytes).expect("restore source map contract");

    let reopened = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-open",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_success(&reopened, "reopen fixed-group session in a fresh process");
    let reopened_output = String::from_utf8_lossy(&reopened.stdout);
    assert_hotseat_output_redacted(&reopened_output, &contract);
    assert_eq!(state_hash(&accepted_output), state_hash(&reopened_output));
    assert_eq!(
        capture_tree(&save_dir).expect("capture after fixed-group reopen"),
        accepted_bytes
    );

    let duplicate = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &group_requirement,
            "fixed-group-duplicate",
            1,
            &group.side,
            &group.value,
        ),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after duplicate group record"),
        accepted_bytes
    );

    let other_scenario = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-open",
        &selection.other_scenario,
        &selection.mode,
        &[],
    );
    assert_failure_contains(&other_scenario, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after changed scenario rejection"),
        accepted_bytes
    );

    let premature_start = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-start",
        &selection.scenario,
        &selection.mode,
        &start_arguments("fixed-group-premature-start", 1),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after fixed-group Start rejection"),
        accepted_bytes
    );

    let mut edited = contract;
    edited["fixed_groups"]["by_side"][group.side.as_str()][0]["unit_ids"] =
        Value::Array(vec![Value::String(group.unit_ids[0].clone())]);
    fs::write(
        contract_path,
        serde_json::to_vec_pretty(&edited).expect("encode modified group contract"),
    )
    .expect("write modified group contract");
    let changed_members = invoke_hotseat_with_identity(
        &save_dir,
        contract_path,
        "source-hotseat-open",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_failure_contains(&changed_members, "source-bound hotseat verification failed");
    assert_eq!(
        capture_tree(&save_dir).expect("capture after group membership tamper"),
        accepted_bytes
    );
    fs::write(contract_path, contract_bytes).expect("restore verified group contract");
}

#[test]
fn compiled_hotseat_records_and_reopens_matruh_garrison_relationship_group() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    assert_eq!(selection.mode, "land-only");
    let original_contract_bytes = fs::read(&contract_path).expect("read produced contract");
    let contract: Value =
        serde_json::from_slice(&original_contract_bytes).expect("parse produced contract");
    assert_eq!(contract["fixed_groups"]["schema_version"], 2);
    assert_eq!(contract["fixed_groups"]["complete"], false);
    assert_eq!(contract["fixed_groups"]["start_eligible"], false);
    let group = contract["fixed_groups"]["by_side"]["cw"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["source_pointer"] == "/sides/cw/deployments/7")
        .expect("source-pinned Matruh garrison group");
    let expected_members = [
        "unit:cw:selby-force-the-matruh-garrison",
        "unit:cw:1-essex",
        "unit:cw:1-dur-lt",
        "unit:cw:1-sostff",
        "unit:cw:1-buffs",
        "unit:cw:1-hamp",
    ];
    assert_eq!(group["unit_ids"], json!(expected_members));
    assert_eq!(group["location"], json!({"kind":"fixed-hex", "id":"D3714"}));
    assert_eq!(group["attachments"], json!([]));
    let relations = group["opening_relationships"]
        .as_array()
        .expect("all five scenario relationships are represented");
    assert_eq!(relations.len(), 5);
    assert_eq!(relations[0]["scenario_relation"], "attached");
    assert_eq!(relations[3]["scenario_relation"], "assigned");
    assert_eq!(relations[0]["active_parent"], expected_members[0]);
    assert_eq!(
        relations[0]["oa_assigned_parent"],
        "unit:cw:23rd-infantry-bde-hq"
    );
    assert_eq!(relations[2]["oa_assigned_parent"], Value::Null);
    assert_eq!(
        group["starting_attachment_rule"]["reference"],
        "CNA1979:4.25"
    );

    let save_dir = temporary.path().join("matruh-garrison-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound garrison group");
    let initial_bytes = capture_tree(&save_dir).expect("capture initialized save");
    let requirement = HotseatRequirement {
        id: group["id"].as_str().unwrap().to_owned(),
        side: "cw".to_owned(),
        value: "D3714".to_owned(),
    };
    let wrong_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "matruh-wrong-owner", 0, "axis", "D3714"),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
    let wrong_location = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "matruh-wrong-location", 0, "cw", "D3715"),
    );
    assert_failure_contains(&wrong_location, "is not allowed for setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "matruh-group-confirmed", 0, "cw", "D3714"),
    );
    assert_success(&accepted, "confirm the entire source-bound garrison group");
    let accepted_bytes = capture_tree(&save_dir).expect("capture group confirmation");

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen garrison group in a separate process");
    assert_eq!(
        state_hash(&String::from_utf8_lossy(&accepted.stdout)),
        state_hash(&String::from_utf8_lossy(&reopened.stdout))
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let owner_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(
        &owner_view,
        "show Commonwealth's source-bound garrison group",
    );
    let owner_view: Value = serde_json::from_slice(&owner_view.stdout).unwrap();
    assert_eq!(
        owner_view["schema"],
        expected_hotseat_view_schema(&contract)
    );
    let visible_group = owner_view["own"]["fixed_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|candidate| candidate["id"] == requirement.id)
        .expect("owning side sees the whole confirmed group");
    assert_eq!(visible_group["unit_ids"], json!(expected_members));
    assert_eq!(
        visible_group["opening_relationships"],
        group["opening_relationships"]
    );
    assert_eq!(
        visible_group["starting_attachment_rule"]["reference"],
        "CNA1979:4.25"
    );
    assert!(
        owner_view["own"]["initial_units"]
            .as_array()
            .unwrap()
            .iter()
            .all(|unit| unit["unit_id"] != expected_members[0])
    );
    let client_view = validate_client_hotseat_view(root, &owner_view.to_string(), "cw");
    assert_eq!(
        client_view["schema"],
        expected_hotseat_view_schema(&contract)
    );

    let opponent_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&opponent_view, "show redacted Axis view");
    let opponent_text = String::from_utf8_lossy(&opponent_view.stdout);
    for private_value in expected_members {
        assert!(!opponent_text.contains(private_value));
    }

    let duplicate = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(&requirement, "matruh-group-duplicate", 1, "cw", "D3714"),
    );
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("matruh-premature-start", 1),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let mut tampered: Value = serde_json::from_slice(&original_contract_bytes).unwrap();
    tampered["fixed_groups"]["by_side"]["cw"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|candidate| candidate["source_pointer"] == "/sides/cw/deployments/7")
        .unwrap()["opening_relationships"][3]["scenario_relation"] =
        Value::String("attached".to_owned());
    refresh_hotseat_contract_digest(&mut tampered);
    fs::write(
        &contract_path,
        serde_json::to_vec_pretty(&tampered).unwrap(),
    )
    .unwrap();
    let rejected_tamper = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(&rejected_tamper, "source-bound hotseat verification failed");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    fs::write(&contract_path, &original_contract_bytes).unwrap();

    let mut legacy_v10: Value = serde_json::from_slice(&original_contract_bytes).unwrap();
    remove_tripolitania_box_extension(&mut legacy_v10);
    legacy_v10["fixed_groups"]["by_side"]["cw"]
        .as_array_mut()
        .unwrap()
        .retain(|candidate| candidate["source_pointer"] != "/sides/cw/deployments/7");
    legacy_v10["fixed_groups"]["by_side"]["axis"]
        .as_array_mut()
        .unwrap()
        .retain(|candidate| {
            ![
                "/sides/axis/deployments/3",
                "/sides/axis/deployments/5",
                "/sides/axis/deployments/6",
            ]
            .contains(&candidate["source_pointer"].as_str().unwrap_or_default())
        });
    legacy_v10["fixed_groups"]
        .as_object_mut()
        .unwrap()
        .remove("schema_version");
    refresh_hotseat_contract_digest(&mut legacy_v10);
    let legacy_contract_path = temporary.path().join("legacy-v10-contract.json");
    fs::write(
        &legacy_contract_path,
        serde_json::to_vec(&legacy_v10).unwrap(),
    )
    .unwrap();
    let legacy_save = temporary.path().join("legacy-v10-session");
    let legacy_init = invoke_hotseat(
        &legacy_save,
        &legacy_contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&legacy_init, "initialize an exact prior v10 contract");
    let legacy_bytes = capture_tree(&legacy_save).unwrap();
    let legacy_open = invoke_hotseat(
        &legacy_save,
        &legacy_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&legacy_open, "reopen exact prior v10 contract read-only");
    assert_eq!(capture_tree(&legacy_save).unwrap(), legacy_bytes);
    let legacy_view = invoke_hotseat(
        &legacy_save,
        &legacy_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(
        &legacy_view,
        "view prior v10 contract without new garrison group",
    );
    let legacy_view: Value = serde_json::from_slice(&legacy_view.stdout).unwrap();
    assert_eq!(legacy_view["schema"], "cna-local-hotseat-view/v12");
    assert!(
        legacy_view["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .all(|candidate| candidate["id"] != requirement.id)
    );
}

#[test]
fn compiled_hotseat_confirms_fixed_unit_and_groups_from_both_sides_in_the_browser_command_shape() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    assert_eq!(selection.mode, "land-only");
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let axis_group = contract["fixed_groups"]["by_side"]["axis"]
        .as_array()
        .expect("Axis fixed groups")
        .iter()
        .find(|group| {
            group["attachments"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
                || group["opening_relationships"]
                    .as_array()
                    .is_some_and(|items| !items.is_empty())
        })
        .expect("one source-verified Axis group with an opening attachment relation");
    let axis_group_id = axis_group["id"].as_str().unwrap().to_owned();
    let axis_location = axis_group["location"]["id"].as_str().unwrap().to_owned();
    let axis_members = axis_group["unit_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|unit| unit.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert!(axis_members.len() >= 2);
    let cw_group = contract["fixed_groups"]["by_side"]["cw"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["source_pointer"] == "/sides/cw/deployments/7")
        .expect("source-verified Commonwealth Matruh garrison");
    let cw_group_id = cw_group["id"].as_str().unwrap().to_owned();
    let cw_location = cw_group["location"]["id"].as_str().unwrap().to_owned();
    let cw_members = cw_group["unit_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|unit| unit.as_str().unwrap().to_owned())
        .collect::<Vec<_>>();

    let save_dir = temporary.path().join("fixed-opening-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize a real source-bound two-side save");
    let initial_bytes = capture_tree(&save_dir).unwrap();
    let command_path = temporary.path().join("fixed-opening-command.json");
    let view = |side: &str| {
        let output = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "read the explicit owner-side compiled view");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let apply = |command: &Value| {
        fs::write(&command_path, serde_json::to_vec(command).unwrap()).unwrap();
        invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-apply-command",
            &[
                "--command-file".to_owned(),
                command_path.display().to_string(),
            ],
        )
    };
    let mut axis_view = view("axis");
    assert_eq!(axis_view["schema"], "cna-local-hotseat-view/v37");
    let axis_command = json!({
        "schema": "cna-local-hotseat-command/v4",
        "operation": "fixed-opening-group-confirmation",
        "session": axis_view["session_binding"].clone(),
        "actor": "axis",
        "requirement_id": axis_group_id,
        "request_id": "compiled-browser-shaped-axis-group",
        "location": axis_location,
        "unit_ids": axis_members,
    });
    for (request, mutate, expected_error) in [
        (
            "partial-group",
            0_u8,
            "does not match an exact verified unit or whole group",
        ),
        (
            "wrong-side",
            1_u8,
            "does not match an exact verified unit or whole group",
        ),
        (
            "stale-binding",
            2_u8,
            "different or stale verified session generation",
        ),
        ("unknown-command-field", 3_u8, "unknown field"),
    ] {
        let mut candidate = axis_command.clone();
        candidate["request_id"] = json!(request);
        match mutate {
            0 => {
                candidate["unit_ids"].as_array_mut().unwrap().pop();
            }
            1 => candidate["actor"] = json!("cw"),
            2 => candidate["session"]["snapshot_digest"] = json!("sha256:stale"),
            _ => candidate["unrecognized"] = json!(true),
        }
        let rejected = apply(&candidate);
        assert_failure_contains(&rejected, expected_error);
        assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);
    }

    let axis_applied = apply(&axis_command);
    assert_success(
        &axis_applied,
        "apply a whole source-verified Axis fixed group",
    );
    let axis_saved_bytes = capture_tree(&save_dir).unwrap();
    axis_view = view("axis");
    assert_eq!(
        axis_view["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == axis_group_id)
            .unwrap()["recorded_value"],
        json!(axis_location)
    );
    assert_eq!(
        axis_view["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == axis_group_id)
            .unwrap()["unit_ids"],
        json!(axis_members)
    );
    let fresh_open = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &fresh_open,
        "reopen Axis group from a separate compiled process",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), axis_saved_bytes);

    let cw_view_before = view("cw");
    assert_eq!(cw_view_before["schema"], "cna-local-hotseat-view/v37");
    let mut cw_command = json!({
        "schema": "cna-local-hotseat-command/v4",
        "operation": "fixed-opening-group-confirmation",
        "session": cw_view_before["session_binding"].clone(),
        "actor": "cw",
        "requirement_id": cw_group_id,
        "request_id": "compiled-browser-shaped-cw-garrison",
        "location": cw_location,
        "unit_ids": cw_members,
    });
    let before_cw_bytes = capture_tree(&save_dir).unwrap();
    cw_command["unit_ids"].as_array_mut().unwrap().pop();
    let partial_cw = apply(&cw_command);
    assert_failure_contains(
        &partial_cw,
        "does not match an exact verified unit or whole group",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), before_cw_bytes);
    cw_command["unit_ids"] = json!(cw_members);
    let cw_applied = apply(&cw_command);
    assert_success(
        &cw_applied,
        "apply the complete source-verified Matruh group",
    );
    let both_saved_bytes = capture_tree(&save_dir).unwrap();
    let cw_view = view("cw");
    assert_eq!(
        cw_view["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == cw_group_id)
            .unwrap()["recorded_value"],
        json!(cw_location)
    );
    let axis_opponent_view = view("axis");
    let axis_opponent_text = axis_opponent_view.to_string();
    for member in &cw_members {
        assert!(
            !axis_opponent_text.contains(member),
            "opponent view leaked {member}"
        );
    }
    let duplicate_cw = json!({
        "schema": "cna-local-hotseat-command/v4",
        "operation": "fixed-opening-group-confirmation",
        "session": cw_view["session_binding"].clone(),
        "actor": "cw",
        "requirement_id": cw_group_id,
        "request_id": "compiled-browser-shaped-cw-duplicate",
        "location": cw_location,
        "unit_ids": cw_members,
    });
    let duplicate = apply(&duplicate_cw);
    assert_failure_contains(&duplicate, "already has a record");
    assert_eq!(capture_tree(&save_dir).unwrap(), both_saved_bytes);

    let latest_axis = view("axis");
    let single = latest_axis["own"]["fixed_units"]
        .as_array()
        .expect("v14 fixed single-unit rows")
        .iter()
        .find(|unit| unit["recorded_value"].is_null())
        .expect("one source-verified direct fixed unit remains pending");
    let single_requirement = single["requirement_id"].as_str().unwrap();
    let single_unit = single["unit_id"].as_str().unwrap();
    let single_location = single["location"].as_str().unwrap();
    let mut single_command = json!({
        "schema": "cna-local-hotseat-command/v5",
        "operation": "fixed-opening-unit-confirmation",
        "session": latest_axis["session_binding"].clone(),
        "actor": "axis",
        "requirement_id": single_requirement,
        "request_id": "compiled-browser-shaped-single-unit",
        "location_kind": single["location_kind"].as_str().unwrap_or("fixed-hex"),
        "location": single_location,
        "unit_ids": [single_unit],
    });
    let before_single_bytes = capture_tree(&save_dir).unwrap();
    single_command["unit_ids"][0] = json!("unit:axis:forged");
    let forged_single = apply(&single_command);
    assert_failure_contains(
        &forged_single,
        "does not match an exact verified unit or whole group",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), before_single_bytes);
    single_command["unit_ids"][0] = json!(single_unit);
    single_command["request_id"] = json!("compiled-browser-shaped-single-unit-valid");
    let single_applied = apply(&single_command);
    assert_success(
        &single_applied,
        "apply one source-verified direct fixed unit",
    );
    let after_single = view("axis");
    let tripolitania = after_single["own"]["fixed_units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|unit| unit["source_pointer"] == "/sides/axis/deployments/25")
        .expect("source-derived Tripolitania single unit");
    assert_eq!(tripolitania["unit_id"], "unit:it:4th-fanterie-mtr-regt");
    assert_eq!(tripolitania["location_kind"], "holding-box");
    assert_eq!(tripolitania["location"], "tripolitania");
    let tripolitania_id = tripolitania["requirement_id"].as_str().unwrap();
    let tripolitania_unit = tripolitania["unit_id"].as_str().unwrap();
    let mut box_command = json!({
        "schema": "cna-local-hotseat-command/v5",
        "operation": "fixed-opening-unit-confirmation",
        "session": after_single["session_binding"].clone(),
        "actor": "axis",
        "requirement_id": tripolitania_id,
        "request_id": "compiled-tripolitania-unit-confirmed",
        "location_kind": "holding-box",
        "location": "tripolitania",
        "unit_ids": [tripolitania_unit],
    });
    for (field, value) in [("location", "tripoli"), ("location_kind", "fixed-hex")] {
        let before_rejection = capture_tree(&save_dir).unwrap();
        let original = box_command[field].clone();
        box_command[field] = json!(value);
        let rejected = apply(&box_command);
        assert_failure_contains(
            &rejected,
            "does not match an exact verified unit or whole group",
        );
        assert_eq!(capture_tree(&save_dir).unwrap(), before_rejection);
        box_command[field] = original;
    }
    let box_applied = apply(&box_command);
    assert_success(
        &box_applied,
        "confirm the source-verified Tripolitania unit",
    );
    let after_box = view("axis");
    let group = after_box["own"]["fixed_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["id"] == "setup.axis.deployment.24.group.location")
        .unwrap();
    assert_eq!(group["location_kind"], "holding-box");
    assert_eq!(group["unit_ids"].as_array().unwrap().len(), 22);
    assert_eq!(
        group["oa_members"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|member| !member["assigned_parent"].is_null())
            .count(),
        15
    );
    let group_command = json!({
        "schema": "cna-local-hotseat-command/v6",
        "operation": "fixed-opening-group-confirmation",
        "session": after_box["session_binding"].clone(),
        "actor": "axis", "requirement_id": group["id"],
        "request_id": "compiled-tripoli-group-confirmed",
        "location_kind": "holding-box", "location": "tripoli", "unit_ids": group["unit_ids"],
    });
    let before_group = capture_tree(&save_dir).unwrap();
    let mut partial = group_command.clone();
    partial["unit_ids"].as_array_mut().unwrap().pop();
    assert!(!apply(&partial).status.success());
    assert_eq!(capture_tree(&save_dir).unwrap(), before_group);
    let mut old_schema = group_command.clone();
    old_schema["schema"] = json!("cna-local-hotseat-command/v4");
    old_schema.as_object_mut().unwrap().remove("location_kind");
    assert!(!apply(&old_schema).status.success());
    assert_eq!(capture_tree(&save_dir).unwrap(), before_group);
    for (key, value) in [
        ("location", "tripolitania"),
        ("location_kind", "fixed-hex"),
        ("actor", "cw"),
    ] {
        let mut forged = group_command.clone();
        forged[key] = json!(value);
        assert!(!apply(&forged).status.success());
        assert_eq!(capture_tree(&save_dir).unwrap(), before_group);
    }
    assert_success(&apply(&group_command), "confirm Tripoli as one whole group");
    let recorded_group = view("axis");
    assert!(
        recorded_group["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == group["id"] && r["recorded_value"] == "tripoli")
    );
    assert!(
        !view("cw")["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["id"] == group["id"])
    );
    let final_bytes = capture_tree(&save_dir).unwrap();
    assert!(!apply(&group_command).status.success());
    assert_eq!(capture_tree(&save_dir).unwrap(), final_bytes);
    let mut duplicate_group = group_command.clone();
    duplicate_group["session"] = recorded_group["session_binding"].clone();
    duplicate_group["request_id"] = json!("compiled-tripoli-duplicate");
    assert!(!apply(&duplicate_group).status.success());
    assert_eq!(capture_tree(&save_dir).unwrap(), final_bytes);
    // All four forced single-cell garrisons use the existing confirmation protocol.
    let mut accepted = Vec::new();
    for (row, cell, count) in [(11, "A4827", 4), (13, "B5925", 4), (15, "C1014", 6)] {
        let axis = view("axis");
        let id = format!("setup.axis.deployment.{row}.group.location");
        let group = axis["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id)
            .unwrap();
        assert_eq!(group["location"], cell);
        assert_eq!(group["unit_ids"].as_array().unwrap().len(), count);
        let command = json!({
            "schema": "cna-local-hotseat-command/v4",
            "operation": "fixed-opening-group-confirmation",
            "session": axis["session_binding"].clone(),
            "actor": "axis", "requirement_id": id,
            "request_id": format!("garrison-{row}"),
            "location": cell, "unit_ids": group["unit_ids"],
        });
        if row == 13 {
            let before = capture_tree(&save_dir).unwrap();
            let mut forged = command.clone();
            forged["unit_ids"].as_array_mut().unwrap().pop();
            assert!(!apply(&forged).status.success());
            assert_eq!(capture_tree(&save_dir).unwrap(), before);
            let mut wrong = command.clone();
            wrong["location"] = json!("A0001");
            assert!(!apply(&wrong).status.success());
            assert_eq!(capture_tree(&save_dir).unwrap(), before);
        }
        assert_success(&apply(&command), "confirm full fixed garrison");
        accepted.push((id, cell));
    }
    let axis = view("axis");
    let fort_id = "setup.axis.deployment.17.unit.0.location";
    let fort = json!({
        "schema": "cna-local-hotseat-command/v5", "operation": "fixed-opening-unit-confirmation",
        "session": axis["session_binding"].clone(), "actor": "axis",
        "requirement_id": fort_id, "request_id": "confirm-fort-maddalena",
        "location": "C3019", "location_kind": "fixed-hex",
        "unit_ids": ["unit:it:fort-maddalenna-garrison-bn"]
    });
    assert_success(&apply(&fort), "confirm the fixed Fort Maddalena counter");
    accepted.push((fort_id.to_owned(), "C3019"));
    let axis = view("axis");
    let eg_id = "setup.axis.deployment.18.unit.0.location";
    let eg = json!({"schema":"cna-local-hotseat-command/v5", "operation":"fixed-opening-unit-confirmation", "session":axis["session_binding"], "actor":"axis", "requirement_id":eg_id,"request_id":"el-grein", "location":"C1715","location_kind":"fixed-hex","unit_ids":["unit:it:egug-garrison-bn"]});
    let before = capture_tree(&save_dir).unwrap();
    for (key, value) in [
        ("location", json!("C3019")),
        ("actor", json!("cw")),
        ("unit_ids", json!(["unit:it:fort-maddalenna-garrison-bn"])),
    ] {
        let mut forged = eg.clone();
        forged[key] = value;
        assert!(!apply(&forged).status.success());
        assert_eq!(capture_tree(&save_dir).unwrap(), before);
    }
    assert_success(&apply(&eg), "confirm el Grein");
    accepted.push((eg_id.to_owned(), "C1715"));
    let after = capture_tree(&save_dir).unwrap();
    assert!(!apply(&eg).status.success());
    assert_eq!(capture_tree(&save_dir).unwrap(), after);
    assert_eq!(
        view("axis")["own"]["opening_harbor"]["port_efficiency_level"],
        2
    );
    assert_eq!(
        view("cw")["own"]["opening_harbor"]["blockship"]["present"],
        true
    );

    for (side, row, hex, count) in [
        ("axis", 4, "C3919", 2),
        ("axis", 9, "C4321", 15),
        ("axis", 10, "C4807", 23),
        ("axis", 20, "A4130", 3),
        ("cw", 8, "D3612", 7),
        ("cw", 9, "D3615", 11),
    ] {
        let owner = view(side);
        let id = format!("setup.{side}.deployment.{row}.group.location");
        let group = owner["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id)
            .unwrap();
        assert_eq!(group["unit_ids"].as_array().unwrap().len(), count);
        assert_eq!(group["oa_members"].as_array().unwrap().len(), count);
        assert_eq!(
            validate_client_hotseat_view(root, &owner.to_string(), side),
            owner
        );
        if side == "axis" {
            let mut forged_view = owner.clone();
            forged_view["own"]["fixed_groups"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|g| g["id"] == id)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove("oa_members");
            assert!(
                !run_client_hotseat_view_parser(root, &forged_view.to_string(), side)
                    .status
                    .success()
            );
            let contract_bytes = fs::read(&contract_path).unwrap();
            let mut forged: Value = serde_json::from_slice(&contract_bytes).unwrap();
            forged["fixed_groups"]["by_side"][side]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|g| g["id"] == id)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove("oa_members");
            refresh_hotseat_contract_digest(&mut forged);
            let before = capture_tree(&save_dir).unwrap();
            fs::write(&contract_path, serde_json::to_vec_pretty(&forged).unwrap()).unwrap();
            let rejected = invoke_hotseat(
                &save_dir,
                &contract_path,
                &selection,
                "source-hotseat-open",
                &[],
            );
            assert!(!rejected.status.success());
            assert_eq!(capture_tree(&save_dir).unwrap(), before);
            fs::write(&contract_path, contract_bytes).unwrap();
        }
        let command = json!({"schema":"cna-local-hotseat-command/v4", "operation":"fixed-opening-group-confirmation", "session": owner["session_binding"], "actor":side,"requirement_id":id,"request_id":format!("retained-hq-{side}-{row}"),"location":hex,"unit_ids":group["unit_ids"]});
        let before = capture_tree(&save_dir).unwrap();
        let mut partial = command.clone();
        partial["unit_ids"].as_array_mut().unwrap().pop();
        assert!(!apply(&partial).status.success());
        assert_eq!(capture_tree(&save_dir).unwrap(), before);
        if side == "axis" && row == 9 {
            for (field, value) in [
                ("location", json!("C4807")),
                ("actor", json!("cw")),
                ("schema", json!("cna-local-hotseat-command/v6")),
            ] {
                let mut forged = command.clone();
                forged[field] = value;
                assert!(!apply(&forged).status.success());
                assert_eq!(capture_tree(&save_dir).unwrap(), before);
            }
        }
        assert_success(&apply(&command), "confirm retained HQ group");
        if side == "axis" && row == 9 {
            let saved = capture_tree(&save_dir).unwrap();
            assert!(!apply(&command).status.success());
            assert_eq!(capture_tree(&save_dir).unwrap(), saved);
            let mut duplicate = command.clone();
            duplicate["session"] = view(side)["session_binding"].clone();
            duplicate["request_id"] = json!("bardia-duplicate");
            assert!(!apply(&duplicate).status.success());
            assert_eq!(capture_tree(&save_dir).unwrap(), saved);
        }
        assert!(
            !view(if side == "axis" { "cw" } else { "axis" })
                .to_string()
                .contains(&id)
        );
        assert!(
            view(side)["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == id && r["recorded_value"] == hex)
        );
    }
    let final_bytes = capture_tree(&save_dir).unwrap();
    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &reopened,
        "reopen both sides and the fixed unit in a fresh process",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), final_bytes);
    let final_axis = view("axis");
    assert_eq!(
        validate_client_hotseat_view(root, &final_axis.to_string(), "axis"),
        final_axis
    );
    assert_eq!(final_axis["session_binding"]["store_version"], 16);
    let opposing = view("cw").to_string();
    for (id, cell) in accepted {
        assert!(
            final_axis["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == id && r["recorded_value"] == cell)
        );
        assert!(!opposing.contains(&id));
    }
    assert!(
        final_axis["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == group["id"] && r["recorded_value"] == "tripoli")
    );
    assert_eq!(
        final_axis["own"]["fixed_units"]
            .as_array()
            .unwrap()
            .iter()
            .find(|unit| unit["requirement_id"] == single_requirement)
            .unwrap()["recorded_value"],
        json!(single_location)
    );
    let saved_box_unit = final_axis["own"]["fixed_units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|unit| unit["requirement_id"] == tripolitania_id)
        .unwrap();
    assert_eq!(saved_box_unit["recorded_value"], "tripolitania");
    let opponent_box_view = view("cw").to_string();
    assert!(!opponent_box_view.contains(tripolitania_unit));
    let premature_start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments(
            "fixed-command-premature-start",
            final_axis["session_binding"]["store_version"]
                .as_u64()
                .unwrap(),
        ),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), final_bytes);
}

#[test]
fn compiled_hotseat_reopens_exact_sixec_five_axis_attachment_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let current_contract_path = temporary.path().join("current-hotseat-contract.json");
    let selection = produce_public_hotseat(
        root,
        &current_contract_path,
        Some("scenario:grazianis-offensive"),
    );
    let current_bytes = fs::read(&current_contract_path).expect("read current source contract");
    let mut current_projection: Value =
        serde_json::from_slice(&current_bytes).expect("parse current source contract");

    // Reconstruct the precise pre-Tripolitania, pre-Matruh projection, then
    // compare every field with the actual public 6ec producer on this platform.
    remove_tripolitania_box_extension(&mut current_projection);
    current_projection["fixed_groups"]["by_side"]["cw"]
        .as_array_mut()
        .expect("CW fixed groups")
        .retain(|group| group["source_pointer"] != "/sides/cw/deployments/7");
    current_projection["fixed_groups"]
        .as_object_mut()
        .expect("fixed-group object")
        .remove("schema_version");
    refresh_hotseat_contract_digest(&mut current_projection);

    let historical_contract_path = temporary.path().join("sixec-hotseat-contract.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temporary,
        LEGACY_HOTSEAT_PRODUCER_COMMIT,
        &historical_contract_path,
    );
    let differences = json_difference_paths(&historical, &current_projection);
    assert!(
        differences.is_empty(),
        "current projection sha {} differs from exact 6ec producer sha {}; differing JSON paths: {differences:?}",
        current_projection["contract_sha256"],
        historical["contract_sha256"]
    );
    assert_eq!(
        historical["fixed_groups"]["by_side"]["axis"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert!(
        historical["fixed_groups"]["by_side"]["cw"]
            .as_array()
            .unwrap()
            .iter()
            .all(|group| group["source_pointer"] != "/sides/cw/deployments/7")
    );

    let save_dir = temporary.path().join("sixec-five-axis-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &initialized,
        "initialize exact 6ec five-attachment contract",
    );
    let initial_bytes = capture_tree(&save_dir).expect("capture 6ec session");
    let axis_groups = historical["fixed_groups"]["by_side"]["axis"]
        .as_array()
        .expect("historical Axis groups")
        .iter()
        .filter(|group| {
            group["attachments"]
                .as_array()
                .is_some_and(|attachments| !attachments.is_empty())
        })
        .collect::<Vec<_>>();
    assert_eq!(axis_groups.len(), 5);

    let first_requirement = HotseatRequirement {
        id: axis_groups[0]["id"].as_str().unwrap().to_owned(),
        side: "axis".to_owned(),
        value: axis_groups[0]["location"]["id"]
            .as_str()
            .unwrap()
            .to_owned(),
    };
    let wrong_owner = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &first_requirement,
            "sixec-axis-wrong-owner",
            0,
            "cw",
            &first_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let mut accepted_version = 0_u64;
    for (index, group) in axis_groups.iter().enumerate() {
        let requirement = HotseatRequirement {
            id: group["id"].as_str().unwrap().to_owned(),
            side: "axis".to_owned(),
            value: group["location"]["id"].as_str().unwrap().to_owned(),
        };
        let accepted = invoke_hotseat(
            &save_dir,
            &historical_contract_path,
            &selection,
            "source-hotseat-record",
            &hotseat_record_arguments(
                &requirement,
                &format!("sixec-axis-group-{index}"),
                accepted_version,
                "axis",
                &requirement.value,
            ),
        );
        assert_success(&accepted, "record one historical Axis attachment group");
        accepted_version += 1;
        assert!(String::from_utf8_lossy(&accepted.stdout).contains(&format!(
            "accepted version={accepted_version} phase=session.setup started=false"
        )));
    }
    let accepted_bytes = capture_tree(&save_dir).expect("capture all five historical choices");
    let reopened = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&reopened, "reopen exact 6ec save in a fresh process");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    assert!(String::from_utf8_lossy(&reopened.stdout).contains("opened version=5"));

    let owner_view = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("axis"),
    );
    assert_success(&owner_view, "view the five saved Axis attachments");
    let owner_view: Value = serde_json::from_slice(&owner_view.stdout).unwrap();
    assert_eq!(
        owner_view["own"]["fixed_groups"].as_array().unwrap().len(),
        5
    );
    for group in &axis_groups {
        let group_id = group["id"].as_str().unwrap();
        assert!(
            owner_view["own"]["fixed_groups"]
                .as_array()
                .unwrap()
                .iter()
                .any(|visible| visible["id"] == group_id)
        );
        for unit in group["unit_ids"].as_array().unwrap() {
            assert!(owner_view.to_string().contains(unit.as_str().unwrap()));
        }
        let requirement = owner_view["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == group_id)
            .expect("owner sees the requirement for every saved Axis group");
        assert_eq!(
            requirement["recorded_value"], group["location"]["id"],
            "the group remains recorded at its source-fixed location"
        );
    }
    assert!(
        !owner_view
            .to_string()
            .contains("unit:cw:selby-force-the-matruh-garrison")
    );

    let opponent_view = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments("cw"),
    );
    assert_success(&opponent_view, "view redacted CW setup state");
    let opponent_text = String::from_utf8_lossy(&opponent_view.stdout);
    for group in &axis_groups {
        for unit in group["unit_ids"].as_array().unwrap() {
            assert!(!opponent_text.contains(unit.as_str().unwrap()));
        }
    }

    let blocked_start = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("sixec-premature-start", accepted_version),
    );
    assert_failure_contains(
        &blocked_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let mut omitted_group = historical.clone();
    omitted_group["fixed_groups"]["by_side"]["axis"]
        .as_array_mut()
        .unwrap()
        .pop();
    refresh_hotseat_contract_digest(&mut omitted_group);
    fs::write(
        &historical_contract_path,
        serde_json::to_vec(&omitted_group).expect("encode tampered historical contract"),
    )
    .unwrap();
    let rejected_tamper = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(&rejected_tamper, "source-bound hotseat verification failed");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    fs::write(
        &historical_contract_path,
        serde_json::to_vec(&historical).unwrap(),
    )
    .unwrap();
    let final_reopen = invoke_hotseat(
        &save_dir,
        &historical_contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(&final_reopen, "reopen restored exact historical contract");
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
}

#[test]
fn compiled_hotseat_reopens_detached_counter_with_roles_and_redaction() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection = produce_first_public_hotseat(root, &contract_path);
    assert_eq!(selection.scenario, "scenario:grazianis-offensive");
    assert_eq!(selection.mode, "land-only");

    let contract_bytes = fs::read(&contract_path).expect("read verified contract bytes");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse contract");
    assert_eq!(contract["schema_version"], 10);
    let attachments = ["axis", "cw"]
        .into_iter()
        .flat_map(|side| {
            contract["fixed_groups"]["by_side"][side]
                .as_array()
                .expect("side fixed groups")
                .iter()
                .filter(move |group| {
                    group["attachments"]
                        .as_array()
                        .is_some_and(|items| !items.is_empty())
                })
                .map(move |group| (side, group))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        attachments.len(),
        5,
        "the contract contains the five directly authored Axis tank attachments"
    );
    let (side, group) = attachments
        .iter()
        .copied()
        .find(|(_, candidate)| candidate["source_pointer"] == "/sides/axis/deployments/5")
        .expect("the Marmarica active attachment row is projected");
    assert_eq!(side, "axis");
    let group_source_pointer = group["source_pointer"]
        .as_str()
        .expect("authored scenario row pointer");
    let location = group["location"]["id"]
        .as_str()
        .expect("fixed opening location");
    let relation = &group["attachments"][0];
    let parent = relation["attached_to"].as_str().expect("active parent ID");
    let child = relation["unit_id"].as_str().expect("attached unit ID");
    let assigned_parent = relation["assigned_parent"]
        .as_str()
        .expect("separate assigned parent ID");
    assert_eq!(group["unit_ids"], json!([parent, child]));
    assert_ne!(assigned_parent, parent);
    assert_eq!(
        relation["scenario_source_pointer"],
        format!("{group_source_pointer}/units/0/attached/0")
    );

    let scenario: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna/data/scenarios/grazianis-offensive.json"))
            .expect("read pinned scenario source"),
    )
    .expect("parse pinned scenario source");
    assert_eq!(
        scenario
            .pointer(&format!("{group_source_pointer}/placement/hexes/0"))
            .and_then(Value::as_str),
        Some(location),
        "the fixed location is the one authored by the verified scenario row"
    );
    assert_eq!(
        scenario
            .pointer(relation["scenario_source_pointer"].as_str().unwrap())
            .and_then(Value::as_str),
        Some(child),
        "scenario source pointer names the actual directly attached child"
    );
    let deployments = scenario
        .pointer("/sides/axis/deployments")
        .and_then(Value::as_array)
        .expect("pinned Axis opening deployment rows");
    let mut nominal_detachment_rows = Vec::new();
    for (deployment_index, deployment) in deployments.iter().enumerate() {
        let Some(units) = deployment.get("units").and_then(Value::as_array) else {
            continue;
        };
        for (unit_index, unit) in units.iter().enumerate() {
            if unit.get("unit").and_then(Value::as_str) != Some(assigned_parent) {
                continue;
            }
            let Some(detached) = unit.get("detached").and_then(Value::as_array) else {
                continue;
            };
            for (detached_index, detached_id) in detached.iter().enumerate() {
                if detached_id.as_str() == Some(child) {
                    let nominal_location = deployment
                        .pointer("/placement/hexes/0")
                        .and_then(Value::as_str)
                        .expect("nominal formation's fixed opening hex");
                    nominal_detachment_rows.push((
                        deployment_index,
                        unit_index,
                        detached_index,
                        nominal_location,
                    ));
                }
            }
        }
    }
    assert_eq!(
        nominal_detachment_rows.len(),
        1,
        "the assigned OA parent explicitly detaches this counter exactly once"
    );
    let (detachment_deployment_index, detachment_unit_index, detached_index, nominal_location) =
        nominal_detachment_rows[0];
    assert_ne!(
        nominal_location, location,
        "the source-declared live attachment is at a different opening hex"
    );
    let nominal_source_pointer = format!(
        "/sides/axis/deployments/{detachment_deployment_index}/units/{detachment_unit_index}/detached/{detached_index}"
    );
    assert_eq!(
        scenario
            .pointer(&nominal_source_pointer)
            .and_then(Value::as_str),
        Some(child),
        "the nominal detachment is an exact pinned scenario fact"
    );
    let axis_groups = contract["fixed_groups"]["by_side"]["axis"]
        .as_array()
        .expect("Axis groups");
    let child_group_occurrences = axis_groups
        .iter()
        .filter(|candidate| {
            candidate["unit_ids"]
                .as_array()
                .is_some_and(|units| units.iter().any(|unit| unit.as_str() == Some(child)))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        child_group_occurrences.len(),
        1,
        "the counter is represented only in the source-authored active group"
    );
    let nominal_group_pointer = format!("/sides/axis/deployments/{detachment_deployment_index}");
    assert!(!axis_groups.iter().any(|candidate| {
        candidate["source_pointer"] == nominal_group_pointer
            && candidate["unit_ids"]
                .as_array()
                .is_some_and(|units| units.iter().any(|unit| unit.as_str() == Some(child)))
    }));
    let oa_path = relation["oa_source"]["path"]
        .as_str()
        .expect("OA source path");
    let oa_pointer = relation["oa_source"]["pointer"]
        .as_str()
        .expect("OA source pointer");
    let oa: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna").join(oa_path)).expect("read pinned OA source"),
    )
    .expect("parse pinned OA source");
    let pointed_relation = oa
        .pointer(oa_pointer)
        .expect("OA pointer resolves within the pinned nation file");
    assert_eq!(pointed_relation["unit"], child);
    assert_eq!(pointed_relation["to"], parent);
    let oa_relations = oa["formations"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|formation| formation["attached"].as_array().into_iter().flatten())
        .filter(|candidate| candidate["unit"] == child)
        .collect::<Vec<_>>();
    assert_eq!(oa_relations.len(), 1);
    assert_eq!(oa_relations[0]["to"], parent);
    let assigned_rows = oa["formations"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|formation| formation["units"].as_array().into_iter().flatten())
        .filter(|candidate| candidate["id"] == child)
        .collect::<Vec<_>>();
    assert_eq!(assigned_rows.len(), 1);
    assert_eq!(assigned_rows[0]["parent"], assigned_parent);
    assert_eq!(contract["fixed_groups"]["complete"], false);
    assert_eq!(contract["fixed_groups"]["start_eligible"], false);

    let save_dir = temporary.path().join("attached-opening-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(
        &initialized,
        "initialize source-bound attached opening session",
    );
    let group_requirement = HotseatRequirement {
        id: group["id"].as_str().unwrap().to_owned(),
        side: side.to_owned(),
        value: group["location"]["id"].as_str().unwrap().to_owned(),
    };
    let initial_bytes = capture_tree(&save_dir).expect("capture initialized session");
    let wrong_owner = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &group_requirement,
            "detached-group-wrong-owner",
            0,
            other_side(side),
            &group_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(
        capture_tree(&save_dir).unwrap(),
        initial_bytes,
        "a different side cannot record the detached counter's placement"
    );

    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &group_requirement,
            "attached-opening-location",
            0,
            side,
            &group_requirement.value,
        ),
    );
    assert_success(&accepted, "record the authored fixed-group location");
    assert!(String::from_utf8_lossy(&accepted.stdout).contains("started=false"));
    assert_ne!(capture_tree(&save_dir).unwrap(), initial_bytes);
    let accepted_bytes = capture_tree(&save_dir).expect("capture recorded group location");

    let duplicate_record = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-record",
        &hotseat_record_arguments(
            &group_requirement,
            "detached-group-second-placement",
            1,
            side,
            &group_requirement.value,
        ),
    );
    assert_failure_contains(&duplicate_record, "already has a record");
    assert_eq!(
        capture_tree(&save_dir).unwrap(),
        accepted_bytes,
        "a second placement must not duplicate the counter or publish a generation"
    );

    let opened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &opened,
        "reopen attached opening session in a fresh process",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);

    let axis_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(side),
    );
    assert_success(&axis_view, "emit owning-side attachment view");
    let axis_view: Value = serde_json::from_slice(&axis_view.stdout).expect("parse owner view");
    assert_eq!(axis_view["schema"], expected_hotseat_view_schema(&contract));
    let visible_group = axis_view["own"]["fixed_groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|candidate| candidate["id"] == group["id"])
        .expect("owning side sees the verified fixed group");
    assert_eq!(visible_group["unit_ids"], group["unit_ids"]);
    assert_eq!(visible_group["attachments"][0]["unit_id"], child);
    assert_eq!(visible_group["attachments"][0]["attached_to"], parent);
    assert_eq!(
        visible_group["attachments"][0]["assigned_parent"],
        assigned_parent
    );
    assert!(
        axis_view["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|requirement| {
                requirement["id"] == group_requirement.id
                    && requirement["recorded_value"] == group_requirement.value
            })
    );

    let opponent_view = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &viewer_side_arguments(other_side(side)),
    );
    assert_success(&opponent_view, "emit opposing-side redacted view");
    let opponent_view = String::from_utf8_lossy(&opponent_view.stdout);
    assert!(!opponent_view.contains(parent));
    assert!(!opponent_view.contains(child));
    assert!(!opponent_view.contains(assigned_parent));

    for tamper in [
        "attached_to",
        "assigned_parent",
        "scenario_source_pointer",
        "oa_sha256",
        "cycle",
        "wrong_owner",
        "wrong_location",
    ] {
        let mut edited: Value = serde_json::from_slice(&contract_bytes).unwrap();
        let edited_group = edited["fixed_groups"]["by_side"][side]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|candidate| candidate["id"] == group["id"])
            .unwrap();
        match tamper {
            "wrong_owner" => edited_group["side"] = Value::String("cw".to_owned()),
            "wrong_location" => edited_group["location"]["id"] = Value::String("Z9999".to_owned()),
            _ => {
                let edited_relation = &mut edited_group["attachments"][0];
                match tamper {
                    "attached_to" => {
                        edited_relation["attached_to"] = Value::String(assigned_parent.to_owned())
                    }
                    "assigned_parent" => {
                        edited_relation["assigned_parent"] =
                            Value::String("unit:it:forged-parent".to_owned())
                    }
                    "scenario_source_pointer" => {
                        edited_relation["scenario_source_pointer"] =
                            Value::String("/sides/axis/deployments/4/units/0/attached/0".to_owned())
                    }
                    "oa_sha256" => {
                        edited_relation["oa_source"]["sha256"] = Value::String("0".repeat(64))
                    }
                    "cycle" => edited_relation["assigned_parent"] = Value::String(child.to_owned()),
                    _ => unreachable!(),
                }
            }
        }
        refresh_hotseat_contract_digest(&mut edited);
        fs::write(&contract_path, serde_json::to_vec(&edited).unwrap()).unwrap();
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-open",
            &[],
        );
        assert_failure_contains(&rejected, "source-bound hotseat verification failed");
        assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    }
    let mut duplicate: Value = serde_json::from_slice(&contract_bytes).unwrap();
    let duplicate_group = duplicate["fixed_groups"]["by_side"][side]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|candidate| candidate["id"] == group["id"])
        .unwrap();
    let duplicate_attachment = duplicate_group["attachments"][0].clone();
    duplicate_group["attachments"]
        .as_array_mut()
        .unwrap()
        .push(duplicate_attachment);
    refresh_hotseat_contract_digest(&mut duplicate);
    fs::write(&contract_path, serde_json::to_vec(&duplicate).unwrap()).unwrap();
    let duplicate_rejected = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_failure_contains(
        &duplicate_rejected,
        "source-bound hotseat verification failed",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    fs::write(&contract_path, &contract_bytes).expect("restore verified contract");

    let start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("attached-opening-premature-start", 0),
    );
    assert_failure_contains(
        &start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
}

#[test]
fn compiled_hotseat_records_all_source_verified_axis_attachment_groups() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("verified-hotseat.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    assert_eq!(selection.scenario, "scenario:grazianis-offensive");
    assert_eq!(selection.mode, "land-only");
    let contract_bytes = fs::read(&contract_path).expect("read verified source contract");
    let contract: Value = serde_json::from_slice(&contract_bytes).expect("parse contract");
    let groups = contract["fixed_groups"]["by_side"]["axis"]
        .as_array()
        .expect("Axis fixed groups")
        .iter()
        .filter(|group| {
            group["attachments"]
                .as_array()
                .is_some_and(|attachments| !attachments.is_empty())
        })
        .cloned()
        .collect::<Vec<_>>();
    let expected_pointers = [
        "/sides/axis/deployments/0",
        "/sides/axis/deployments/1",
        "/sides/axis/deployments/3",
        "/sides/axis/deployments/5",
        "/sides/axis/deployments/6",
    ]
    .into_iter()
    .collect::<std::collections::BTreeSet<_>>();
    let actual_pointers = groups
        .iter()
        .map(|group| group["source_pointer"].as_str().expect("source pointer"))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(actual_pointers, expected_pointers);
    assert_eq!(contract["fixed_groups"]["complete"], false);
    assert_eq!(contract["fixed_groups"]["start_eligible"], false);

    let scenario: Value = serde_json::from_slice(
        &fs::read(root.join("vendor/cna/data/scenarios/grazianis-offensive.json"))
            .expect("read pinned scenario source"),
    )
    .expect("parse pinned scenario");
    let marmarica = scenario.pointer("/sides/axis/deployments/5/units/0/notes/0");
    assert!(
        marmarica
            .and_then(Value::as_str)
            .is_some_and(|note| note.contains("LXII(L) attached from Ar/LTC"))
    );
    for group in &groups {
        let pointer = group["source_pointer"]
            .as_str()
            .expect("authored scenario pointer");
        let relation = &group["attachments"][0];
        let child = relation["unit_id"].as_str().expect("attached unit ID");
        let parent = relation["attached_to"].as_str().expect("active parent ID");
        assert_eq!(group["unit_ids"], json!([parent, child]));
        assert_eq!(
            scenario
                .pointer(&format!("{pointer}/placement/hexes/0"))
                .and_then(Value::as_str),
            group["location"]["id"].as_str()
        );
        assert_eq!(
            scenario
                .pointer(&format!("{pointer}/units/0/attached/0"))
                .and_then(Value::as_str),
            Some(child)
        );
        let assigned_parent = relation["assigned_parent"]
            .as_str()
            .expect("separate OA assigned parent");
        let detachments = scenario["sides"]["axis"]["deployments"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|deployment| deployment["units"].as_array().into_iter().flatten())
            .filter(|unit| unit["unit"].as_str() == Some(assigned_parent))
            .flat_map(|unit| unit["detached"].as_array().into_iter().flatten())
            .filter(|unit| unit.as_str() == Some(child))
            .count();
        assert_eq!(detachments, 1, "the nominal assigned parent detaches once");
    }

    let save_dir = temporary.path().join("all-axis-attachments");
    let initialized = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-init",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_success(&initialized, "initialize the verified attachment groups");
    let initial_bytes = capture_tree(&save_dir).expect("capture initial attachment session");
    let first_group = &groups[2];
    let first_requirement = HotseatRequirement {
        id: first_group["id"].as_str().unwrap().to_owned(),
        side: "axis".to_owned(),
        value: first_group["location"]["id"].as_str().unwrap().to_owned(),
    };
    let wrong_owner = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-record",
        &selection.scenario,
        &selection.mode,
        &hotseat_record_arguments(
            &first_requirement,
            "attachment-batch-wrong-owner",
            0,
            "cw",
            &first_requirement.value,
        ),
    );
    assert_failure_contains(&wrong_owner, "does not own setup requirement");
    assert_eq!(capture_tree(&save_dir).unwrap(), initial_bytes);

    let mut latest_output = String::new();
    for (version, group) in groups.iter().enumerate() {
        let requirement = HotseatRequirement {
            id: group["id"].as_str().unwrap().to_owned(),
            side: "axis".to_owned(),
            value: group["location"]["id"].as_str().unwrap().to_owned(),
        };
        let accepted = invoke_hotseat_with_identity(
            &save_dir,
            &contract_path,
            "source-hotseat-record",
            &selection.scenario,
            &selection.mode,
            &hotseat_record_arguments(
                &requirement,
                &format!("record-axis-attachment-{version}"),
                version as u64,
                "axis",
                &requirement.value,
            ),
        );
        assert_success(&accepted, "record one source-authored attached group");
        assert!(String::from_utf8_lossy(&accepted.stdout).contains("started=false"));
        latest_output = String::from_utf8_lossy(&accepted.stdout).into_owned();
    }
    let accepted_bytes = capture_tree(&save_dir).expect("capture all attachment confirmations");
    let reopened = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-open",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_success(
        &reopened,
        "reopen all attached groups in a separate process",
    );
    assert_eq!(
        state_hash(&latest_output),
        state_hash(&String::from_utf8_lossy(&reopened.stdout)),
        "all five confirmations replay exactly"
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), accepted_bytes);
    let owner_view = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-view",
        &selection.scenario,
        &selection.mode,
        &viewer_side_arguments("axis"),
    );
    assert_success(&owner_view, "show the Axis owner view");
    let owner: Value = serde_json::from_slice(&owner_view.stdout).expect("parse owner view");
    for group in &groups {
        let visible = owner["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|visible| visible["id"] == group["id"])
            .expect("owner sees every verified attachment group");
        assert_eq!(visible["location"], group["location"]["id"]);
        assert_eq!(visible["unit_ids"], group["unit_ids"]);
        assert_eq!(
            visible["attachments"][0]["attached_to"],
            group["attachments"][0]["attached_to"]
        );
        assert_eq!(
            visible["attachments"][0]["assigned_parent"],
            group["attachments"][0]["assigned_parent"]
        );
    }
    let opponent_view = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-view",
        &selection.scenario,
        &selection.mode,
        &viewer_side_arguments("cw"),
    );
    assert_success(&opponent_view, "show redacted Commonwealth readiness");
    let opponent_text = String::from_utf8_lossy(&opponent_view.stdout);
    for group in &groups {
        assert!(!opponent_text.contains(group["location"]["id"].as_str().unwrap()));
        for unit in group["unit_ids"].as_array().unwrap() {
            assert!(!opponent_text.contains(unit.as_str().unwrap()));
        }
    }
    let before_start = capture_tree(&save_dir).unwrap();
    let premature_start = invoke_hotseat_with_identity(
        &save_dir,
        &contract_path,
        "source-hotseat-start",
        &selection.scenario,
        &selection.mode,
        &start_arguments("attachments-premature-start", groups.len() as u64),
    );
    assert_failure_contains(
        &premature_start,
        "partial source-bound setup contract is not Start-eligible",
    );
    assert_eq!(capture_tree(&save_dir).unwrap(), before_start);

    // Reconstruct the immediately prior v10 attachment coverage. Reopening it
    // must not silently add groups that this older contract never supported.
    let mut previous_v10 = contract.clone();
    remove_tripolitania_box_extension(&mut previous_v10);
    let new_source_pointers = [
        "/sides/axis/deployments/3",
        "/sides/axis/deployments/5",
        "/sides/axis/deployments/6",
    ]
    .into_iter()
    .collect::<std::collections::BTreeSet<_>>();
    previous_v10["fixed_groups"]["by_side"]["axis"]
        .as_array_mut()
        .unwrap()
        .retain(|group| {
            !new_source_pointers.contains(group["source_pointer"].as_str().unwrap_or_default())
        });
    previous_v10["fixed_groups"]["by_side"]["cw"]
        .as_array_mut()
        .unwrap()
        .retain(|group| group["source_pointer"] != "/sides/cw/deployments/7");
    previous_v10["fixed_groups"]
        .as_object_mut()
        .unwrap()
        .remove("schema_version");
    refresh_hotseat_contract_digest(&mut previous_v10);
    let previous_contract_path = temporary.path().join("previous-v10.json");
    fs::write(
        &previous_contract_path,
        serde_json::to_vec(&previous_v10).unwrap(),
    )
    .unwrap();
    let previous_save = temporary.path().join("previous-v10-session");
    let previous_init = invoke_hotseat_with_identity(
        &previous_save,
        &previous_contract_path,
        "source-hotseat-init",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_success(&previous_init, "initialize an earlier v10 contract");
    let previous_bytes = capture_tree(&previous_save).unwrap();
    let previous_open = invoke_hotseat_with_identity(
        &previous_save,
        &previous_contract_path,
        "source-hotseat-open",
        &selection.scenario,
        &selection.mode,
        &[],
    );
    assert_success(&previous_open, "reopen the earlier v10 contract read-only");
    assert_eq!(capture_tree(&previous_save).unwrap(), previous_bytes);
    let previous_view = invoke_hotseat_with_identity(
        &previous_save,
        &previous_contract_path,
        "source-hotseat-view",
        &selection.scenario,
        &selection.mode,
        &viewer_side_arguments("axis"),
    );
    assert_success(&previous_view, "view the earlier v10 contract");
    let previous_view: Value = serde_json::from_slice(&previous_view.stdout).unwrap();
    assert_eq!(
        previous_view["own"]["fixed_groups"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|group| {
                group["attachments"]
                    .as_array()
                    .is_some_and(|items| !items.is_empty())
            })
            .count(),
        2
    );
    assert!(!previous_view.to_string().contains("unit:it:ixl-tank-bn"));
    assert!(!previous_view.to_string().contains("unit:it:lxiil-tank-bn"));
    assert!(!previous_view.to_string().contains("unit:it:iim-tank-bn"));
}

struct SelectionRequirement {
    id: String,
    unit: String,
    value: String,
}

fn assert_hotseat_output_redacted(output: &str, contract: &Value) {
    assert!(!output.contains("verified_requirement"));
    assert!(!output.contains("verified_group"));
    assert!(!output.contains("fixed_location="));
    assert!(!output.contains("current_toe_points"));
    assert!(!output.contains("maximum_toe_points"));
    for side in ["axis", "cw"] {
        let requirements = contract["side_inputs"][side]["requirements"]
            .as_array()
            .expect("side requirements");
        for requirement in requirements {
            for value in [
                requirement["unit_id"].as_str().expect("unit ID"),
                requirement["location"]["id"].as_str().expect("fixed hex"),
            ] {
                assert!(
                    !output.contains(value),
                    "paired hotseat status must not reveal unit identities or locations"
                );
            }
        }
        let groups = contract["fixed_groups"]["by_side"][side]
            .as_array()
            .expect("fixed groups");
        for group in groups {
            assert!(
                !output.contains(group["id"].as_str().expect("group ID")),
                "paired hotseat status must not reveal group identities"
            );
            assert!(
                !output.contains(group["location"]["id"].as_str().expect("group hex")),
                "paired hotseat status must not reveal group locations"
            );
            for unit in group["unit_ids"].as_array().expect("group unit IDs") {
                assert!(
                    !output.contains(unit.as_str().expect("unit ID")),
                    "paired hotseat status must not reveal group members"
                );
            }
            for attachment in group["attachments"].as_array().into_iter().flatten() {
                for field in ["unit_id", "attached_to", "assigned_parent"] {
                    assert!(
                        !output.contains(attachment[field].as_str().expect("attachment identity")),
                        "paired hotseat status must not reveal attachment identities"
                    );
                }
            }
        }
    }
}

fn assert_hotseat_side_view(
    output: &str,
    contract: &Value,
    persisted_initial_units: &[Value],
    persisted_initial_supplies: &[Value],
    viewer_side: &str,
) -> Value {
    let view: Value = serde_json::from_str(output.trim())
        .expect("compiled side view emits one structured JSON projection");
    let other = other_side(viewer_side);
    let object_keys = |value: &Value| {
        value
            .as_object()
            .expect("view component is an object")
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        object_keys(&view),
        [
            "schema",
            "session_binding",
            "viewer_side",
            "phase",
            "started",
            "start_eligible",
            "own",
            "opponent_readiness",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    );
    assert_eq!(
        view["schema"].as_str(),
        Some(expected_hotseat_view_schema(contract))
    );
    assert_eq!(view["viewer_side"].as_str(), Some(viewer_side));
    assert_eq!(view["phase"].as_str(), Some("session.setup"));
    let mut expected_own_keys = [
        "required",
        "recorded",
        "requirements",
        "fixed_groups",
        "initial_units",
        "initial_supplies",
        "conditional_opening_reserve_candidates",
        "first_line_truck_splits",
        "setup_coverage",
        "readiness_reasons",
        "opening_headquarters",
        "scheduled_opening_arrivals",
        "player_supply_groups",
        "opening_dummy_supply_groups",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<std::collections::BTreeSet<_>>();
    if let Some(pool) = contract.get("axis_free_placements") {
        expected_own_keys.insert("axis_free_placements".to_owned());
        assert_eq!(
            view["own"]["axis_free_placements"],
            if viewer_side == "axis" {
                pool.clone()
            } else {
                Value::Null
            }
        );
    }
    if let Some(pool) = contract.get("cw_free_placements") {
        expected_own_keys.insert("cw_free_placements".to_owned());
        assert_eq!(
            view["own"]["cw_free_placements"],
            if viewer_side == "cw" {
                pool.clone()
            } else {
                Value::Null
            }
        );
    }
    if let Some(group) = contract.get("saharan_opening_placement") {
        expected_own_keys.insert("saharan_opening_placement".to_owned());
        assert_eq!(
            view["own"]["saharan_opening_placement"],
            if viewer_side == "axis" {
                group.clone()
            } else {
                Value::Null
            }
        );
    }
    if let Some(pool) = contract.get("cairo_opening_placements") {
        expected_own_keys.insert("cairo_opening_placements".to_owned());
        assert_eq!(
            view["own"]["cairo_opening_placements"],
            if viewer_side == "cw" {
                pool.clone()
            } else {
                Value::Null
            }
        );
    }
    if let Some(pool) = contract.get("alexandria_opening_placements") {
        expected_own_keys.insert("alexandria_opening_placements".to_owned());
        assert_eq!(
            view["own"]["alexandria_opening_placements"],
            if viewer_side == "cw" {
                pool.clone()
            } else {
                Value::Null
            }
        );
    }
    if let Some(pool) = contract.get("supplemental_fixed_rosters") {
        expected_own_keys.insert("supplemental_fixed_rosters".to_owned());
        assert_eq!(
            view["own"]["supplemental_fixed_rosters"],
            pool["by_side"][viewer_side]
        );
    }
    if let Some(pool) = contract.get("opening_toe") {
        expected_own_keys.insert("opening_toe".to_owned());
        let records = view["own"]["opening_toe"].as_array().unwrap();
        let expected = pool["by_side"][viewer_side].as_array().unwrap();
        assert_eq!(records.len(), expected.len());
        for (row, source) in records.iter().zip(expected) {
            let requirement = view["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == source["requirement_id"])
                .unwrap();
            assert_eq!(row["recorded_location"], requirement["recorded_value"]);
            assert_eq!(
                row["confirmed_current_toe_points"],
                if requirement["recorded_value"].is_null() {
                    Value::Null
                } else {
                    source["current_toe_points"].clone()
                }
            );
            let mut static_row = row.clone();
            static_row
                .as_object_mut()
                .unwrap()
                .remove("recorded_location");
            static_row
                .as_object_mut()
                .unwrap()
                .remove("confirmed_current_toe_points");
            assert_eq!(static_row, *source);
        }
    }
    if contract.get("opening_fleet").is_some() {
        expected_own_keys.insert("opening_fleet".to_owned());
    }
    if contract.get("opening_capabilities").is_some() {
        expected_own_keys.insert("opening_capabilities".to_owned());
    }
    if contract.get("opening_logistics").is_some() {
        expected_own_keys.insert("opening_logistics".to_owned());
    }
    if let Some(pool) = contract.get("opening_organisation") {
        expected_own_keys.insert("opening_organisation".to_owned());
        let org = &view["own"]["opening_organisation"];
        for key in ["id", "value", "prerequisites"] {
            assert_eq!(org[key], pool["by_side"][viewer_side][key]);
        }
    }
    if let Some(pool) = contract.get("opening_unit_registry") {
        expected_own_keys.insert("opening_unit_registry".to_owned());
        let summary = &view["own"]["opening_unit_registry"];
        assert_eq!(
            summary["expected_units"],
            pool["by_side"][viewer_side].as_array().unwrap().len()
        );
    }
    if let Some(pool) = contract.get("opening_completion") {
        expected_own_keys.insert("opening_completion".to_owned());
        let mut actual = view["own"]["opening_completion"].clone();
        for key in [
            "recorded_deployment_rows",
            "required_records",
            "missing_records",
            "reserve_pending",
            "actual_state",
        ] {
            actual.as_object_mut().unwrap().remove(key);
        }
        for key in ["cargo", "repair"] {
            actual[key].as_object_mut().unwrap().remove("confirmed");
        }
        assert_eq!(actual, pool["by_side"][viewer_side]);
    }
    if let Some(pool) = contract.get("unattached_motorisation_pools") {
        expected_own_keys.insert("unattached_motorisation_pools".to_owned());
        let projection = &view["own"]["unattached_motorisation_pools"];
        assert_eq!(
            projection["air_facility_exclusion"],
            pool["air_facility_exclusions"][viewer_side]
        );
        let rows = projection["pools"].as_array().unwrap();
        let expected = pool["by_side"][viewer_side].as_array().unwrap();
        assert_eq!(rows.len(), expected.len());
        for (r, e) in rows.iter().zip(expected) {
            let mut meta = r.clone();
            meta.as_object_mut().unwrap().remove("allocations");
            assert_eq!(&meta, e);
        }
    }
    if let Some(pool) = contract.get("remaining_motorisation_distributions") {
        expected_own_keys.insert("remaining_motorisation_distributions".to_owned());
        let rows = view["own"]["remaining_motorisation_distributions"]
            .as_array()
            .unwrap();
        let expected = pool["by_side"][viewer_side].as_array().unwrap();
        assert_eq!(rows.len(), expected.len());
        for (r, e) in rows.iter().zip(expected) {
            let mut meta = r.clone();
            meta.as_object_mut().unwrap().remove("allocations");
            meta.as_object_mut().unwrap().remove("recorded_location");
            assert_eq!(&meta, e);
        }
    }
    if let Some(pool) = contract.get("opening_motorisation_distributions") {
        expected_own_keys.insert("opening_motorisation_distributions".to_owned());
        let rows = view["own"]["opening_motorisation_distributions"]
            .as_array()
            .unwrap();
        let expected = pool["by_side"][viewer_side].as_array().unwrap();
        assert_eq!(rows.len(), expected.len());
        for (r, e) in rows.iter().zip(expected) {
            let mut meta = r.clone();
            meta.as_object_mut().unwrap().remove("allocations");
            assert_eq!(&meta, e);
        }
    }
    if let Some(pool) = contract.get("opening_motorisation") {
        expected_own_keys.insert("opening_motorisation".to_owned());
        let rows = view["own"]["opening_motorisation"].as_array().unwrap();
        let expected = pool["by_side"][viewer_side].as_array().unwrap();
        assert_eq!(rows.len(), expected.len());
        for (row, source) in rows.iter().zip(expected) {
            let req = view["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == row["id"])
                .unwrap();
            assert_eq!(
                row["confirmed"],
                json!(req["recorded_value"] == row["location"])
            );
            let mut actual = row.clone();
            actual.as_object_mut().unwrap().remove("confirmed");
            assert_eq!(&actual, source);
        }
    }
    if let Some(pool) = contract.get("opening_toe_refinements") {
        expected_own_keys.insert("opening_toe_refinements".to_owned());
        let records = view["own"]["opening_toe_refinements"].as_array().unwrap();
        let expected = pool["by_side"][viewer_side].as_array().unwrap();
        assert_eq!(records.len(), expected.len());
        for (row, source) in records.iter().zip(expected) {
            let requirement = view["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == source["requirement_id"])
                .unwrap();
            assert_eq!(row["recorded_location"], requirement["recorded_value"]);
            assert_eq!(
                row["confirmed_current_toe_points"],
                if requirement["recorded_value"].is_null() {
                    Value::Null
                } else {
                    source["current_toe_points"].clone()
                }
            );
            let mut static_row = row.clone();
            static_row
                .as_object_mut()
                .unwrap()
                .remove("recorded_location");
            static_row
                .as_object_mut()
                .unwrap()
                .remove("confirmed_current_toe_points");
            assert_eq!(static_row, *source);
        }
    }
    if contract.get("opening_harbor").is_some() {
        expected_own_keys.insert("opening_harbor".to_owned());
        assert_eq!(view["own"]["opening_harbor"], contract["opening_harbor"]);
    }
    if contract.get("opening_rail_terminal").is_some() {
        expected_own_keys.insert("opening_rail_terminal".to_owned());
    }
    if matches!(
        expected_hotseat_view_schema(contract),
        "cna-local-hotseat-view/v14"
            | "cna-local-hotseat-view/v15"
            | "cna-local-hotseat-view/v16"
            | "cna-local-hotseat-view/v17"
            | "cna-local-hotseat-view/v18"
            | "cna-local-hotseat-view/v19"
            | "cna-local-hotseat-view/v20"
            | "cna-local-hotseat-view/v21"
            | "cna-local-hotseat-view/v22"
            | "cna-local-hotseat-view/v23"
            | "cna-local-hotseat-view/v24"
            | "cna-local-hotseat-view/v25"
            | "cna-local-hotseat-view/v26"
            | "cna-local-hotseat-view/v27"
            | "cna-local-hotseat-view/v28"
            | "cna-local-hotseat-view/v29"
            | "cna-local-hotseat-view/v30"
            | "cna-local-hotseat-view/v31"
            | "cna-local-hotseat-view/v32"
            | "cna-local-hotseat-view/v33"
            | "cna-local-hotseat-view/v34"
            | "cna-local-hotseat-view/v35"
            | "cna-local-hotseat-view/v36"
            | "cna-local-hotseat-view/v37"
            | "cna-local-hotseat-view/v38"
            | "cna-local-hotseat-view/v39"
            | "cna-local-hotseat-view/v40"
    ) {
        expected_own_keys.insert("fixed_units".to_owned());
    }
    assert_eq!(object_keys(&view["own"]), expected_own_keys);
    assert_eq!(
        object_keys(&view["opponent_readiness"]),
        ["required", "recorded", "complete"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );

    let own_contract_requirements = contract["side_inputs"][viewer_side]["requirements"]
        .as_array()
        .expect("own requirements exist in verified contract");
    let opponent_contract_requirements = contract["side_inputs"][other]["requirements"]
        .as_array()
        .expect("opponent requirements exist in verified contract");
    let own_contract_groups = contract["fixed_groups"]["by_side"][viewer_side]
        .as_array()
        .expect("own fixed groups exist in verified contract");
    let own_truck_splits = contract["first_line_truck_splits"]["allocations"]
        .as_array()
        .expect("verified first-line split list")
        .iter()
        .filter(|split| split["side"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let own_player_supply_groups = contract["player_supply_groups"]["groups"]
        .as_array()
        .expect("verified player supply group list")
        .iter()
        .filter(|group| group["owner"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let own_dummy_supply_groups = contract["opening_dummy_supply_groups"]["groups"]
        .as_array()
        .expect("verified opening dummy group list")
        .iter()
        .filter(|group| group["owner"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let expected_hq = contract["opening_headquarters"]["units"]
        .as_array()
        .expect("opening HQ projection list")
        .iter()
        .filter(|headquarters| headquarters["side"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let visible_hq = view["own"]["opening_headquarters"]
        .as_array()
        .expect("only own opening HQ projections are visible");
    assert_eq!(visible_hq.len(), expected_hq.len());
    for headquarters in expected_hq {
        let visible = visible_hq
            .iter()
            .find(|visible| visible["unit_id"] == headquarters["unit_id"])
            .expect("own HQ record is visible to its side");
        let mut expected_visible = headquarters.clone();
        let location = expected_visible
            .as_object_mut()
            .expect("opening HQ projection is an object")
            .remove("location_id")
            .expect("contract opening HQ location exists");
        expected_visible["location"] = location;
        assert_eq!(visible, &expected_visible);
    }
    let opponent_contract_groups = contract["fixed_groups"]["by_side"][other]
        .as_array()
        .expect("opponent fixed groups exist in verified contract");
    let own_requirements = view["own"]["requirements"]
        .as_array()
        .expect("side view includes own setup requirements");
    assert_eq!(
        own_requirements.len(),
        own_contract_requirements.len()
            + own_contract_groups.len()
            + own_truck_splits.len()
            + own_player_supply_groups.len()
            + own_dummy_supply_groups.len()
            + usize::from(contract.get("opening_organisation").is_some())
            + usize::from(viewer_side == "cw" && contract.get("opening_fleet").is_some())
            + if contract.get("opening_completion").is_some() {
                2
            } else {
                0
            }
            + contract["unattached_motorisation_pools"]["by_side"][viewer_side]
                .as_array()
                .map_or(0, Vec::len)
            + contract["remaining_motorisation_distributions"]["by_side"][viewer_side]
                .as_array()
                .map_or(0, Vec::len)
            + contract["opening_motorisation_distributions"]["by_side"][viewer_side]
                .as_array()
                .map_or(0, Vec::len)
            + contract["opening_motorisation"]["by_side"][viewer_side]
                .as_array()
                .map_or(0, Vec::len)
            + contract["supplemental_fixed_rosters"]["by_side"][viewer_side]
                .as_array()
                .map_or(0, Vec::len)
            + if viewer_side == "axis" {
                contract["axis_free_placements"]["requirements"]
                    .as_array()
                    .map_or(0, Vec::len)
                    + usize::from(contract.get("saharan_opening_placement").is_some())
            } else {
                contract["cw_free_placements"]["requirements"]
                    .as_array()
                    .map_or(0, Vec::len)
                    + contract["cairo_opening_placements"]["groups"]
                        .as_array()
                        .map_or(0, Vec::len)
                    + if contract.get("alexandria_opening_placements").is_some() {
                        2
                    } else {
                        0
                    }
            }
    );
    for requirement in own_contract_requirements {
        let id = requirement["id"].as_str().expect("own requirement ID");
        let visible = own_requirements
            .iter()
            .find(|visible| visible["id"].as_str() == Some(id))
            .expect("own requirement is visible to its side");
        assert!(visible["allowed_values"].as_array().is_some_and(|values| {
            values
                .iter()
                .any(|value| value.as_str() == requirement["location"]["id"].as_str())
        }));
        assert_eq!(
            object_keys(visible),
            ["id", "allowed_values", "recorded_value"]
                .into_iter()
                .map(str::to_owned)
                .collect()
        );
    }
    let own_groups = view["own"]["fixed_groups"]
        .as_array()
        .expect("side view includes own validated groups");
    assert_eq!(own_groups.len(), own_contract_groups.len());
    for group in own_contract_groups {
        let id = group["id"].as_str().expect("own fixed group ID");
        let visible = own_groups
            .iter()
            .find(|visible| visible["id"].as_str() == Some(id))
            .expect("own fixed group is visible to its side");
        assert_eq!(visible["location"], group["location"]["id"]);
        assert_eq!(visible["unit_ids"], group["unit_ids"]);
        let expected_attachments = group["attachments"]
            .as_array()
            .expect("verified attachment list")
            .iter()
            .map(|attachment| {
                json!({
                    "unit_id": attachment["unit_id"],
                    "attached_to": attachment["attached_to"],
                    "assigned_parent": attachment["assigned_parent"],
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(visible["attachments"], json!(expected_attachments));
        let expected_opening_relationships = group
            .get("opening_relationships")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let expected_starting_attachment_rule = group
            .get("starting_attachment_rule")
            .cloned()
            .unwrap_or(Value::Null);
        assert_eq!(
            visible["opening_relationships"],
            expected_opening_relationships
        );
        assert_eq!(
            visible["starting_attachment_rule"],
            expected_starting_attachment_rule
        );
        let mut visible_keys = BTreeSet::from([
            "id".to_owned(),
            "location".to_owned(),
            "unit_ids".to_owned(),
            "attachments".to_owned(),
            "opening_relationships".to_owned(),
            "starting_attachment_rule".to_owned(),
        ]);
        if matches!(
            expected_hotseat_view_schema(contract),
            "cna-local-hotseat-view/v16"
                | "cna-local-hotseat-view/v17"
                | "cna-local-hotseat-view/v18"
                | "cna-local-hotseat-view/v19"
                | "cna-local-hotseat-view/v20"
                | "cna-local-hotseat-view/v21"
                | "cna-local-hotseat-view/v22"
                | "cna-local-hotseat-view/v23"
                | "cna-local-hotseat-view/v24"
                | "cna-local-hotseat-view/v25"
                | "cna-local-hotseat-view/v26"
                | "cna-local-hotseat-view/v27"
                | "cna-local-hotseat-view/v28"
                | "cna-local-hotseat-view/v29"
                | "cna-local-hotseat-view/v30"
                | "cna-local-hotseat-view/v31"
                | "cna-local-hotseat-view/v32"
                | "cna-local-hotseat-view/v33"
                | "cna-local-hotseat-view/v34"
                | "cna-local-hotseat-view/v35"
                | "cna-local-hotseat-view/v36"
                | "cna-local-hotseat-view/v37"
                | "cna-local-hotseat-view/v38"
                | "cna-local-hotseat-view/v39"
                | "cna-local-hotseat-view/v40"
        ) {
            visible_keys.insert("location_kind".to_owned());
            assert_eq!(visible["location_kind"], group["location"]["kind"]);
            if group.get("oa_members").is_some() {
                visible_keys.insert("oa_members".to_owned());
                assert_eq!(visible["oa_members"], group["oa_members"]);
            }
        }
        assert_eq!(object_keys(visible), visible_keys);
    }
    let visible_splits = view["own"]["first_line_truck_splits"]
        .as_array()
        .expect("side view contains only own first-line splits");
    assert_eq!(visible_splits.len(), own_truck_splits.len());
    for split in own_truck_splits {
        let id = split["requirement_id"]
            .as_str()
            .expect("split requirement ID");
        let visible = visible_splits
            .iter()
            .find(|visible| visible["requirement_id"].as_str() == Some(id))
            .expect("own truck split is visible");
        assert_eq!(visible["group_id"], split["group_id"]);
        assert_eq!(visible["location"], split["location"]);
        assert_eq!(visible["recipients"].as_array().unwrap().len(), 2);
        assert_eq!(visible["choices"], split["choices"]);
        let requirement = own_requirements
            .iter()
            .find(|requirement| requirement["id"].as_str() == Some(id))
            .expect("truck split is a legal persisted setup requirement");
        assert_eq!(
            requirement["allowed_values"].as_array().unwrap().as_slice(),
            split["choices"]
                .as_array()
                .unwrap()
                .iter()
                .map(|choice| choice["value"].clone())
                .collect::<Vec<_>>()
        );
    }
    for group in &own_player_supply_groups {
        let id = group["requirement_id"]
            .as_str()
            .expect("player supply requirement ID");
        let distribution_options = group["distribution_options"]
            .as_array()
            .filter(|options| !options.is_empty());
        let allowed_values = distribution_options.unwrap_or_else(|| {
            group["location_options"]
                .as_array()
                .expect("player supply group has location choices")
        });
        let visible = own_requirements
            .iter()
            .find(|visible| visible["id"].as_str() == Some(id))
            .expect("own player supply choice is visible to its side");
        assert_eq!(visible["allowed_values"].as_array(), Some(allowed_values));
    }
    let visible_player_supply_groups = view["own"]["player_supply_groups"]
        .as_array()
        .expect("side view includes only own player-supply groups");
    assert_eq!(
        visible_player_supply_groups.len(),
        own_player_supply_groups.len()
    );
    for group in &own_player_supply_groups {
        let visible = visible_player_supply_groups
            .iter()
            .find(|visible| visible["requirement_id"] == group["requirement_id"])
            .expect("own player-supply group is visible");
        assert_eq!(visible["owner"], group["owner"]);
        assert_eq!(visible["count"], group["count"]);
        assert_eq!(visible["ammo_points"], group["ammo_points"]);
        assert_eq!(visible["fuel_points"], group["fuel_points"]);
        assert_eq!(visible["location_options"], group["location_options"]);
    }
    let visible_dummy_groups = view["own"]["opening_dummy_supply_groups"]
        .as_array()
        .expect("v11 view contains the owner-scoped dummy projection");
    assert_eq!(visible_dummy_groups.len(), own_dummy_supply_groups.len());
    for group in own_dummy_supply_groups {
        let visible = visible_dummy_groups
            .iter()
            .find(|visible| visible["requirement_id"] == group["requirement_id"])
            .expect("own dummy group is visible only to its owner");
        assert_eq!(visible["count"], 3);
        assert_eq!(visible["kind"], "dummy-supply-unit");
        assert_eq!(visible["non_spendable"], true);
        assert_eq!(visible["recorded_value"], Value::Null);
        assert_eq!(visible["marker_ids"], json!([]));
    }
    // The exact source-defined harbor was compared to its contract above.
    // Exclude only that public field from the secret scan; any duplicate
    // opponent-only location or identity elsewhere still fails.
    let mut private_scan = view.clone();
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_harbor");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("opening_toe");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("cairo_opening_placements");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("saharan_opening_placement");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("cw_free_placements");
    private_scan["own"]
        .as_object_mut()
        .unwrap()
        .remove("axis_free_placements");
    let serialized =
        serde_json::to_string(&private_scan).expect("serialize side view for redaction checks");
    let own_group_locations = own_groups
        .iter()
        .filter_map(|group| group["location"].as_str())
        .collect::<Vec<_>>();
    let public_map_feature_locations = contract
        .get("opening_rail_terminal")
        .and_then(|terminal| terminal.get("hex_id"))
        .and_then(Value::as_str)
        .into_iter()
        .collect::<Vec<_>>();
    let own_allowed_values = own_requirements
        .iter()
        .filter_map(|requirement| requirement["allowed_values"].as_array())
        .flat_map(|values| values.iter().filter_map(Value::as_str))
        .collect::<Vec<_>>();
    for requirement in opponent_contract_requirements {
        for secret in [
            requirement["id"].as_str().expect("opponent requirement ID"),
            requirement["unit_id"].as_str().expect("opponent unit ID"),
        ] {
            assert!(
                !serialized.contains(secret),
                "side-scoped view must not reveal opponent requirement or unit identity"
            );
        }
        let location = requirement["location"]["id"]
            .as_str()
            .expect("opponent requirement location");
        if !own_allowed_values.contains(&location)
            && !own_group_locations.contains(&location)
            && !public_map_feature_locations.contains(&location)
        {
            assert!(
                !serialized.contains(location),
                "side-scoped view must not reveal an opponent-only requirement location"
            );
        }
    }
    for group in opponent_contract_groups {
        assert!(
            !serialized.contains(group["id"].as_str().expect("opponent group ID")),
            "side-scoped view must not reveal opponent group identity"
        );
        let location = group["location"]["id"]
            .as_str()
            .expect("opponent group location");
        if !own_group_locations.contains(&location)
            && !own_allowed_values.contains(&location)
            && !public_map_feature_locations.contains(&location)
        {
            assert!(
                !serialized.contains(location),
                "side-scoped view must not reveal an opponent-only location"
            );
        }
        for unit in group["unit_ids"]
            .as_array()
            .expect("opponent group members")
        {
            assert!(
                !serialized.contains(unit.as_str().expect("opponent group member")),
                "side-scoped view must not reveal opponent group members"
            );
        }
    }
    let expected_own_units = persisted_initial_units
        .iter()
        .filter(|unit| unit["state"]["side"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let visible_own_units = view["own"]["initial_units"]
        .as_array()
        .expect("side view includes typed own initial units");
    assert_eq!(visible_own_units.len(), expected_own_units.len());
    let expected_opponent_units = persisted_initial_units
        .iter()
        .filter(|unit| unit["state"]["side"].as_str() == Some(other))
        .collect::<Vec<_>>();
    for unit in &expected_own_units {
        let unit_id = unit["state"]["runtime_id"]
            .as_str()
            .expect("own typed unit ID");
        let visible = visible_own_units
            .iter()
            .find(|visible| visible["unit_id"].as_str() == Some(unit_id))
            .expect("own typed unit is visible after reopen");
        assert_eq!(
            visible["location"],
            unit["state"]["location"]["location"]["id"]
        );
        assert_eq!(visible["side"], unit["state"]["side"]);
        assert_eq!(visible["nation"], unit["state"]["nation"]);
        assert_eq!(
            visible["current_toe_points"],
            unit["strength"]["current_toe_points"]
        );
        assert_eq!(
            visible["maximum_toe_points"],
            unit["characteristics"]["maximum_toe_points"]
        );
        assert_eq!(
            object_keys(visible),
            [
                "unit_id",
                "side",
                "nation",
                "location",
                "unit_type",
                "current_toe_points",
                "maximum_toe_points",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect()
        );
    }
    for unit in expected_opponent_units {
        let unit_id = unit["state"]["runtime_id"]
            .as_str()
            .expect("opponent typed unit ID");
        assert!(
            !serialized.contains(unit_id),
            "side-scoped view must not reveal opponent unit identity, location, or strength"
        );
    }
    let expected_own_supplies = persisted_initial_supplies
        .iter()
        .filter(|supply| supply["owner"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let visible_own_supplies = view["own"]["initial_supplies"]
        .as_array()
        .expect("side view includes typed opening supply stock");
    assert_eq!(visible_own_supplies.len(), expected_own_supplies.len());
    for supply in expected_own_supplies {
        let inventory_id = supply["inventory_id"]
            .as_str()
            .expect("typed stock identity");
        let visible = visible_own_supplies
            .iter()
            .find(|visible| visible["inventory_id"].as_str() == Some(inventory_id))
            .expect("own opening stock is visible after reopen");
        assert_eq!(visible["kind"], supply["kind"]);
        assert_eq!(visible["location"], supply["location"]);
        let is_holding_box =
            supply.get("location_kind").and_then(Value::as_str) == Some("holding-box");
        if is_holding_box {
            assert_eq!(visible["location_kind"], "holding-box");
        } else {
            assert!(visible.get("location_kind").is_none());
        }
        assert_eq!(visible["ammo_points"], supply["ammo_points"]);
        assert_eq!(visible["fuel_points"], supply["fuel_points"]);
        let mut expected_supply_keys = std::collections::BTreeSet::from([
            "inventory_id".to_owned(),
            "kind".to_owned(),
            "location".to_owned(),
            "ammo_points".to_owned(),
            "fuel_points".to_owned(),
        ]);
        if is_holding_box {
            expected_supply_keys.insert("location_kind".to_owned());
        }
        assert_eq!(object_keys(visible), expected_supply_keys);
    }
    for supply in persisted_initial_supplies
        .iter()
        .filter(|supply| supply["owner"].as_str() == Some(other))
    {
        assert!(
            !serialized.contains(supply["inventory_id"].as_str().expect("inventory ID")),
            "side-scoped view must not reveal the other side's supply identity"
        );
        let location = supply["location"].as_str().expect("stock location");
        let is_public_rail_terminal = contract
            .get("opening_rail_terminal")
            .and_then(|terminal| terminal["hex_id"].as_str())
            == Some(location);
        if !own_allowed_values.contains(&location)
            && !own_group_locations.contains(&location)
            && !is_public_rail_terminal
        {
            assert!(
                !serialized.contains(location),
                "side-scoped view must not reveal an opponent-only stock location"
            );
        }
    }
    let reserve_candidates = contract["conditional_opening_reserve_candidates"]
        .as_array()
        .expect("source-bound conditional reserve candidates");
    let expected_own_candidates = reserve_candidates
        .iter()
        .filter(|candidate| candidate["owner"].as_str() == Some(viewer_side))
        .collect::<Vec<_>>();
    let visible_own_candidates = view["own"]["conditional_opening_reserve_candidates"]
        .as_array()
        .expect("view contains the authorized side's conditional reserve only");
    assert_eq!(visible_own_candidates.len(), expected_own_candidates.len());
    for candidate in expected_own_candidates {
        let visible = visible_own_candidates
            .iter()
            .find(|visible| visible["candidate_id"] == candidate["candidate_id"])
            .expect("authorized side's candidate is visible");
        let mut expected = candidate.clone();
        expected
            .as_object_mut()
            .expect("reserve candidate object")
            .remove("schema_version");
        assert_eq!(*visible, expected);
        assert_eq!(visible["active"], false);
        assert_eq!(visible["selected_alternative"], Value::Null);
    }
    for candidate in reserve_candidates
        .iter()
        .filter(|candidate| candidate["owner"].as_str() == Some(other))
    {
        let public_scenario_sha256 = contract["opening_rail_terminal"]["source"]["scenario_sha256"]
            .as_str()
            .expect("the current public rail fact binds the shared scenario bytes");
        assert_eq!(
            candidate["source"]["scenario_sha256"], public_scenario_sha256,
            "the opponent reserve is bound to the same public scenario identity"
        );
        for protected in [
            candidate["candidate_id"].as_str().unwrap(),
            candidate["location"]["hex_id"].as_str().unwrap(),
            candidate["equipment_model"].as_str().unwrap(),
        ] {
            assert!(
                !serialized.contains(protected),
                "side view must not disclose the other side's reserve details"
            );
        }
        for identity in candidate["recipient_identities"]
            .as_array()
            .expect("source-verified recipient identities")
        {
            assert!(
                !serialized.contains(identity["unit_id"].as_str().expect("unit identity")),
                "side view must not disclose an opponent recipient identity"
            );
            assert!(
                !serialized.contains(identity["location_id"].as_str().expect("opening hex")),
                "side view must not disclose an opponent recipient location"
            );
        }
    }
    assert!(view["opponent_readiness"]["required"].as_u64().is_some());
    assert!(view["opponent_readiness"]["recorded"].as_u64().is_some());
    assert_eq!(
        view["opponent_readiness"]["complete"].as_bool(),
        Some(false)
    );
    view
}

fn validate_client_hotseat_view(root: &Path, output: &str, viewer_side: &str) -> Value {
    let parsed = run_client_hotseat_view_parser(root, output, viewer_side);
    assert!(
        parsed.status.success(),
        "client parser rejected compiled view: {}",
        String::from_utf8_lossy(&parsed.stderr)
    );
    serde_json::from_slice(&parsed.stdout).expect("client parser returns normalized JSON")
}

fn run_client_hotseat_view_parser(
    root: &Path,
    output: &str,
    viewer_side: &str,
) -> std::process::Output {
    let module_path = serde_json::to_string(
        &root
            .join("client/src/hotseat-side-view-parser.js")
            .to_string_lossy()
            .to_string(),
    )
    .expect("encode client parser path for Node");
    let script = format!(
        "import {{ pathToFileURL }} from 'node:url';\
         const {{ parseHotseatSideView }} = await import(pathToFileURL({module_path}).href);\
         let input = ''; for await (const chunk of process.stdin) input += chunk;\
         const parsed = parseHotseatSideView(JSON.parse(input), {viewer_side:?});\
         process.stdout.write(JSON.stringify(parsed));"
    );
    let mut child = Command::new("node")
        .arg("--input-type=module")
        .arg("-e")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Node is available in the locked client CI job");
    child
        .stdin
        .take()
        .expect("Node parser has stdin")
        .write_all(output.as_bytes())
        .expect("send compiled view to client parser");
    child
        .wait_with_output()
        .expect("wait for client parser process")
}

fn prepare_client_hotseat_command(
    root: &Path,
    output: &str,
    viewer_side: &str,
    requirement_id: &str,
    value: &str,
    request_id: &str,
) -> Value {
    let module_path = serde_json::to_string(
        &root
            .join("client/src/hotseat-side-view-parser.js")
            .to_string_lossy()
            .to_string(),
    )
    .expect("encode client parser path for Node");
    let script = format!(
        "import {{ pathToFileURL }} from 'node:url';\
         const {{ parseHotseatSideView, prepareFirstLineTruckCommand }} = await import(pathToFileURL({module_path}).href);\
         let input = ''; for await (const chunk of process.stdin) input += chunk;\
         const parsed = parseHotseatSideView(JSON.parse(input), {viewer_side:?});\
         const command = prepareFirstLineTruckCommand(parsed, {viewer_side:?}, {requirement_id:?}, {value:?}, {request_id:?});\
         process.stdout.write(JSON.stringify(command));"
    );
    let mut child = Command::new("node")
        .arg("--input-type=module")
        .arg("-e")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Node is available in the locked client CI job");
    child
        .stdin
        .take()
        .expect("client command builder has stdin")
        .write_all(output.as_bytes())
        .expect("send compiled side view to client command builder");
    let result = child
        .wait_with_output()
        .expect("wait for client command builder");
    assert!(
        result.status.success(),
        "client command builder rejected compiled view: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).expect("client command builder emits JSON")
}

struct MultiSelection {
    scenario: String,
    side: String,
    requirements: Vec<SelectionRequirement>,
    deployment_row_count: usize,
    uninterpreted_row_count: usize,
}

struct HotseatRequirement {
    id: String,
    side: String,
    value: String,
}

struct HotseatGroupRequirement {
    id: String,
    side: String,
    value: String,
    unit_ids: Vec<String>,
}

struct HotseatGroupSelection {
    scenario: String,
    mode: String,
    other_scenario: String,
    contract_path: PathBuf,
    group: HotseatGroupRequirement,
}

struct HotseatSelection {
    scenario: String,
    other_scenario: String,
    mode: String,
    requirements: Vec<HotseatRequirement>,
    initial_supplies: Vec<Value>,
    conditional_reserve_candidates: Vec<Value>,
    scheduled_arrivals: Vec<Value>,
}

fn produce_first_public_hotseat(root: &Path, output: &Path) -> HotseatSelection {
    produce_public_hotseat(root, output, None)
}

fn produce_public_hotseat(
    root: &Path,
    output: &Path,
    required_scenario: Option<&str>,
) -> HotseatSelection {
    produce_public_hotseat_version(root, output, required_scenario, false)
}
fn produce_public_hotseat_version(
    root: &Path,
    output: &Path,
    required_scenario: Option<&str>,
    effective: bool,
) -> HotseatSelection {
    let catalog: Value = serde_json::from_slice(
        &fs::read(root.join("docs/data/scenario-manifest.json")).expect("read scenario catalog"),
    )
    .expect("parse scenario catalog");
    let interpreter = venv_python(root);
    let verifier = root.join("scripts/setup_contract.py");
    let scenarios = catalog["scenarios"]
        .as_array()
        .expect("scenario catalog array");

    for scenario in scenarios {
        let Some(scenario_id) = scenario["id"].as_str() else {
            continue;
        };
        if required_scenario.is_some_and(|required| required != scenario_id) {
            continue;
        }
        if ["axis", "cw"].iter().any(|side| {
            scenario["block_provenance"]["sides"][side]["deployments"].as_str() != Some(scenario_id)
        }) {
            continue;
        }
        let mut command = Command::new(&interpreter);
        command
            .current_dir(root.join("vendor/cna"))
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .arg(&verifier)
            .arg("produce-hotseat");
        if !effective {
            command.arg("--historical-v37");
        }
        let command = command
            .arg("--scenario")
            .arg(scenario_id)
            .arg("--mode")
            .arg("land-only")
            .arg("--out")
            .arg(output)
            .output()
            .expect("run public hotseat-contract producer");
        if !command.status.success() {
            continue;
        }
        let contract: Value =
            serde_json::from_slice(&fs::read(output).expect("read produced hotseat contract"))
                .expect("parse hotseat contract");
        let resolved = Command::new(&interpreter)
            .current_dir(root.join("vendor/cna"))
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .arg(&verifier)
            .arg("verify-hotseat")
            .arg("--scenario")
            .arg(scenario_id)
            .arg("--mode")
            .arg("land-only")
            .arg("--contract")
            .arg(output)
            .arg("--resolve-map-cells")
            .arg("--json")
            .output()
            .expect("resolve current verified hotseat contract");
        if !resolved.status.success() {
            continue;
        }
        let resolved: Value =
            serde_json::from_slice(&resolved.stdout).expect("parse resolved hotseat contract");
        let initial_supplies = resolved["initial_supplies"]["units"]
            .as_array()
            .expect("typed initial supply array")
            .clone();
        let conditional_reserve_candidates = contract["conditional_opening_reserve_candidates"]
            .as_array()
            .expect("conditional reserve candidates")
            .clone();
        let scheduled_arrivals = resolved["scheduled_opening_arrivals"]["events"]
            .as_array()
            .expect("verified schedule arrival projection")
            .clone();
        if initial_supplies.is_empty() || conditional_reserve_candidates.is_empty() {
            continue;
        }
        let expected_supply_count = if scenario_id == "scenario:grazianis-offensive" {
            21
        } else {
            6
        };
        assert_eq!(initial_supplies.len(), expected_supply_count);
        let mut requirements = Vec::new();
        for side in ["axis", "cw"] {
            for requirement in contract["side_inputs"][side]["requirements"]
                .as_array()
                .expect("side requirements array")
            {
                requirements.push(HotseatRequirement {
                    id: requirement["id"]
                        .as_str()
                        .expect("requirement ID")
                        .to_owned(),
                    side: side.to_owned(),
                    value: requirement["location"]["id"]
                        .as_str()
                        .expect("fixed location")
                        .to_owned(),
                });
            }
        }
        assert!(
            requirements
                .iter()
                .any(|requirement| requirement.side == "axis")
        );
        assert!(
            requirements
                .iter()
                .any(|requirement| requirement.side == "cw")
        );
        let other_scenario = scenarios
            .iter()
            .filter_map(|item| item["id"].as_str())
            .find(|candidate| *candidate != scenario_id)
            .expect("catalog has a second scenario")
            .to_owned();
        return HotseatSelection {
            scenario: scenario_id.to_owned(),
            other_scenario,
            mode: "land-only".to_owned(),
            requirements,
            initial_supplies,
            conditional_reserve_candidates,
            scheduled_arrivals,
        };
    }
    panic!("the validated public catalog has no compatible direct two-side selection");
}

fn produce_first_public_inherited_hotseat(
    root: &Path,
    output: &Path,
) -> (HotseatSelection, String) {
    let catalog: Value = serde_json::from_slice(
        &fs::read(root.join("docs/data/scenario-manifest.json")).expect("read scenario catalog"),
    )
    .expect("parse scenario catalog");
    let interpreter = venv_python(root);
    let verifier = root.join("scripts/setup_contract.py");
    let scenarios = catalog["scenarios"]
        .as_array()
        .expect("scenario catalog array");

    for scenario in scenarios {
        let (Some(scenario_id), Some(parent_id)) =
            (scenario["id"].as_str(), scenario["parent_id"].as_str())
        else {
            continue;
        };
        let Some(parent) = scenarios
            .iter()
            .find(|candidate| candidate["id"].as_str() == Some(parent_id))
        else {
            continue;
        };
        let direct_chain = scenario["inheritance_chain"]
            .as_array()
            .is_some_and(|chain| {
                chain.len() == 2
                    && chain[0].as_str() == Some(parent_id)
                    && chain[1].as_str() == Some(scenario_id)
            });
        let parent_is_root = parent["parent_id"].is_null()
            && parent["inheritance_chain"]
                .as_array()
                .is_some_and(|chain| chain.len() == 1 && chain[0].as_str() == Some(parent_id));
        if !direct_chain
            || !parent_is_root
            || ["axis", "cw"].iter().any(|side| {
                scenario["block_provenance"]["sides"][side]["deployments"].as_str()
                    != Some(parent_id)
            })
        {
            continue;
        }
        let child_source: Value = serde_json::from_slice(
            &fs::read(
                root.join("vendor/cna")
                    .join(scenario["source_file"].as_str().expect("child source path")),
            )
            .expect("read child source"),
        )
        .expect("parse child source");
        let setup_note = child_source["notes"].as_array().is_some_and(|notes| {
            notes.iter().filter_map(Value::as_str).any(|note| {
                let note = note.to_ascii_lowercase();
                ["set up", "setup", "deployment", "forces"]
                    .iter()
                    .any(|term| note.contains(term))
            })
        });
        if child_source["extends"].as_str() != Some(parent_id)
            || child_source.get("sides").is_some()
            || child_source["start"] != parent["scenario"]["start"]
            || setup_note
        {
            continue;
        }

        let command = Command::new(&interpreter)
            .current_dir(root.join("vendor/cna"))
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .arg(&verifier)
            .arg("produce-hotseat")
            .arg("--historical-v37")
            .arg("--scenario")
            .arg(scenario_id)
            .arg("--mode")
            .arg("land-only")
            .arg("--out")
            .arg(output)
            .output()
            .expect("run inherited hotseat-contract producer");
        if !command.status.success() {
            continue;
        }
        let contract: Value =
            serde_json::from_slice(&fs::read(output).expect("read inherited contract"))
                .expect("parse inherited hotseat contract");
        let mut requirements = Vec::new();
        let mut inherited_requirement_id = None;
        for side in ["axis", "cw"] {
            let side_contract = &contract["side_inputs"][side];
            if side_contract["coverage"]["kind"] != "inherited-fixed-single-unit-rows"
                || side_contract["coverage"]["inherited_block"]["scenario_id"] != parent_id
            {
                continue;
            }
            for requirement in side_contract["requirements"]
                .as_array()
                .expect("inherited side requirements")
            {
                let id = requirement["id"].as_str().expect("requirement ID");
                let requirement_side = requirement["side"].as_str().expect("requirement side");
                if requirement_side == "cw" && inherited_requirement_id.is_none() {
                    inherited_requirement_id = Some(id.to_owned());
                }
                requirements.push(HotseatRequirement {
                    id: id.to_owned(),
                    side: requirement_side.to_owned(),
                    value: requirement["location"]["id"]
                        .as_str()
                        .expect("fixed requirement location")
                        .to_owned(),
                });
            }
        }
        let Some(inherited_requirement_id) = inherited_requirement_id else {
            continue;
        };
        let other_scenario = scenarios
            .iter()
            .filter_map(|item| item["id"].as_str())
            .find(|candidate| *candidate != scenario_id)
            .expect("catalog has another scenario")
            .to_owned();
        return (
            HotseatSelection {
                scenario: scenario_id.to_owned(),
                other_scenario,
                mode: "land-only".to_owned(),
                requirements,
                initial_supplies: Vec::new(),
                conditional_reserve_candidates: Vec::new(),
                scheduled_arrivals: Vec::new(),
            },
            inherited_requirement_id,
        );
    }
    panic!("validated catalog has no supported direct-parent fixed opening row");
}

fn produce_first_public_hotseat_group(root: &Path, output_dir: &Path) -> HotseatGroupSelection {
    let catalog: Value = serde_json::from_slice(
        &fs::read(root.join("docs/data/scenario-manifest.json")).expect("read scenario catalog"),
    )
    .expect("parse scenario catalog");
    let interpreter = venv_python(root);
    let verifier = root.join("scripts/setup_contract.py");
    let scenarios = catalog["scenarios"]
        .as_array()
        .expect("scenario catalog array");

    for (index, scenario) in scenarios.iter().enumerate() {
        let Some(scenario_id) = scenario["id"].as_str() else {
            continue;
        };
        if ["axis", "cw"].iter().any(|side| {
            scenario["block_provenance"]["sides"][side]["deployments"].as_str() != Some(scenario_id)
        }) {
            continue;
        }
        let contract_path = output_dir.join(format!("hotseat-group-{index}.json"));
        let command = Command::new(&interpreter)
            .current_dir(root.join("vendor/cna"))
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .arg(&verifier)
            .arg("produce-hotseat")
            .arg("--historical-v37")
            .arg("--scenario")
            .arg(scenario_id)
            .arg("--mode")
            .arg("land-only")
            .arg("--out")
            .arg(&contract_path)
            .output()
            .expect("run public hotseat group producer");
        if !command.status.success() {
            continue;
        }
        let contract: Value = serde_json::from_slice(
            &fs::read(&contract_path).expect("read produced hotseat contract"),
        )
        .expect("parse hotseat contract");
        for side in ["axis", "cw"] {
            let Some(groups) = contract["fixed_groups"]["by_side"][side].as_array() else {
                continue;
            };
            let Some(group) = groups.first() else {
                continue;
            };
            let unit_ids = group["unit_ids"]
                .as_array()
                .expect("group member list")
                .iter()
                .map(|unit| unit.as_str().expect("unit ID").to_owned())
                .collect::<Vec<_>>();
            assert!(unit_ids.len() >= 2);
            let other_scenario = scenarios
                .iter()
                .filter_map(|item| item["id"].as_str())
                .find(|candidate| *candidate != scenario_id)
                .expect("catalog has a second scenario")
                .to_owned();
            return HotseatGroupSelection {
                scenario: scenario_id.to_owned(),
                mode: "land-only".to_owned(),
                other_scenario,
                contract_path,
                group: HotseatGroupRequirement {
                    id: group["id"]
                        .as_str()
                        .expect("group requirement ID")
                        .to_owned(),
                    side: side.to_owned(),
                    value: group["location"]["id"]
                        .as_str()
                        .expect("group fixed location")
                        .to_owned(),
                    unit_ids,
                },
            };
        }
    }
    panic!("the validated catalog has no eligible fixed multi-unit row group");
}

fn produce_first_public_multi_row_selection(root: &Path, output: &Path) -> MultiSelection {
    let catalog: Value = serde_json::from_slice(
        &fs::read(root.join("docs/data/scenario-manifest.json")).expect("read scenario catalog"),
    )
    .expect("parse scenario catalog");
    let interpreter = venv_python(root);
    let verifier = root.join("scripts/setup_contract.py");

    for scenario in catalog["scenarios"]
        .as_array()
        .expect("scenario catalog array")
    {
        let Some(scenario_id) = scenario["id"].as_str() else {
            continue;
        };
        for side in ["axis", "cw"] {
            if scenario["block_provenance"]["sides"][side]["deployments"].as_str()
                != Some(scenario_id)
            {
                continue;
            }
            let command = Command::new(&interpreter)
                .current_dir(root.join("vendor/cna"))
                .env_remove("PYTHONPATH")
                .env_remove("PYTHONHOME")
                .arg(&verifier)
                .arg("produce-selection")
                .arg("--scenario")
                .arg(scenario_id)
                .arg("--side")
                .arg(side)
                .arg("--out")
                .arg(output)
                .output()
                .expect("run public selection-contract producer");
            if !command.status.success() {
                continue;
            }
            let contract: Value = serde_json::from_slice(
                &fs::read(output).expect("read produced selection contract"),
            )
            .expect("parse selection contract");
            return MultiSelection {
                scenario: scenario_id.to_owned(),
                side: side.to_owned(),
                requirements: contract["requirements"]
                    .as_array()
                    .expect("requirements array")
                    .iter()
                    .map(|requirement| SelectionRequirement {
                        id: requirement["id"]
                            .as_str()
                            .expect("requirement ID")
                            .to_owned(),
                        unit: requirement["unit_id"].as_str().expect("unit ID").to_owned(),
                        value: requirement["location"]["id"]
                            .as_str()
                            .expect("fixed location")
                            .to_owned(),
                    })
                    .collect(),
                deployment_row_count: contract["coverage"]["deployment_row_count"]
                    .as_u64()
                    .and_then(|value| usize::try_from(value).ok())
                    .expect("deployment row count"),
                uninterpreted_row_count: contract["coverage"]["uninterpreted_row_indexes"]
                    .as_array()
                    .expect("uninterpreted rows")
                    .len(),
            };
        }
    }
    panic!("the validated public catalog has no direct selection with two supported rows");
}

fn initialised_has_all_requirements(output: &str, selection: &MultiSelection) -> bool {
    selection.requirements.iter().all(|requirement| {
        output.contains(&format!(
            "id={} unit={} fixed_location={}",
            requirement.id, requirement.unit, requirement.value
        ))
    })
}

fn produce_first_public_supported_contract(root: &Path, output: &Path) -> Selection {
    let catalog: Value = serde_json::from_slice(
        &fs::read(root.join("docs/data/scenario-manifest.json")).expect("read scenario catalog"),
    )
    .expect("parse scenario catalog");
    let interpreter = venv_python(root);
    let verifier = root.join("scripts/setup_contract.py");

    for scenario in catalog["scenarios"]
        .as_array()
        .expect("scenario catalog array")
    {
        let Some(scenario_id) = scenario["id"].as_str() else {
            continue;
        };
        for side in ["axis", "cw"] {
            if scenario["block_provenance"]["sides"][side]["deployments"].as_str()
                != Some(scenario_id)
            {
                continue;
            }
            let Some(rows) = scenario["scenario"]["sides"][side]["deployments"].as_array() else {
                continue;
            };
            for (index, row) in rows.iter().enumerate() {
                if !is_supported_source_shape(row) {
                    continue;
                }
                let command = Command::new(&interpreter)
                    .current_dir(root.join("vendor/cna"))
                    .env_remove("PYTHONPATH")
                    .env_remove("PYTHONHOME")
                    .arg(&verifier)
                    .arg("produce")
                    .arg("--scenario")
                    .arg(scenario_id)
                    .arg("--side")
                    .arg(side)
                    .arg("--deployment-index")
                    .arg(index.to_string())
                    .arg("--out")
                    .arg(output)
                    .output()
                    .expect("run public setup-contract producer");
                if !command.status.success() {
                    continue;
                }
                let contract: Value =
                    serde_json::from_slice(&fs::read(output).expect("read produced contract"))
                        .expect("parse produced contract");
                return Selection {
                    scenario: scenario_id.to_owned(),
                    side: side.to_owned(),
                    index,
                    unit: contract["requirements"][0]["unit_id"]
                        .as_str()
                        .expect("typed unit ID")
                        .to_owned(),
                    value: contract["requirements"][0]["location"]["id"]
                        .as_str()
                        .expect("fixed hex ID")
                        .to_owned(),
                };
            }
        }
    }
    panic!("the pinned public scenario catalog has no supported direct fixed-placement row");
}

fn produce_hotseat_from_commit(
    root: &Path,
    temporary: &TestDirectory,
    commit: &str,
    output: &Path,
) -> Value {
    let archive_path = temporary.path().join("historical-producer.tar");
    let historical_root = temporary.path().join("historical-producer");
    fs::create_dir_all(&historical_root).expect("create historical producer directory");

    let archive = Command::new("git")
        .current_dir(root)
        .args(["archive", "--format=tar", commit])
        .output()
        .expect("archive the exact historical producer commit");
    assert_success(&archive, "archive exact historical hotseat producer");
    fs::write(&archive_path, archive.stdout).expect("write historical producer archive");

    let python = venv_python(root);
    let extraction = Command::new(&python)
        .arg("-c")
        .arg(
            "import sys, tarfile; tarfile.open(sys.argv[1], 'r:').extractall(sys.argv[2], filter='data')",
        )
        .arg(&archive_path)
        .arg(&historical_root)
        .output()
        .expect("extract exact historical producer source");
    assert_success(&extraction, "extract exact historical hotseat producer");

    let produced = Command::new(&python)
        .current_dir(historical_root.join("vendor/cna"))
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .arg(historical_root.join("scripts/setup_contract.py"))
        .args([
            "produce-hotseat",
            "--scenario",
            "scenario:grazianis-offensive",
            "--mode",
            "land-only",
            "--out",
        ])
        .arg(output)
        .output()
        .expect("run exact historical hotseat producer");
    assert_success(&produced, "produce contract with exact historical source");

    serde_json::from_slice(&fs::read(output).expect("read historical hotseat contract"))
        .expect("parse historical hotseat contract")
}

fn json_difference_paths(left: &Value, right: &Value) -> Vec<String> {
    fn collect(path: &str, left: &Value, right: &Value, differences: &mut Vec<String>) {
        match (left.as_object(), right.as_object()) {
            (Some(left), Some(right)) => {
                let keys = left
                    .keys()
                    .chain(right.keys())
                    .cloned()
                    .collect::<BTreeSet<_>>();
                for key in keys {
                    let child = format!("{path}[{key:?}]");
                    match (left.get(&key), right.get(&key)) {
                        (Some(left), Some(right)) => collect(&child, left, right, differences),
                        _ => differences.push(child),
                    }
                }
            }
            (Some(_), None) | (None, Some(_)) => differences.push(path.to_owned()),
            _ => match (left.as_array(), right.as_array()) {
                (Some(left), Some(right)) => {
                    if left.len() != right.len() {
                        differences.push(format!("{path}.length"));
                    }
                    for (index, (left, right)) in left.iter().zip(right).enumerate() {
                        collect(&format!("{path}[{index}]"), left, right, differences);
                    }
                }
                _ if left != right => differences.push(path.to_owned()),
                _ => {}
            },
        }
    }

    let mut differences = Vec::new();
    collect("$", left, right, &mut differences);
    differences
}

fn is_supported_source_shape(row: &Value) -> bool {
    row["placement"]["hexes"]
        .as_array()
        .is_some_and(|hexes| hexes.len() == 1)
        && row["units"]
            .as_array()
            .is_some_and(|units| units.len() == 1 && units[0]["unit"].is_string())
}

#[cfg(windows)]
fn venv_python(root: &Path) -> PathBuf {
    std::env::var_os("CNA_TEST_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".venv/Scripts/python.exe"))
}

#[cfg(not(windows))]
fn venv_python(root: &Path) -> PathBuf {
    std::env::var_os("CNA_TEST_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".venv/bin/python"))
}

fn invoke(
    save_dir: &Path,
    contract: &Path,
    selection: &Selection,
    action: &str,
    command_args: &[String],
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cna-headless"))
        .args(["session", action, "--save-dir"])
        .arg(save_dir)
        .arg("--contract")
        .arg(contract)
        .args([
            "--scenario",
            selection.scenario.as_str(),
            "--side",
            selection.side.as_str(),
        ])
        .arg("--deployment-index")
        .arg(selection.index.to_string())
        .args(command_args)
        .output()
        .expect("run compiled source-bound session command")
}

fn invoke_hotseat(
    save_dir: &Path,
    contract: &Path,
    selection: &HotseatSelection,
    action: &str,
    command_args: &[String],
) -> Output {
    invoke_hotseat_with_identity(
        save_dir,
        contract,
        action,
        &selection.scenario,
        &selection.mode,
        command_args,
    )
}

fn invoke_hotseat_with_identity(
    save_dir: &Path,
    contract: &Path,
    action: &str,
    scenario: &str,
    mode: &str,
    command_args: &[String],
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cna-headless"))
        .args(["session", action, "--save-dir"])
        .arg(save_dir)
        .arg("--contract")
        .arg(contract)
        .args(["--scenario", scenario, "--mode", mode])
        .args(command_args)
        .output()
        .expect("run compiled two-side hotseat session command")
}

fn invoke_selection(
    save_dir: &Path,
    contract: &Path,
    selection: &MultiSelection,
    action: &str,
    command_args: &[String],
) -> Output {
    invoke_selection_with_identity(
        save_dir,
        contract,
        action,
        &selection.scenario,
        &selection.side,
        command_args,
    )
}

fn invoke_selection_with_identity(
    save_dir: &Path,
    contract: &Path,
    action: &str,
    scenario: &str,
    side: &str,
    command_args: &[String],
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cna-headless"))
        .args(["session", action, "--save-dir"])
        .arg(save_dir)
        .arg("--contract")
        .arg(contract)
        .args(["--scenario", scenario, "--side", side])
        .args(command_args)
        .output()
        .expect("run compiled source-bound selection command")
}

fn record_arguments(request: &str, version: u64, actor: &str, value: &str) -> Vec<String> {
    [
        "--request-id".to_owned(),
        request.to_owned(),
        "--expected-version".to_owned(),
        version.to_string(),
        "--actor".to_owned(),
        actor.to_owned(),
        "--value".to_owned(),
        value.to_owned(),
    ]
    .into()
}

fn selection_record_arguments(
    requirement: &SelectionRequirement,
    request: &str,
    version: u64,
    actor: &str,
    value: &str,
) -> Vec<String> {
    [
        "--requirement-id".to_owned(),
        requirement.id.clone(),
        "--request-id".to_owned(),
        request.to_owned(),
        "--expected-version".to_owned(),
        version.to_string(),
        "--actor".to_owned(),
        actor.to_owned(),
        "--value".to_owned(),
        value.to_owned(),
    ]
    .into()
}

fn hotseat_record_arguments(
    requirement: &HotseatRequirement,
    request: &str,
    version: u64,
    actor: &str,
    value: &str,
) -> Vec<String> {
    [
        "--requirement-id".to_owned(),
        requirement.id.clone(),
        "--request-id".to_owned(),
        request.to_owned(),
        "--expected-version".to_owned(),
        version.to_string(),
        "--actor".to_owned(),
        actor.to_owned(),
        "--value".to_owned(),
        value.to_owned(),
    ]
    .into()
}

fn start_arguments(request: &str, version: u64) -> Vec<String> {
    [
        "--request-id".to_owned(),
        request.to_owned(),
        "--expected-version".to_owned(),
        version.to_string(),
    ]
    .into()
}

fn viewer_side_arguments(side: &str) -> Vec<String> {
    ["--viewer-side".to_owned(), side.to_owned()].into()
}

fn other_side(side: &str) -> &'static str {
    if side == "axis" { "cw" } else { "axis" }
}

fn refresh_hotseat_contract_digest(contract: &mut Value) {
    let object = contract
        .as_object_mut()
        .expect("hotseat contract is a JSON object");
    object.remove("contract_sha256");
    let digest = canonical_state_hash(contract).expect("rehash edited contract");
    contract["contract_sha256"] = Value::String(
        digest
            .strip_prefix("sha256:")
            .expect("canonical hash has a SHA-256 prefix")
            .to_owned(),
    );
}

fn expected_hotseat_view_schema(contract: &Value) -> &'static str {
    if contract["opening_unit_materialization"]["schema_version"] == 2 {
        return "cna-local-hotseat-view/v37";
    }
    if contract.get("opening_fleet").is_some() {
        return "cna-local-hotseat-view/v36";
    }
    if contract.get("opening_capabilities").is_some() {
        return "cna-local-hotseat-view/v35";
    }
    if contract.get("opening_logistics").is_some() {
        return "cna-local-hotseat-view/v34";
    }
    if contract.get("opening_organisation").is_some() {
        return "cna-local-hotseat-view/v33";
    }
    if contract.get("opening_unit_registry").is_some() {
        return "cna-local-hotseat-view/v32";
    }
    if contract.get("opening_completion").is_some() {
        return "cna-local-hotseat-view/v31";
    }
    if contract.get("unattached_motorisation_pools").is_some() {
        return "cna-local-hotseat-view/v30";
    }
    if contract
        .get("remaining_motorisation_distributions")
        .is_some()
    {
        return "cna-local-hotseat-view/v29";
    }
    if contract.get("opening_motorisation_distributions").is_some() {
        return "cna-local-hotseat-view/v28";
    }
    if contract.get("opening_motorisation").is_some() {
        return "cna-local-hotseat-view/v27";
    }
    if contract.get("opening_toe_refinements").is_some() {
        return "cna-local-hotseat-view/v26";
    }
    if contract.get("opening_toe").is_some() {
        return "cna-local-hotseat-view/v25";
    }
    if contract.get("supplemental_fixed_rosters").is_some() {
        return "cna-local-hotseat-view/v24";
    }
    if contract.get("alexandria_opening_placements").is_some() {
        return "cna-local-hotseat-view/v23";
    }
    if contract.get("cairo_opening_placements").is_some() {
        return "cna-local-hotseat-view/v22";
    }
    if contract.get("saharan_opening_placement").is_some() {
        return "cna-local-hotseat-view/v21";
    }
    if contract.get("cw_free_placements").is_some() {
        return "cna-local-hotseat-view/v20";
    }
    if contract.get("axis_free_placements").is_some() {
        return "cna-local-hotseat-view/v19";
    }
    if contract.get("opening_harbor").is_some() {
        return "cna-local-hotseat-view/v18";
    }
    if ["axis", "cw"].iter().any(|side| {
        contract["fixed_groups"]["by_side"][side]
            .as_array()
            .is_some_and(|groups| {
                groups.iter().any(|group| {
                    group["location"]["kind"] == "fixed-hex" && group.get("oa_members").is_some()
                })
            })
    }) {
        return "cna-local-hotseat-view/v17";
    }
    if contract["fixed_groups"]["by_side"]["axis"]
        .as_array()
        .is_some_and(|groups| {
            groups
                .iter()
                .any(|group| group["location"]["kind"] == "holding-box")
        })
    {
        return "cna-local-hotseat-view/v16";
    }
    if contract["fixed_groups"]["schema_version"].as_u64() == Some(2) {
        let has_fixed_box = contract["side_inputs"].as_object().is_some_and(|sides| {
            sides.values().any(|side| {
                side["requirements"].as_array().is_some_and(|requirements| {
                    requirements
                        .iter()
                        .any(|requirement| requirement["location"]["kind"] == "holding-box")
                })
            })
        });
        return if has_fixed_box {
            "cna-local-hotseat-view/v15"
        } else {
            "cna-local-hotseat-view/v14"
        };
    }
    if contract.get("opening_rail_terminal").is_some() {
        return "cna-local-hotseat-view/v12";
    }
    let has_dummy_supply_groups = contract
        .get("opening_dummy_supply_groups")
        .and_then(|projection| projection.get("groups"))
        .and_then(Value::as_array)
        .is_some_and(|groups| !groups.is_empty());
    if has_dummy_supply_groups {
        "cna-local-hotseat-view/v11"
    } else {
        "cna-local-hotseat-view/v10"
    }
}

fn remove_opening_dummy_and_rail_extensions(contract: &mut Value) {
    contract
        .as_object_mut()
        .expect("legacy hotseat contract is an object")
        .remove("opening_dummy_supply_groups");
    contract
        .as_object_mut()
        .expect("legacy hotseat contract is an object")
        .remove("opening_rail_terminal");
    remove_axis_dump_supply_group_extensions(contract);
    remove_new_axis_attachment_group_extensions(contract);
}

fn remove_opening_rail_terminal_extension(contract: &mut Value) {
    contract
        .as_object_mut()
        .expect("legacy hotseat contract is an object")
        .remove("opening_rail_terminal");
    remove_axis_dump_supply_group_extensions(contract);
    remove_new_axis_attachment_group_extensions(contract);
}

fn remove_axis_dump_supply_group_extensions(contract: &mut Value) {
    let Some(groups) = contract
        .get_mut("player_supply_groups")
        .and_then(|projection| projection.get_mut("groups"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    groups.retain(|group| {
        group["source_pointer"] != "/abstractions/air_and_logistics/replaces/axis/supply/5"
            && group["source_pointer"] != "/abstractions/air_and_logistics/replaces/axis/supply/6"
    });
}

fn remove_tripolitania_box_extension(contract: &mut Value) {
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    contract.as_object_mut().unwrap().remove("opening_fleet");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    contract
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    contract
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    contract
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    contract.as_object_mut().unwrap().remove("opening_toe");
    contract
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    contract
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    contract
        .as_object_mut()
        .unwrap()
        .remove("cairo_opening_placements");
    contract
        .as_object_mut()
        .unwrap()
        .remove("saharan_opening_placement");
    contract
        .as_object_mut()
        .unwrap()
        .remove("cw_free_placements");
    contract
        .as_object_mut()
        .unwrap()
        .remove("axis_free_placements");
    contract.as_object_mut().unwrap().remove("opening_harbor");
    let axis = &mut contract["side_inputs"]["axis"];
    let requirements = axis["requirements"]
        .as_array_mut()
        .expect("axis requirements");
    let count = requirements.len();
    requirements.retain(|r| r["source_pointer"] != "/sides/axis/deployments/18");
    if requirements.len() < count {
        let coverage = &mut axis["coverage"];
        let supported = coverage["supported_requirement_count"].as_u64().unwrap();
        coverage["supported_requirement_count"] = json!(supported - 1);
        let rows = coverage["uninterpreted_row_indexes"]
            .as_array_mut()
            .unwrap();
        rows.push(json!(18));
        rows.sort_by_key(|r| r.as_u64().unwrap());
        let omitted = rows.len();
        refresh_hotseat_contract_digest(axis);
        let summary = &mut contract["coverage"]["by_side"]["axis"];
        summary["supported_rows"] = json!(supported - 1);
        summary["uninterpreted_rows"] = json!(omitted);
    }

    for side in ["axis", "cw"] {
        if let Some(groups) = contract["fixed_groups"]["by_side"][side].as_array_mut() {
            groups.retain(|g| {
                !(g["location"]["kind"] == "fixed-hex" && g.get("oa_members").is_some())
            });
        }
    }
    if let Some(groups) = contract["fixed_groups"]["by_side"]["axis"].as_array_mut() {
        groups.retain(|group| {
            !matches!(
                group["source_pointer"].as_str(),
                Some(
                    "/sides/axis/deployments/11"
                        | "/sides/axis/deployments/13"
                        | "/sides/axis/deployments/15"
                )
            )
        });
    }
    let axis = &mut contract["side_inputs"]["axis"];
    let requirements = axis["requirements"]
        .as_array_mut()
        .expect("axis requirements");
    let count = requirements.len();
    requirements.retain(|r| r["source_pointer"] != "/sides/axis/deployments/17");
    if requirements.len() < count {
        let coverage = &mut axis["coverage"];
        let supported = coverage["supported_requirement_count"].as_u64().unwrap();
        coverage["supported_requirement_count"] = json!(supported - 1);
        let rows = coverage["uninterpreted_row_indexes"]
            .as_array_mut()
            .unwrap();
        rows.push(json!(17));
        rows.sort_by_key(|row| row.as_u64().unwrap());
        let omitted = rows.len();
        refresh_hotseat_contract_digest(axis);
        let summary = &mut contract["coverage"]["by_side"]["axis"];
        summary["supported_rows"] = json!(supported - 1);
        summary["uninterpreted_rows"] = json!(omitted);
    }

    if let Some(groups) = contract["fixed_groups"]["by_side"]["axis"].as_array_mut() {
        groups.retain(|group| group["location"]["kind"] != "holding-box");
    }
    let axis = &mut contract["side_inputs"]["axis"];
    let requirements = axis["requirements"]
        .as_array_mut()
        .expect("axis requirements");
    let previous_count = requirements.len();
    requirements.retain(|requirement| {
        requirement["source_pointer"] != "/sides/axis/deployments/25"
            || requirement["location"]["kind"] != "holding-box"
    });
    if requirements.len() == previous_count {
        return;
    }
    assert_eq!(requirements.len() + 1, previous_count);
    let coverage = &mut axis["coverage"];
    let supported = coverage["supported_requirement_count"]
        .as_u64()
        .expect("supported count");
    coverage["supported_requirement_count"] = json!(supported - 1);
    let uninterpreted = coverage["uninterpreted_row_indexes"]
        .as_array_mut()
        .expect("uninterpreted rows");
    assert!(!uninterpreted.contains(&json!(25)));
    uninterpreted.push(json!(25));
    uninterpreted.sort_by_key(|row| row.as_u64().expect("row index"));
    let count = uninterpreted.len();
    refresh_hotseat_contract_digest(axis);
    let summary = &mut contract["coverage"]["by_side"]["axis"];
    assert_eq!(summary["supported_rows"], json!(supported));
    summary["supported_rows"] = json!(supported - 1);
    summary["uninterpreted_rows"] = json!(count);
}

fn remove_new_axis_attachment_group_extensions(contract: &mut Value) {
    remove_tripolitania_box_extension(contract);
    let Some(fixed_groups) = contract
        .get_mut("fixed_groups")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if let Some(groups) = fixed_groups
        .get_mut("by_side")
        .and_then(Value::as_object_mut)
        .and_then(|by_side| by_side.get_mut("axis"))
        .and_then(Value::as_array_mut)
    {
        groups.retain(|group| {
            !matches!(
                group["source_pointer"].as_str(),
                Some(
                    "/sides/axis/deployments/3"
                        | "/sides/axis/deployments/5"
                        | "/sides/axis/deployments/6"
                )
            )
        });
    }
    if let Some(groups) = fixed_groups
        .get_mut("by_side")
        .and_then(Value::as_object_mut)
        .and_then(|by_side| by_side.get_mut("cw"))
        .and_then(Value::as_array_mut)
    {
        groups.retain(|group| group["source_pointer"] != "/sides/cw/deployments/7");
    }
    fixed_groups.remove("schema_version");
}

fn downgrade_player_supply_group_projection(contract: &mut Value) {
    let groups = contract["player_supply_groups"]["groups"]
        .as_array_mut()
        .expect("current player-supply groups are present");
    groups.retain(|group| {
        group["source_pointer"] == "/abstractions/air_and_logistics/replaces/cw/supply/2"
    });
    assert_eq!(groups.len(), 1);
    groups[0]
        .as_object_mut()
        .expect("legacy group is an object")
        .remove("distribution_options");
    contract["player_supply_groups"]["schema_version"] = Value::from(1);
    contract["player_supply_groups"]["kind"] =
        Value::String("direct-together-player-supply-group-placements".to_owned());
}

fn state_hash(output: &str) -> &str {
    output
        .lines()
        .find_map(|line| {
            line.split_whitespace()
                .find(|field| field.starts_with("state_sha256="))
        })
        .expect("session output includes state hash")
}

fn missing_value(output: &str) -> &str {
    output
        .split_whitespace()
        .find_map(|field| field.strip_prefix("missing="))
        .expect("session output includes missing requirement list")
}

fn assert_success(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure_contains(output: &Output, expected: &str) {
    assert!(!output.status.success(), "command unexpectedly succeeded");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(expected),
        "expected stderr to contain {expected:?}, got {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn capture_tree(root: &Path) -> io::Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut files = BTreeMap::new();
    capture_tree_inner(root, root, &mut files)?;
    Ok(files)
}

fn copy_with_snapshot_mutation(
    source: &BTreeMap<PathBuf, Vec<u8>>,
    snapshot_relative: &Path,
    destination: &Path,
    mutate: impl FnOnce(&mut Value),
) -> BTreeMap<PathBuf, Vec<u8>> {
    for (relative, bytes) in source {
        let path = destination.join(relative);
        fs::create_dir_all(path.parent().expect("captured path has parent"))
            .expect("create tampered save parent");
        fs::write(path, bytes).expect("copy disposable save");
    }
    let generation_relative = snapshot_relative
        .parent()
        .expect("snapshot is inside a generation")
        .to_path_buf();
    let generation_path = destination.join(&generation_relative);
    let mut snapshot: Value = serde_json::from_slice(
        &fs::read(generation_path.join("snapshot.json")).expect("read copied snapshot"),
    )
    .expect("parse copied snapshot");
    mutate(&mut snapshot);
    snapshot["state_hash"] = Value::String(
        canonical_state_hash(&snapshot["state"]).expect("rehash altered current state"),
    );
    let version = snapshot["version"].as_u64().expect("snapshot version");
    let digest = canonical_state_hash(&snapshot).expect("rehash altered snapshot");
    let suffix = digest.strip_prefix("sha256:").expect("canonical SHA-256");
    let new_generation_name = format!("save-{version:020}-{suffix}");
    let new_generation_path = destination.join(&new_generation_name);
    fs::rename(&generation_path, &new_generation_path)
        .expect("publish the altered generation in a disposable save");
    fs::write(
        new_generation_path.join("snapshot.json"),
        serde_json::to_vec(&snapshot).expect("encode altered snapshot"),
    )
    .expect("write altered snapshot");
    fs::write(
        new_generation_path.join("COMMITTED"),
        format!("format=1\nversion={version}\ndigest={digest}\n"),
    )
    .expect("write matching commit marker");
    capture_tree(destination).expect("capture rehashed tampered save")
}

fn capture_tree_inner(
    root: &Path,
    current: &Path,
    files: &mut BTreeMap<PathBuf, Vec<u8>>,
) -> io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "save contains symlink",
            ));
        }
        if metadata.is_dir() {
            capture_tree_inner(root, &path, files)?;
        } else if metadata.is_file() {
            files.insert(
                path.strip_prefix(root).unwrap().to_path_buf(),
                fs::read(path)?,
            );
        }
    }
    Ok(())
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cna-source-bound-session-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create source-bound test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn compiled_hotseat_records_and_reopens_only_the_explicit_tobruk_reserve_alternative() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("runtime has project root");
    let temporary = TestDirectory::new();
    let contract_path = temporary
        .path()
        .join("verified-tobruk-reserve-contract.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let save_dir = temporary.path().join("explicit-tobruk-reserve-session");
    let initialized = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-init",
        &[],
    );
    assert_success(&initialized, "initialize source-bound reserve session");
    let initial_state = capture_tree(&save_dir).expect("capture initial reserve session");
    let candidate = selection.conditional_reserve_candidates[0]
        .as_object()
        .expect("verified conditional reserve candidate");
    let candidate_id = candidate["candidate_id"]
        .as_str()
        .expect("reserve candidate ID");
    let view_arguments = ["--viewer-side", "axis"].map(str::to_owned);
    let initial_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &view_arguments,
    );
    assert_success(&initial_view_output, "read pending Axis reserve choice");
    let initial_view: Value = serde_json::from_slice(&initial_view_output.stdout)
        .expect("parse pending Axis reserve view");
    assert_eq!(
        initial_view["own"]["conditional_opening_reserve_candidates"][0]["allocation_status"],
        "unresolved"
    );
    assert_eq!(
        initial_view["own"]["conditional_opening_reserve_candidates"][0]["selected_alternative"],
        Value::Null
    );
    let binding = initial_view["session_binding"].clone();

    let command_path = temporary.path().join("tobruk-reserve-command.json");
    let mut command = json!({
        "schema": "cna-local-hotseat-command/v1",
        "operation": "conditional-opening-reserve-choice",
        "session": binding,
        "actor": "axis",
        "requirement_id": candidate_id,
        "request_id": "choose-tobruk-reserve",
        "value": "tobruk-replacement-reserve"
    });
    for (name, actor, value, extra) in [
        ("wrong-owner", "cw", "tobruk-replacement-reserve", None),
        ("wrong-branch", "axis", "attach-to-distinct-units", None),
        (
            "wrong-candidate",
            "axis",
            "tobruk-replacement-reserve",
            Some(("equipment_model", "other")),
        ),
        (
            "wrong-point-count",
            "axis",
            "tobruk-replacement-reserve",
            Some(("points", "3")),
        ),
        (
            "wrong-location",
            "axis",
            "tobruk-replacement-reserve",
            Some(("location", "A0001")),
        ),
    ] {
        command["actor"] = Value::String(actor.to_owned());
        command["value"] = Value::String(value.to_owned());
        command["requirement_id"] = Value::String(if name == "wrong-candidate" {
            "setup.axis.rule.60.31.autoblinda-40.other-candidate".to_owned()
        } else {
            candidate_id.to_owned()
        });
        if let Some((field, field_value)) = extra {
            command[field] = Value::String(field_value.to_owned());
        }
        fs::write(
            &command_path,
            serde_json::to_vec(&command).expect("encode rejected reserve command"),
        )
        .expect("write rejected reserve command");
        let rejected = invoke_hotseat(
            &save_dir,
            &contract_path,
            &selection,
            "source-hotseat-apply-command",
            &[
                "--command-file".to_owned(),
                command_path.display().to_string(),
            ],
        );
        assert!(
            !rejected.status.success(),
            "{name} reserve command must fail closed"
        );
        assert_eq!(
            capture_tree(&save_dir).expect("capture after rejected reserve command"),
            initial_state,
            "{name} reserve command must not mutate the save"
        );
    }

    command
        .as_object_mut()
        .expect("reserve command object")
        .remove("equipment_model");
    command
        .as_object_mut()
        .expect("reserve command object")
        .remove("points");
    command
        .as_object_mut()
        .expect("reserve command object")
        .remove("location");
    command["actor"] = Value::String("axis".to_owned());
    command["requirement_id"] = Value::String(candidate_id.to_owned());
    command["value"] = Value::String("tobruk-replacement-reserve".to_owned());
    command["request_id"] = Value::String("choose-tobruk-reserve".to_owned());
    fs::write(
        &command_path,
        serde_json::to_vec(&command).expect("encode valid reserve command"),
    )
    .expect("write valid reserve command");
    let accepted = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert_success(&accepted, "record explicit Tobruk reserve alternative");
    let accepted_bytes = capture_tree(&save_dir).expect("capture accepted Tobruk reserve choice");
    assert_ne!(accepted_bytes, initial_state);

    let reopened = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-open",
        &[],
    );
    assert_success(
        &reopened,
        "reopen explicit Tobruk reserve choice in a new process",
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after reserve reopen"),
        accepted_bytes,
        "reopen must not activate or rewrite the selected reserve"
    );
    let axis_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &view_arguments,
    );
    assert_success(&axis_view_output, "read recorded Axis reserve choice");
    let axis_view: Value =
        serde_json::from_slice(&axis_view_output.stdout).expect("parse recorded Axis reserve view");
    let visible = &axis_view["own"]["conditional_opening_reserve_candidates"][0];
    assert_eq!(visible["candidate_id"], candidate_id);
    assert_eq!(visible["state"], "conditional");
    assert_eq!(visible["allocation_status"], "choice-recorded-unspent");
    assert_eq!(
        visible["selected_alternative"],
        "tobruk-replacement-reserve"
    );
    assert_eq!(visible["points"], 2);
    assert_eq!(visible["location"]["hex_id"], "C4807");
    assert_eq!(visible["trained"], true);
    assert_eq!(visible["fuelled"], true);
    assert_eq!(visible["active"], false);
    assert!(
        axis_view["own"]["readiness_reasons"]
            .as_array()
            .unwrap()
            .iter()
            .all(
                |reason| !(reason["code"] == "known_source_choice_unresolved"
                    && reason["reference_id"] == candidate_id)
            )
    );
    assert_eq!(
        axis_view["own"]["initial_supplies"], initial_view["own"]["initial_supplies"],
        "reserve selection must not create or change regular supply stock"
    );
    assert!(
        axis_view["own"]["initial_supplies"]
            .as_array()
            .unwrap()
            .iter()
            .all(|supply| !supply["inventory_id"]
                .as_str()
                .unwrap()
                .contains(candidate_id))
    );
    assert_eq!(axis_view["started"], false);
    assert_eq!(axis_view["start_eligible"], false);

    let cw_view_output = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-view",
        &["--viewer-side".to_owned(), "cw".to_owned()],
    );
    assert_success(&cw_view_output, "read opposing side's redacted view");
    let cw_view: Value = serde_json::from_slice(&cw_view_output.stdout)
        .expect("parse opposing side's redacted view");
    let cw_text = String::from_utf8_lossy(&cw_view_output.stdout);
    assert!(
        cw_view["own"]["conditional_opening_reserve_candidates"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(!cw_text.contains(candidate_id));
    assert!(!cw_text.contains("Autoblinda 40"));

    let mut stale = command.clone();
    stale["request_id"] = Value::String("stale-tobruk-reserve".to_owned());
    fs::write(
        &command_path,
        serde_json::to_vec(&stale).expect("encode stale reserve command"),
    )
    .expect("write stale reserve command");
    let rejected_stale = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert!(
        !rejected_stale.status.success(),
        "stale reserve command is rejected"
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after stale reserve command"),
        accepted_bytes,
        "stale reserve command must not mutate the saved choice"
    );

    let mut repeated = command.clone();
    repeated["session"] = axis_view["session_binding"].clone();
    repeated["request_id"] = Value::String("choose-tobruk-reserve-again".to_owned());
    fs::write(
        &command_path,
        serde_json::to_vec(&repeated).expect("encode repeat reserve command"),
    )
    .expect("write repeat reserve command");
    let rejected_repeat = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-apply-command",
        &[
            "--command-file".to_owned(),
            command_path.display().to_string(),
        ],
    );
    assert!(
        !rejected_repeat.status.success(),
        "reserve choice cannot be repeated"
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after repeated reserve command"),
        accepted_bytes,
        "repeated reserve choice must not mutate the save"
    );
    let start = invoke_hotseat(
        &save_dir,
        &contract_path,
        &selection,
        "source-hotseat-start",
        &start_arguments("premature-reserve-start", 1),
    );
    assert!(
        !start.status.success(),
        "reserve selection must not enable Start"
    );
    assert_eq!(
        capture_tree(&save_dir).expect("capture after rejected premature Start"),
        accepted_bytes,
        "premature Start must not mutate the save"
    );
}

#[test]
fn opening_harbor_and_el_grein_extension_are_atomic_in_raw_policy() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("harbor-contract.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let mut raw = serde_json::to_value(&policy).unwrap();
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_fleet");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_toe");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("cairo_opening_placements");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("saharan_opening_placement");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("cw_free_placements");
    raw["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("axis_free_placements");
    raw["requirements"].as_array_mut().unwrap().retain(|r| {
        !r["id"].as_str().unwrap().ends_with(".free-location")
            && r["id"] != "setup.axis.deployment.22.saharan-location"
            && !r["id"].as_str().unwrap().ends_with(".city-location")
            && !r["id"].as_str().unwrap().ends_with(".alexandria-location")
            && !r["id"]
                .as_str()
                .unwrap()
                .ends_with(".alexandria-marker-location")
            && !r["id"].as_str().unwrap().ends_with(".supplemental-roster")
            && !r["id"]
                .as_str()
                .unwrap()
                .ends_with(".motorisation-confirmation")
            && !r["id"]
                .as_str()
                .unwrap()
                .ends_with(".motorisation-distribution")
            && !r["id"]
                .as_str()
                .unwrap()
                .ends_with(".unattached-motorisation")
            && !r["id"]
                .as_str()
                .unwrap()
                .ends_with(".opening.no-extra-cargo")
            && !r["id"]
                .as_str()
                .unwrap()
                .ends_with(".opening.repair-facilities")
            && !r["id"].as_str().unwrap().ends_with(".opening.organisation")
    });
    refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
    let mut missing_harbor = raw.clone();
    missing_harbor["setup_contract"]
        .as_object_mut()
        .unwrap()
        .remove("opening_harbor");
    refresh_hotseat_contract_digest(&mut missing_harbor["setup_contract"]);
    let rejected: SessionPolicy = serde_json::from_value(missing_harbor).unwrap();
    assert!(
        SessionState::new(rejected)
            .unwrap_err()
            .to_string()
            .contains("opening harbor and el Grein")
    );
    let mut missing_unit = raw.clone();
    let axis = &mut missing_unit["setup_contract"]["side_inputs"]["axis"];
    axis["requirements"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r["id"] != "setup.axis.deployment.18.unit.0.location");
    refresh_hotseat_contract_digest(axis);
    refresh_hotseat_contract_digest(&mut missing_unit["setup_contract"]);
    let rejected: SessionPolicy = serde_json::from_value(missing_unit).unwrap();
    assert!(
        SessionState::new(rejected)
            .unwrap_err()
            .to_string()
            .contains("opening harbor and el Grein")
    );
    let mut forged = raw.clone();
    forged["setup_contract"]["opening_harbor"]["port_efficiency_level"] = json!(5);
    refresh_hotseat_contract_digest(&mut forged["setup_contract"]);
    let rejected: SessionPolicy = serde_json::from_value(forged).unwrap();
    assert!(
        SessionState::new(rejected)
            .unwrap_err()
            .to_string()
            .contains("opening harbor and el Grein")
    );
    assert!(SessionState::new(policy).is_ok());
}

#[test]
fn compiled_axis_free_placements_enforce_shared_conservative_capacity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("free-contract.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["axis_free_placements"];
    let roster = pool["requirements"].as_array().unwrap();
    assert_eq!(roster.len(), 17);
    assert_eq!(pool["cell_limits"]["A0721"], 3);
    let save = temp.path().join("free-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize free placement",
    );
    let view = |side| {
        let o = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&o, "view free placement");
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    let record = |i: usize, version: u64, cell: &str, actor: &str, id: &str| {
        invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                roster[i]["id"].as_str().unwrap().to_owned(),
                "--request-id".to_owned(),
                id.to_owned(),
                "--expected-version".to_owned(),
                version.to_string(),
                "--actor".to_owned(),
                actor.to_owned(),
                "--value".to_owned(),
                cell.to_owned(),
            ],
        )
    };
    let before = capture_tree(&save).unwrap();
    for cell in ["A4827", "C0716", "source-free-pool", "E1829"] {
        assert!(!record(0, 0, cell, "axis", "bad").status.success());
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
    assert!(!record(0, 0, "A0721", "cw", "bad-side").status.success());
    assert_eq!(capture_tree(&save).unwrap(), before);
    for (i, unit) in [0, 6, 7].into_iter().enumerate() {
        assert_success(
            &record(unit, i as u64, "A0721", "axis", &format!("free-{unit}")),
            "legal shared placement",
        );
    }
    let accepted = capture_tree(&save).unwrap();
    assert!(
        !record(8, 3, "A0721", "axis", "over-capacity")
            .status
            .success()
    );
    assert!(!record(8, 2, "A0101", "axis", "stale").status.success());
    assert_eq!(capture_tree(&save).unwrap(), accepted);
    assert_success(
        &record(8, 3, "A0101", "axis", "other-cell"),
        "legal different cell",
    );
    let axis = view("axis");
    assert_eq!(axis["own"]["axis_free_placements"], *pool);
    assert_eq!(axis["session_binding"]["store_version"], 4);
    assert_eq!(view("cw")["own"]["axis_free_placements"], Value::Null);
    assert!(
        !view("cw")
            .to_string()
            .contains(roster[0]["unit_id"].as_str().unwrap())
    );
    assert_eq!(axis["start_eligible"], false);
    assert_eq!(
        validate_client_hotseat_view(root, &axis.to_string(), "axis"),
        axis
    );
}

#[test]
fn compiled_cw_free_placements_enforce_shared_conservative_capacity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("free-contract.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["cw_free_placements"];
    let roster = pool["requirements"].as_array().unwrap();
    assert_eq!(roster.len(), 6);
    assert_eq!(pool["cell_limits"]["D1713"], 3);
    let save = temp.path().join("free-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize free placement",
    );
    let view = |side| {
        let o = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&o, "view free placement");
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    let record = |i: usize, version: u64, cell: &str, actor: &str, id: &str| {
        invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                roster[i]["id"].as_str().unwrap().to_owned(),
                "--request-id".to_owned(),
                id.to_owned(),
                "--expected-version".to_owned(),
                version.to_string(),
                "--actor".to_owned(),
                actor.to_owned(),
                "--value".to_owned(),
                cell.to_owned(),
            ],
        )
    };
    let before = capture_tree(&save).unwrap();
    for cell in ["A0721", "D3714", "source-free-pool", "E1829"] {
        assert!(!record(0, 0, cell, "cw", "bad").status.success());
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
    assert!(!record(0, 0, "D1713", "axis", "bad-side").status.success());
    assert_eq!(capture_tree(&save).unwrap(), before);
    for (i, unit) in [0, 1, 2].into_iter().enumerate() {
        assert_success(
            &record(unit, i as u64, "D1713", "cw", &format!("free-{unit}")),
            "legal shared placement",
        );
    }
    let accepted = capture_tree(&save).unwrap();
    assert!(
        !record(3, 3, "D1713", "cw", "over-capacity")
            .status
            .success()
    );
    assert!(!record(3, 2, "D0101", "cw", "stale").status.success());
    assert_eq!(capture_tree(&save).unwrap(), accepted);
    assert_success(
        &record(3, 3, "D0101", "cw", "other-cell"),
        "legal different cell",
    );
    let cw = view("cw");
    assert_eq!(cw["own"]["cw_free_placements"], *pool);
    assert_eq!(cw["session_binding"]["store_version"], 4);
    assert_eq!(view("axis")["own"]["cw_free_placements"], Value::Null);
    assert!(
        !view("axis")
            .to_string()
            .contains(roster[0]["unit_id"].as_str().unwrap())
    );
    assert_eq!(cw["start_eligible"], false);
    assert_eq!(
        validate_client_hotseat_view(root, &cw.to_string(), "cw"),
        cw
    );
    let mut changed_cap = cw.clone();
    changed_cap["own"]["cw_free_placements"]["cell_limits"]["D1713"] = json!(6);
    assert!(
        !run_client_hotseat_view_parser(root, &changed_cap.to_string(), "cw")
            .status
            .success()
    );
    let mut unexpected = cw.clone();
    unexpected["own"]["requirements"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id": "setup.axis.deployment.21.unit.0.free-location",
            "allowed_values": [], "recorded_value": null
        }));
    assert!(
        !run_client_hotseat_view_parser(root, &unexpected.to_string(), "cw")
            .status
            .success()
    );
    let mut opponent_leak = view("axis");
    opponent_leak["own"]["cw_free_placements"] = pool.clone();
    assert!(
        !run_client_hotseat_view_parser(root, &opponent_leak.to_string(), "axis")
            .status
            .success()
    );
}

#[test]
fn free_placement_pool_rehashed_tamper_rejected_by_raw_policy() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temporary = TestDirectory::new();
    let contract_path = temporary.path().join("free-raw-contract.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    for (key, field, value) in [
        ("axis_free_placements", "A0721", json!(6)),
        ("axis_free_placements", "C0716", json!(6)),
        ("cw_free_placements", "D1713", json!(6)),
        ("cw_free_placements", "E1829", json!(6)),
    ] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"][key]["cell_limits"][field] = value;
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(
            SessionState::new(rejected)
                .unwrap_err()
                .to_string()
                .contains("free placement pool")
        );
    }
}

#[test]
fn exact_pre_cw_free_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    projection.as_object_mut().unwrap().remove("opening_toe");
    projection
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    projection
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    projection
        .as_object_mut()
        .unwrap()
        .remove("cairo_opening_placements");
    projection
        .as_object_mut()
        .unwrap()
        .remove("saharan_opening_placement");
    projection
        .as_object_mut()
        .unwrap()
        .remove("cw_free_placements");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "1036a05902ec83f70cd271af1e22d141c72d9989",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v19-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v19 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v19");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v19");
        assert!(view["own"].get("cw_free_placements").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_saharan_group_location_is_atomic_private_and_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("saharan.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let group = &contract["saharan_opening_placement"];
    assert_eq!(group["locations"].as_array().unwrap().len(), 32);
    assert_eq!(group["members"].as_array().unwrap().len(), 7);
    let save = temp.path().join("saharan-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize Saharan group",
    );
    let view = |side| {
        let output = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "view Saharan group");
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let record = |version: u64, cell: &str, actor: &str, id: &str| {
        invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                group["id"].as_str().unwrap().to_owned(),
                "--request-id".to_owned(),
                id.to_owned(),
                "--expected-version".to_owned(),
                version.to_string(),
                "--actor".to_owned(),
                actor.to_owned(),
                "--value".to_owned(),
                cell.to_owned(),
            ],
        )
    };
    let before = capture_tree(&save).unwrap();
    for cell in [
        "C0716",
        "C1014",
        "C0719",
        "C0817",
        "C0101",
        "A0101",
        "source-free-pool",
    ] {
        assert!(!record(0, cell, "axis", "bad").status.success());
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
    assert!(!record(0, "C0414", "cw", "bad-side").status.success());
    assert_eq!(capture_tree(&save).unwrap(), before);
    assert_success(&record(0, "C0414", "axis", "saharan"), "record whole group");
    let after = capture_tree(&save).unwrap();
    assert!(!record(0, "C0415", "axis", "stale").status.success());
    assert!(!record(1, "C0415", "axis", "duplicate").status.success());
    assert_eq!(capture_tree(&save).unwrap(), after);
    let axis = view("axis");
    assert_eq!(axis["schema"], expected_hotseat_view_schema(&contract));
    assert_eq!(axis["own"]["saharan_opening_placement"], *group);
    assert!(
        axis["own"]["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == group["id"] && r["recorded_value"] == "C0414")
    );
    assert_eq!(axis["session_binding"]["store_version"], 1);
    assert_eq!(axis["start_eligible"], false);
    assert_eq!(
        validate_client_hotseat_view(root, &axis.to_string(), "axis"),
        axis
    );
    let cw = view("cw");
    assert_eq!(cw["own"]["saharan_opening_placement"], Value::Null);
    for member in group["members"].as_array().unwrap() {
        assert!(!cw.to_string().contains(member["unit_id"].as_str().unwrap()));
    }
    assert!(!cw.to_string().contains(group["id"].as_str().unwrap()));
    let mut leaked = cw.clone();
    leaked["own"]["saharan_opening_placement"] = group.clone();
    assert!(
        !run_client_hotseat_view_parser(root, &leaked.to_string(), "cw")
            .status
            .success()
    );
    let mut tampered = axis.clone();
    tampered["own"]["saharan_opening_placement"]["locations"][0] = json!("C0716");
    assert!(
        !run_client_hotseat_view_parser(root, &tampered.to_string(), "axis")
            .status
            .success()
    );
    assert_eq!(capture_tree(&save).unwrap(), after);
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    for change in ["locations", "members"] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["saharan_opening_placement"][change]
            .as_array_mut()
            .unwrap()
            .pop();
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
}
#[test]
fn exact_pre_saharan_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    projection.as_object_mut().unwrap().remove("opening_toe");
    projection
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    projection
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    projection
        .as_object_mut()
        .unwrap()
        .remove("cairo_opening_placements");
    projection
        .as_object_mut()
        .unwrap()
        .remove("saharan_opening_placement");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "1405b7551aea60097a15619c02a9492779a88250",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v20-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v20 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v20");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v20");
        assert!(view["own"].get("saharan_opening_placement").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn exact_pre_cairo_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    projection.as_object_mut().unwrap().remove("opening_toe");
    projection
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    projection
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    projection
        .as_object_mut()
        .unwrap()
        .remove("cairo_opening_placements");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "e63967cc1cd6b3d3a85c9cef3284ba147421cc85",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v21-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v21 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v21");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v21");
        assert!(view["own"].get("cairo_opening_placements").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_cairo_city_groups_share_capacity_in_both_orders() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("cairo.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["cairo_opening_placements"];
    let groups = pool["groups"].as_array().unwrap();
    assert_eq!(groups[0]["members"].as_array().unwrap().len(), 10);
    assert_eq!(groups[1]["members"].as_array().unwrap().len(), 4);
    for first in [0, 1] {
        let second = 1 - first;
        let save = temp.path().join(format!("cairo-{first}"));
        assert_success(
            &invoke_hotseat(
                &save,
                &contract_path,
                &selection,
                "source-hotseat-init",
                &[],
            ),
            "initialize Cairo",
        );
        let view = |side| {
            let output = invoke_hotseat(
                &save,
                &contract_path,
                &selection,
                "source-hotseat-view",
                &viewer_side_arguments(side),
            );
            assert_success(&output, "view Cairo");
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
        let record = |index: usize, version: u64, cell: &str, actor: &str, id: &str| {
            invoke_hotseat(
                &save,
                &contract_path,
                &selection,
                "source-hotseat-record",
                &[
                    "--requirement-id".to_owned(),
                    groups[index]["id"].as_str().unwrap().to_owned(),
                    "--request-id".to_owned(),
                    id.to_owned(),
                    "--expected-version".to_owned(),
                    version.to_string(),
                    "--actor".to_owned(),
                    actor.to_owned(),
                    "--value".to_owned(),
                    cell.to_owned(),
                ],
            )
        };
        let before = capture_tree(&save).unwrap();
        // Unlike the single-record CLI, the batch API reaches the event reducer
        // without the Cairo preflight. The second event must reject atomically.
        let verified =
            verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
                .unwrap();
        let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
        let repository = FileSaveRepository::new(&save).unwrap();
        let (mut durable, _) = load_session_store(&repository, &policy).unwrap();
        let overlap = [first, second].map(|index| {
            (
                SessionToken::new(groups[index]["id"].as_str().unwrap()).unwrap(),
                SessionToken::new("E1730").unwrap(),
            )
        });
        let error = cna_runtime::session_handoff::apply_setup_records(
            &mut durable,
            &policy,
            "forge-batch",
            0,
            SessionToken::new("cw").unwrap(),
            &overlap,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Cairo opening placement exceeds shared city capacity")
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
        drop(durable);

        for cell in ["E1829", "D0101", "C0414", "source-free-pool"] {
            assert!(!record(first, 0, cell, "cw", "bad").status.success());
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        assert!(
            !record(first, 0, "E1730", "axis", "wrong-side")
                .status
                .success()
        );
        assert!(!record(1, 0, "E1430", "cw", "wrong-city").status.success());
        assert_eq!(capture_tree(&save).unwrap(), before);
        assert_success(
            &record(first, 0, "E1730", "cw", "first"),
            "record first Cairo group",
        );
        let accepted = capture_tree(&save).unwrap();
        assert!(
            !record(second, 1, "E1730", "cw", "over-capacity")
                .status
                .success()
        );
        assert!(!record(second, 0, "E1830", "cw", "stale").status.success());
        assert_eq!(capture_tree(&save).unwrap(), accepted);
        assert_success(
            &record(
                second,
                1,
                if second == 0 { "E1430" } else { "E1830" },
                "cw",
                "second",
            ),
            "record distinct city group",
        );
        let after = capture_tree(&save).unwrap();
        assert!(
            !record(first, 2, "E1930", "cw", "duplicate")
                .status
                .success()
        );
        let cw = view("cw");
        assert_eq!(cw["own"]["cairo_opening_placements"], *pool);
        assert_eq!(cw["session_binding"]["store_version"], 2);
        assert_eq!(cw["start_eligible"], false);
        assert_eq!(
            validate_client_hotseat_view(root, &cw.to_string(), "cw"),
            cw
        );
        let axis = view("axis");
        assert_eq!(axis["own"]["cairo_opening_placements"], Value::Null);
        for group in groups {
            assert!(!axis.to_string().contains(group["id"].as_str().unwrap()));
            for member in group["members"].as_array().unwrap() {
                assert!(
                    !axis
                        .to_string()
                        .contains(member["unit_id"].as_str().unwrap())
                );
            }
        }
        let mut leak = axis.clone();
        leak["own"]["cairo_opening_placements"] = pool.clone();
        assert!(
            !run_client_hotseat_view_parser(root, &leak.to_string(), "axis")
                .status
                .success()
        );
        let mut bad = cw.clone();
        let other = bad["own"]["requirements"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == groups[second]["id"])
            .unwrap();
        other["recorded_value"] = json!("E1730");
        assert!(
            !run_client_hotseat_view_parser(root, &bad.to_string(), "cw")
                .status
                .success()
        );
        assert_eq!(capture_tree(&save).unwrap(), after);
    }
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    for key in ["members", "locations"] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["cairo_opening_placements"]["groups"][0][key]
            .as_array_mut()
            .unwrap()
            .pop();
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
}

#[test]
fn exact_pre_alexandria_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    projection.as_object_mut().unwrap().remove("opening_toe");
    projection
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    projection
        .as_object_mut()
        .unwrap()
        .remove("alexandria_opening_placements");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "463709e239930aafc25deac6c102a921d8140049",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v22-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v22 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v22");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v22");
        assert!(view["own"].get("alexandria_opening_placements").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_alexandria_roster_and_marker_can_share_or_separate_city_hexes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("alexandria.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["alexandria_opening_placements"];
    let items = [&pool["group"], &pool["marker"]];
    assert_eq!(items[0]["members"].as_array().unwrap().len(), 8);
    assert_eq!(
        items[1]["contents"],
        json!([{"weapon_id":"weapon:cw:a9-cruiser","toe_points":2},{"weapon_id":"weapon:cw:a10-cruiser","toe_points":1}])
    );
    for first in [0, 1] {
        let second = 1 - first;
        let save = temp.path().join(format!("alexandria-{first}"));
        assert_success(
            &invoke_hotseat(
                &save,
                &contract_path,
                &selection,
                "source-hotseat-init",
                &[],
            ),
            "initialize Alexandria",
        );
        let view = |side| {
            let output = invoke_hotseat(
                &save,
                &contract_path,
                &selection,
                "source-hotseat-view",
                &viewer_side_arguments(side),
            );
            assert_success(&output, "view Alexandria");
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
        let record = |index: usize, version: u64, cell: &str, actor: &str, id: &str| {
            invoke_hotseat(
                &save,
                &contract_path,
                &selection,
                "source-hotseat-record",
                &[
                    "--requirement-id".to_owned(),
                    items[index]["id"].as_str().unwrap().to_owned(),
                    "--request-id".to_owned(),
                    id.to_owned(),
                    "--expected-version".to_owned(),
                    version.to_string(),
                    "--actor".to_owned(),
                    actor.to_owned(),
                    "--value".to_owned(),
                    cell.to_owned(),
                ],
            )
        };
        let before = capture_tree(&save).unwrap();
        for cell in ["E1829", "D0101", "C0414", "source-free-pool"] {
            assert!(!record(first, 0, cell, "cw", "bad").status.success());
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        assert!(
            !record(first, 0, "E3613", "axis", "wrong-side")
                .status
                .success()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
        assert_success(
            &record(first, 0, "E3613", "cw", "first"),
            "record first Alexandria choice",
        );
        let accepted = capture_tree(&save).unwrap();
        assert!(!record(second, 0, "E3714", "cw", "stale").status.success());
        assert_eq!(capture_tree(&save).unwrap(), accepted);
        let second_cell = if first == 0 { "E3613" } else { "E3714" };
        assert_success(
            &record(second, 1, second_cell, "cw", "second"),
            "record second Alexandria choice",
        );
        let after = capture_tree(&save).unwrap();
        assert!(
            !record(first, 2, "E3714", "cw", "duplicate")
                .status
                .success()
        );
        let cw = view("cw");
        assert_eq!(cw["schema"], expected_hotseat_view_schema(&contract));
        assert_eq!(cw["own"]["alexandria_opening_placements"], *pool);
        assert_eq!(cw["session_binding"]["store_version"], 2);
        assert_eq!(cw["start_eligible"], false);
        for (item, cell) in [(items[first], "E3613"), (items[second], second_cell)] {
            assert!(
                cw["own"]["requirements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["id"] == item["id"] && r["recorded_value"] == cell)
            );
        }
        assert_eq!(
            validate_client_hotseat_view(root, &cw.to_string(), "cw"),
            cw
        );
        let axis = view("axis");
        assert_eq!(axis["own"]["alexandria_opening_placements"], Value::Null);
        for item in items {
            assert!(!axis.to_string().contains(item["id"].as_str().unwrap()));
        }
        for member in items[0]["members"].as_array().unwrap() {
            assert!(
                !axis
                    .to_string()
                    .contains(member["unit_id"].as_str().unwrap())
            );
        }
        let mut leak = axis.clone();
        leak["own"]["alexandria_opening_placements"] = pool.clone();
        assert!(
            !run_client_hotseat_view_parser(root, &leak.to_string(), "axis")
                .status
                .success()
        );
        let mut bad = cw.clone();
        bad["own"]["alexandria_opening_placements"]["marker"]["contents"][0]["toe_points"] =
            json!(3);
        assert!(
            !run_client_hotseat_view_parser(root, &bad.to_string(), "cw")
                .status
                .success()
        );
        assert_eq!(capture_tree(&save).unwrap(), after);
    }
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    for (item, key) in [
        ("group", "members"),
        ("group", "locations"),
        ("marker", "contents"),
        ("marker", "locations"),
    ] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["alexandria_opening_placements"][item][key]
            .as_array_mut()
            .unwrap()
            .pop();
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
}

#[test]
fn exact_pre_supplemental_rosters_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    projection.as_object_mut().unwrap().remove("opening_toe");
    projection
        .as_object_mut()
        .unwrap()
        .remove("supplemental_fixed_rosters");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "bb84ba3ff930e6b44370f7d2ca0f6fc29142e9c0",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v23-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v23 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v23");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v23");
        assert!(view["own"].get("supplemental_fixed_rosters").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_supplemental_fixed_rosters_require_base_and_persist_all_ten() {
    use cna_runtime::session_handoff::{apply_setup_record, apply_setup_records};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("rosters.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["supplemental_fixed_rosters"]["by_side"];
    assert_eq!(pool["axis"].as_array().unwrap().len(), 9);
    assert_eq!(pool["cw"].as_array().unwrap().len(), 1);
    assert_eq!(
        pool["axis"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["members"].as_array().unwrap().len())
            .sum::<usize>(),
        94
    );
    assert_eq!(pool["cw"][0]["members"].as_array().unwrap().len(), 3);
    let save = temp.path().join("roster-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize roster",
    );
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let repository = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repository, &policy).unwrap();
    let token = |v: &str| SessionToken::new(v).unwrap();
    let mut version = 0;
    for side in ["axis", "cw"] {
        let other = if side == "axis" { "cw" } else { "axis" };
        for g in pool[side].as_array().unwrap() {
            let id = g["id"].as_str().unwrap();
            let base = g["base_requirement_id"].as_str().unwrap();
            let cell = g["location"].as_str().unwrap();
            let before = capture_tree(&save).unwrap();
            for (actor, loc, expected, request) in [
                (side, cell, version, "missing-base"),
                (other, cell, version, "wrong-side"),
                (side, "E3714", version, "wrong-cell"),
            ] {
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        request,
                        expected,
                        token(actor),
                        token(id),
                        token(loc)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
            }
            // Batch bypasses the single-record preflight: child before base
            // must be rejected by the reducer with no published generation.
            assert!(
                apply_setup_records(
                    &mut store,
                    &policy,
                    "reversed-batch",
                    version,
                    token(side),
                    &[(token(id), token(cell)), (token(base), token(cell))]
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), before);
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    &format!("base-{version}"),
                    version,
                    token(side),
                    token(base),
                    token(cell)
                )
                .is_ok()
            );
            version += 1;
            let based = capture_tree(&save).unwrap();
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    "stale",
                    version - 1,
                    token(side),
                    token(id),
                    token(cell)
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), based);
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    &format!("child-{version}"),
                    version,
                    token(side),
                    token(id),
                    token(cell)
                )
                .is_ok()
            );
            version += 1;
            let confirmed = capture_tree(&save).unwrap();
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    "duplicate",
                    version,
                    token(side),
                    token(id),
                    token(cell)
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), confirmed);
        }
    }
    drop(store);
    assert_eq!(version, 20);
    let after = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen supplemental rosters");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], expected_hotseat_view_schema(&contract));
        assert_eq!(view["own"]["supplemental_fixed_rosters"], pool[side]);
        assert_eq!(view["session_binding"]["store_version"], 20);
        assert_eq!(view["start_eligible"], false);
        for g in pool[side].as_array().unwrap() {
            assert!(
                view["own"]["requirements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["id"] == g["id"] && r["recorded_value"] == g["location"])
            );
        }
        let other = if side == "axis" { "cw" } else { "axis" };
        for g in pool[other].as_array().unwrap() {
            assert!(!view.to_string().contains(g["id"].as_str().unwrap()));
            for m in g["members"].as_array().unwrap() {
                assert!(!view.to_string().contains(m["unit_id"].as_str().unwrap()));
            }
        }
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        let mut leak = view.clone();
        leak["own"]["supplemental_fixed_rosters"] = pool[other].clone();
        assert!(
            !run_client_hotseat_view_parser(root, &leak.to_string(), side)
                .status
                .success()
        );
        let mut bad = view.clone();
        let g = &pool[side][0];
        let base = bad["own"]["requirements"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == g["base_requirement_id"])
            .unwrap();
        base["recorded_value"] = Value::Null;
        assert!(
            !run_client_hotseat_view_parser(root, &bad.to_string(), side)
                .status
                .success()
        );
        assert_eq!(capture_tree(&save).unwrap(), after);
    }
    for field in ["members", "base_unit_ids"] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["supplemental_fixed_rosters"]["by_side"]["axis"][0][field]
            .as_array_mut()
            .unwrap()
            .pop();
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
}

#[test]
fn exact_pre_opening_toe_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    projection.as_object_mut().unwrap().remove("opening_toe");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "e15a3d99f64d0016f693a25e6576952dc1552bfe",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v24-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v24 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v24");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v24");
        assert!(view["own"].get("opening_toe").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_opening_toe_is_confirmed_only_by_saved_placement_and_private() {
    use cna_runtime::session_handoff::apply_setup_record;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("toe.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["opening_toe"]["by_side"];
    for (side, count, verified, total) in [("axis", 217, 148, 715), ("cw", 68, 48, 280)] {
        let rows = pool[side].as_array().unwrap();
        assert_eq!(rows.len(), count);
        assert_eq!(
            rows.iter()
                .filter(|r| r["current_toe_points"].is_u64())
                .count(),
            verified
        );
        assert_eq!(
            rows.iter()
                .filter_map(|r| r["current_toe_points"].as_u64())
                .sum::<u64>(),
            total
        );
    }
    let save = temp.path().join("toe-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize TOE",
    );
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let repository = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repository, &policy).unwrap();
    let view = |side| {
        let output = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "view TOE");
        assert!(
            output.stdout.len() < 256 * 1024,
            "owner view fits client limit"
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    for side in ["axis", "cw"] {
        let pending = view(side);
        assert!(
            pending["own"]["opening_toe"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["recorded_location"].is_null()
                    && r["confirmed_current_toe_points"].is_null())
        );
        assert_eq!(
            validate_client_hotseat_view(root, &pending.to_string(), side),
            pending
        );
    }
    assert!(
        store
            .store()
            .state()
            .confirmed_opening_toe("unit:it:129th-infantry-bn")
            .is_none()
    );
    assert!(
        store
            .store()
            .state()
            .confirmed_opening_toe("unit:cw:27-nz")
            .is_none()
    );
    let token = |v: &str| SessionToken::new(v).unwrap();
    let before = capture_tree(&save).unwrap();
    assert!(
        apply_setup_record(
            &mut store,
            &policy,
            "bad",
            0,
            token("cw"),
            token("setup.axis.deployment.0.group.location"),
            token("C4218")
        )
        .is_err()
    );
    assert_eq!(capture_tree(&save).unwrap(), before);
    for (version, side, id, cell) in [
        (0, "axis", "setup.axis.deployment.0.group.location", "C4218"),
        (
            1,
            "axis",
            "setup.axis.deployment.0.supplemental-roster",
            "C4218",
        ),
        (
            2,
            "axis",
            "setup.axis.deployment.22.saharan-location",
            "C0414",
        ),
        (
            3,
            "cw",
            "setup.cw.deployment.11.alexandria-location",
            "E3613",
        ),
        (
            4,
            "cw",
            "setup.cw.deployment.14.unit.0.free-location",
            "D0101",
        ),
        (5, "cw", "setup.cw.deployment.1.unit.0.location", "C3926"),
    ] {
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("confirm-{version}"),
                version,
                token(side),
                token(id),
                token(cell)
            )
            .is_ok()
        );
    }
    for (uid, current, location) in [
        ("unit:it:129th-infantry-bn", 5, "C4218"),
        ("unit:it:im-tank-bn", 7, "C4218"),
        ("unit:it:meharisiti-camel-cavalry", 2, "C0414"),
        ("unit:cw:27-nz", 2, "E3613"),
        ("unit:cw:8-med", 4, "D0101"),
    ] {
        let record = store.store().state().confirmed_opening_toe(uid).unwrap();
        assert_eq!(record.current_toe_points, current);
        assert_eq!(record.location_id, location);
    }
    for uid in [
        "unit:it:1st-ccnn-div-hq",
        "unit:it:saharan-artillery-battery",
        "unit:cw:1-fr-mtr-marine",
        "unit:cw:11-hus",
    ] {
        assert!(store.store().state().confirmed_opening_toe(uid).is_none());
    }
    drop(store);
    let after = capture_tree(&save).unwrap();
    let (reopened, _) = load_session_store(&repository, &policy).unwrap();
    assert_eq!(
        reopened
            .store()
            .state()
            .confirmed_opening_toe("unit:cw:8-med")
            .unwrap()
            .current_toe_points,
        4
    );
    for side in ["axis", "cw"] {
        let other = if side == "axis" { "cw" } else { "axis" };
        let snapshot = view(side);
        assert_eq!(snapshot["schema"], expected_hotseat_view_schema(&contract));
        assert_eq!(snapshot["session_binding"]["store_version"], 6);
        assert_eq!(snapshot["start_eligible"], false);
        let rows = snapshot["own"]["opening_toe"].as_array().unwrap();
        assert_eq!(rows.len(), pool[side].as_array().unwrap().len());
        for r in rows {
            let evidence = pool[side]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["unit_id"] == r["unit_id"])
                .unwrap();
            let requirement = snapshot["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|q| q["id"] == r["requirement_id"])
                .unwrap();
            assert_eq!(r["recorded_location"], requirement["recorded_value"]);
            assert_eq!(
                r["confirmed_current_toe_points"],
                if requirement["recorded_value"].is_null() {
                    Value::Null
                } else {
                    evidence["current_toe_points"].clone()
                }
            );
        }
        for r in pool[other].as_array().unwrap() {
            assert!(!rows.iter().any(|own| own["unit_id"] == r["unit_id"]));
        }
        assert_eq!(
            validate_client_hotseat_view(root, &snapshot.to_string(), side),
            snapshot
        );
        for key in [
            "recorded_location",
            "current_toe_points",
            "confirmed_current_toe_points",
            "printed_maximum_toe",
            "requirement_id",
        ] {
            let mut bad = snapshot.clone();
            bad["own"]["opening_toe"][0][key] = json!("forged");
            assert!(
                !run_client_hotseat_view_parser(root, &bad.to_string(), side)
                    .status
                    .success()
            );
        }
        let mut leak = snapshot.clone();
        leak["own"]["opening_toe"][0] = pool[other][0].clone();
        assert!(
            !run_client_hotseat_view_parser(root, &leak.to_string(), side)
                .status
                .success()
        );
    }
    assert_eq!(capture_tree(&save).unwrap(), after);
    for key in [
        "current_toe_points",
        "printed_maximum_toe",
        "requirement_id",
        "unresolved_reason",
        "weapon_system_points",
    ] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["opening_toe"]["by_side"]["axis"][0][key] = json!("forged");
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
}

#[test]
fn exact_pre_toe_refinements_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_toe_refinements");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "f8530fed0ba5575ec78ff17df61011397c98d982",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v25-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v25 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v25");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v25");
        assert!(view["own"].get("opening_toe_refinements").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_toe_refinements_confirm_special_bounds_and_hq_own_components() {
    use cna_runtime::session_handoff::apply_setup_record;
    use cna_runtime::source_setup_contract::OpeningToeRefinementScope;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("refinements.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let pool = &contract["opening_toe_refinements"]["by_side"];
    for (side, count, total) in [("axis", 43, 211), ("cw", 10, 42)] {
        let rows = pool[side].as_array().unwrap();
        assert_eq!(rows.len(), count);
        assert_eq!(
            rows.iter()
                .map(|r| r["current_toe_points"].as_u64().unwrap())
                .sum::<u64>(),
            total
        );
    }
    let save = temp.path().join("refinements-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize refinements",
    );
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let repository = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repository, &policy).unwrap();
    let view = |side| {
        let output = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "view refinements");
        assert!(
            output.stdout.len() < 256 * 1024,
            "owner view fits client limit"
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    for side in ["axis", "cw"] {
        let pending = view(side);
        assert!(
            pending["own"]["opening_toe_refinements"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["recorded_location"].is_null()
                    && r["confirmed_current_toe_points"].is_null())
        );
        assert_eq!(
            validate_client_hotseat_view(root, &pending.to_string(), side),
            pending
        );
    }
    assert!(
        store
            .store()
            .state()
            .confirmed_opening_toe_refinement("unit:it:201st-artillery-regt")
            .is_none()
    );
    let token = |v: &str| SessionToken::new(v).unwrap();
    let before = capture_tree(&save).unwrap();
    assert!(
        apply_setup_record(
            &mut store,
            &policy,
            "bad",
            0,
            token("cw"),
            token("setup.axis.deployment.0.group.location"),
            token("C4218")
        )
        .is_err()
    );
    assert_eq!(capture_tree(&save).unwrap(), before);
    for (version, side, id, cell) in [
        (0, "axis", "setup.axis.deployment.0.group.location", "C4218"),
        (
            1,
            "axis",
            "setup.axis.deployment.0.supplemental-roster",
            "C4218",
        ),
        (
            2,
            "axis",
            "setup.axis.deployment.10.group.location",
            "C4807",
        ),
        (
            3,
            "axis",
            "setup.axis.deployment.22.saharan-location",
            "C0414",
        ),
        (4, "cw", "setup.cw.deployment.4.unit.0.location", "C3520"),
        (5, "cw", "setup.cw.deployment.1.unit.0.location", "C3926"),
        (6, "cw", "setup.cw.deployment.10.unit.0.location", "E1829"),
    ] {
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("confirm-{version}"),
                version,
                token(side),
                token(id),
                token(cell)
            )
            .is_ok()
        );
    }
    for (uid, current, location) in [
        ("unit:it:201st-artillery-regt", 11, "C4218"),
        ("unit:it:219th-legion-hq", 1, "C4218"),
        ("unit:it:1st-ccnn-div-hq", 1, "C4218"),
        ("unit:it:2nd-tobruk-cd-arty-group", 12, "C4807"),
        ("unit:it:libyan-tank-command-hq", 1, "C4807"),
        ("unit:it:saharan-artillery-battery", 5, "C0414"),
        ("unit:cw:1-rtr", 7, "C3520"),
        ("unit:cw:1-fr-mtr-marine", 1, "C3926"),
        ("unit:cw:16th-infantry-bde-hq", 3, "E1829"),
    ] {
        let refinement = store
            .store()
            .state()
            .confirmed_opening_toe_refinement(uid)
            .unwrap();
        assert_eq!(refinement.evidence.current_toe_points, current);
        if uid == "unit:it:2nd-tobruk-cd-arty-group" {
            assert_eq!(
                serde_json::to_value(&refinement.evidence.component_limits[0]).unwrap(),
                json!({"role":"artillery-toe","current":6,"maximum":null})
            );
        }

        assert_eq!(refinement.location_id, location);
        assert!(
            store.store().state().confirmed_opening_toe(uid).is_none(),
            "v25 remains immutable"
        );
    }
    assert_eq!(
        store
            .store()
            .state()
            .confirmed_opening_toe_refinement("unit:it:libyan-tank-command-hq")
            .unwrap()
            .evidence
            .scope,
        OpeningToeRefinementScope::HeadquartersOwnComponent
    );
    assert!(
        store
            .store()
            .state()
            .confirmed_opening_toe_refinement("unit:it:1st-libyan-infantry-hq")
            .is_none()
    );
    drop(store);
    let after = capture_tree(&save).unwrap();
    let (reopened, _) = load_session_store(&repository, &policy).unwrap();
    assert_eq!(
        reopened
            .store()
            .state()
            .confirmed_opening_toe_refinement("unit:it:saharan-artillery-battery")
            .unwrap()
            .evidence
            .current_toe_points,
        5
    );
    for side in ["axis", "cw"] {
        let other = if side == "axis" { "cw" } else { "axis" };
        let snapshot = view(side);
        assert_eq!(snapshot["schema"], expected_hotseat_view_schema(&contract));
        assert_eq!(snapshot["session_binding"]["store_version"], 7);
        assert_eq!(snapshot["start_eligible"], false);
        let rows = snapshot["own"]["opening_toe_refinements"]
            .as_array()
            .unwrap();
        assert_eq!(rows.len(), pool[side].as_array().unwrap().len());
        for r in rows {
            let requirement = snapshot["own"]["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|q| q["id"] == r["requirement_id"])
                .unwrap();
            assert_eq!(r["recorded_location"], requirement["recorded_value"]);
            assert_eq!(
                r["confirmed_current_toe_points"],
                if requirement["recorded_value"].is_null() {
                    Value::Null
                } else {
                    r["current_toe_points"].clone()
                }
            );
        }
        assert_eq!(
            validate_client_hotseat_view(root, &snapshot.to_string(), side),
            snapshot
        );
        for key in [
            "recorded_location",
            "current_toe_points",
            "confirmed_current_toe_points",
            "component_limits",
            "scope",
        ] {
            let mut bad = snapshot.clone();
            bad["own"]["opening_toe_refinements"][0][key] = json!("forged");
            assert!(
                !run_client_hotseat_view_parser(root, &bad.to_string(), side)
                    .status
                    .success()
            );
        }
        let mut leak = snapshot.clone();
        leak["own"]["opening_toe_refinements"][0] = pool[other][0].clone();
        assert!(
            !run_client_hotseat_view_parser(root, &leak.to_string(), side)
                .status
                .success()
        );
    }
    assert_eq!(capture_tree(&save).unwrap(), after);
    for key in [
        "current_toe_points",
        "component_limits",
        "scope",
        "weapon_system_points",
    ] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["opening_toe_refinements"]["by_side"]["axis"][0][key] =
            json!("forged");
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
}

#[test]
fn exact_pre_motorisation_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "09db4004314858494ecbbd226037f7eb9690765d",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v26-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v26 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v26");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v26");
        assert!(view["own"].get("opening_motorisation").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_opening_motorisation_conserves_points_after_base() {
    use cna_runtime::session_handoff::apply_setup_record;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let contract_path = temp.path().join("motorisation.json");
    let selection =
        produce_public_hotseat(root, &contract_path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&contract_path).unwrap()).unwrap();
    let rows = contract["opening_motorisation"]["by_side"]["cw"]
        .as_array()
        .unwrap();
    let save = temp.path().join("motorisation-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize motorisation",
    );
    let verified =
        verify_setup_hotseat_contract(&contract_path, &selection.scenario, &selection.mode)
            .unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let repository = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repository, &policy).unwrap();
    let token = |v: &str| SessionToken::new(v).unwrap();
    let mut version = 0;
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let base = row["base_requirement_id"].as_str().unwrap();
        let cell = row["location"].as_str().unwrap();
        assert!(
            store
                .store()
                .state()
                .confirmed_opening_motorisation(row["unit_id"].as_str().unwrap())
                .is_none()
        );
        let before = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("early-{version}"),
                version,
                token("cw"),
                token(id),
                token(cell)
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("base-{version}"),
                version,
                token("cw"),
                token(base),
                token(cell)
            )
            .is_ok()
        );
        version += 1;
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("attach-{version}"),
                version,
                token("cw"),
                token(id),
                token(cell)
            )
            .is_ok()
        );
        version += 1;
        assert_eq!(
            store
                .store()
                .state()
                .confirmed_opening_motorisation(row["unit_id"].as_str().unwrap()),
            Some(row)
        );
        let before = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("duplicate-{version}"),
                version,
                token("cw"),
                token(id),
                token(cell)
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
        assert_eq!(
            row["attached_points"].as_u64().unwrap() + row["pending_points"].as_u64().unwrap(),
            row["pool_points"].as_u64().unwrap()
        );
        assert_eq!(
            row["transport_points"].as_u64().unwrap()
                + row["nontransport_attached_points"].as_u64().unwrap(),
            row["attached_points"].as_u64().unwrap()
        );
    }
    for side in ["axis", "cw"] {
        let out = invoke_hotseat(
            &save,
            &contract_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&out, "reopen motorisation");
        let view: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(view["schema"], expected_hotseat_view_schema(&contract));
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        let rows = view["own"]["opening_motorisation"].as_array().unwrap();
        assert_eq!(rows.len(), if side == "cw" { 5 } else { 0 });
        assert!(rows.iter().all(|r| r["confirmed"] == true));
        if side == "cw" {
            let mut forged = view.clone();
            forged["own"]["opening_motorisation"][0]["attached_points"] = json!(999);
            assert!(
                !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                    .status
                    .success()
            );
        } else {
            let mut forged = view.clone();
            forged["own"]["opening_motorisation"] =
                contract["opening_motorisation"]["by_side"]["cw"].clone();
            assert!(
                !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                    .status
                    .success()
            );
        }
    }
    let mut raw = serde_json::to_value(&policy).unwrap();
    raw["setup_contract"]["opening_motorisation"]["by_side"]["cw"][0]["attached_points"] =
        json!(999);
    refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(raw).unwrap()).is_err());
}

#[test]
fn exact_pre_motorisation_distribution_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_motorisation_distributions");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "87e59af2bb69481d6335fd71c06e29e874c8e6bd",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v27-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v27 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v27");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v27");
        assert!(
            view["own"]
                .get("opening_motorisation_distributions")
                .is_none()
        );
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_motorisation_distributions_conserve_and_enforce_priority() {
    use cna_runtime::session_handoff::apply_setup_record;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("distributions.json");
    let selection = produce_public_hotseat(root, &path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let pool = &contract["opening_motorisation_distributions"]["by_side"];
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    for alternate in [false, true] {
        let save = temp.path().join(format!("save-{alternate}"));
        assert_success(
            &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
            "initialise distribution",
        );
        let repo = FileSaveRepository::new(&save).unwrap();
        let (mut store, _) = load_session_store(&repo, &policy).unwrap();
        let mut version = 0;
        for side in if alternate {
            vec!["cw"]
        } else {
            vec!["axis", "cw"]
        } {
            for row in pool[side].as_array().unwrap() {
                let id = row["id"].as_str().unwrap();
                let rec = row["recipients"].as_array().unwrap();
                let mut points = rec
                    .iter()
                    .map(|r| r["minimum_points"].as_u64().unwrap())
                    .collect::<Vec<_>>();
                let rem = row["distribution_points"].as_u64().unwrap() - points.iter().sum::<u64>();
                if side == "cw" && !alternate {
                    points[1] = 6;
                    points[2] = rem - 6;
                } else {
                    *points.last_mut().unwrap() += rem;
                }
                let value = format!(
                    "alloc-{}",
                    points
                        .iter()
                        .map(u64::to_string)
                        .collect::<Vec<_>>()
                        .join("-")
                );
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("early-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
                // v27 CW priority gates require its rifle brigade base first.
                if side == "cw" {
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("rifle-{version}"),
                            version,
                            token(side),
                            token("setup.cw.deployment.5.unit.0.location"),
                            token("C3320")
                        )
                        .is_ok()
                    );
                    version += 1;
                }
                for p in row["prerequisites"].as_array().unwrap() {
                    let prerequisite = p["id"].as_str().unwrap();
                    let cell = p["value"].as_str().unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("prereq-{version}"),
                            version,
                            token(side),
                            token(prerequisite),
                            token(cell)
                        )
                        .is_ok()
                    );
                    version += 1;
                }
                for (actor, bad) in [
                    (if side == "cw" { "axis" } else { "cw" }, value.as_str()),
                    (side, "alloc-0"),
                    (side, "alloc-999-1"),
                    (side, "alloc-unknown-unit"),
                ] {
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("bad-{version}"),
                            version,
                            token(actor),
                            token(id),
                            token(bad)
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                for delta in [-1_i64, 1] {
                    let mut wrong = points.clone();
                    let n = wrong.iter().position(|n| *n > 0).unwrap();
                    wrong[n] = (wrong[n] as i64 + delta) as u64;
                    let bad = format!(
                        "alloc-{}",
                        wrong
                            .iter()
                            .map(u64::to_string)
                            .collect::<Vec<_>>()
                            .join("-")
                    );
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("conserve-{version}-{delta}"),
                            version,
                            token(side),
                            token(id),
                            token(&bad)
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("stale-{version}"),
                        version - 1,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
                if id == "setup.axis.deployment.6.motorisation-distribution" {
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            "priority-bypass",
                            version,
                            token(side),
                            token(id),
                            token("alloc-0-0-0-0-35")
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("distribute-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_ok()
                );
                version += 1;
                let saved = store
                    .store()
                    .state()
                    .confirmed_opening_motorisation_distribution(id)
                    .unwrap();
                assert_eq!(
                    saved
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r["attached_points"].as_u64().unwrap())
                        .sum::<u64>(),
                    row["distribution_points"].as_u64().unwrap()
                );
                if side == "cw" {
                    assert_eq!(saved[1]["transport_points"], if alternate { 0 } else { 6 });
                }
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("duplicate-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
            }
        }
        for side in ["axis", "cw"] {
            let out = invoke_hotseat(
                &save,
                &path,
                &selection,
                "source-hotseat-view",
                &viewer_side_arguments(side),
            );
            assert_success(&out, "reopen distribution");
            let view: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(view["schema"], expected_hotseat_view_schema(&contract));
            assert_eq!(
                validate_client_hotseat_view(root, &view.to_string(), side),
                view
            );
            let rows = view["own"]["opening_motorisation_distributions"]
                .as_array()
                .unwrap();
            assert_eq!(rows.len(), if side == "cw" { 1 } else { 6 });
            let mut forged = view.clone();
            forged["own"]["opening_motorisation_distributions"][0]["distribution_points"] =
                json!(999);
            assert!(
                !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                    .status
                    .success()
            );
        }
    }
    let mut raw = serde_json::to_value(&policy).unwrap();
    raw["setup_contract"]["opening_motorisation_distributions"]["by_side"]["axis"][0]["distribution_points"] =
        json!(99);
    refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(raw).unwrap()).is_err());
}

#[test]
fn exact_pre_remaining_motorisation_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    projection
        .as_object_mut()
        .unwrap()
        .remove("remaining_motorisation_distributions");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "8b6b0a67dabd9f7298784ee20055679691ee86b8",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v28-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v28 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v28");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v28");
        assert!(
            view["own"]
                .get("remaining_motorisation_distributions")
                .is_none()
        );
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_remaining_motorisation_pools_conserve_and_bind_location() {
    use cna_runtime::session_handoff::apply_setup_record;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("remaining.json");
    let selection = produce_public_hotseat(root, &path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let pool = &contract["remaining_motorisation_distributions"]["by_side"];
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    for alternate in [false, true] {
        let save = temp.path().join(format!("save-{alternate}"));
        assert_success(
            &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
            "initialise remaining",
        );
        let repo = FileSaveRepository::new(&save).unwrap();
        let (mut store, _) = load_session_store(&repo, &policy).unwrap();
        let mut version = 0;
        for side in if alternate {
            vec!["cw"]
        } else {
            vec!["axis", "cw"]
        } {
            let place = |store: &mut _, version: &mut u64, id: &str, value: &str| {
                assert!(
                    apply_setup_record(
                        store,
                        &policy,
                        &format!("prereq-{version}"),
                        *version,
                        token(side),
                        token(id),
                        token(value)
                    )
                    .is_ok()
                );
                *version += 1;
            };
            let first = pool[side].as_array().unwrap().first().unwrap();
            let first_id = first["id"].as_str().unwrap();
            let n = first["recipients"].as_array().unwrap().len();
            let first_value = format!(
                "alloc-{}",
                std::iter::once(first["distribution_points"].as_u64().unwrap().to_string())
                    .chain(std::iter::repeat_n("0".to_owned(), n - 1))
                    .collect::<Vec<_>>()
                    .join("-")
            );
            let before = capture_tree(&save).unwrap();
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    "before-priority",
                    version,
                    token(side),
                    token(first_id),
                    token(&first_value)
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), before);
            if side == "axis" {
                place(
                    &mut store,
                    &mut version,
                    "setup.axis.deployment.6.group.location",
                    "C3617",
                );
                place(
                    &mut store,
                    &mut version,
                    "setup.axis.deployment.6.supplemental-roster",
                    "C3617",
                );
                place(
                    &mut store,
                    &mut version,
                    "setup.axis.deployment.6.motorisation-distribution",
                    "alloc-5-5-5-20-0",
                );
            } else {
                place(
                    &mut store,
                    &mut version,
                    "setup.cw.deployment.2.group.location",
                    "C3922",
                );
                place(
                    &mut store,
                    &mut version,
                    "setup.cw.deployment.2.motorisation-confirmation",
                    "C3922",
                );
                place(
                    &mut store,
                    &mut version,
                    "setup.cw.deployment.5.unit.0.location",
                    "C3320",
                );
                place(
                    &mut store,
                    &mut version,
                    "setup.cw.deployment.5.motorisation-confirmation",
                    "C3320",
                );
            }
            for row in pool[side].as_array().unwrap() {
                let id = row["id"].as_str().unwrap();
                let nz = id == "setup.cw.deployment.11.motorisation-distribution";
                if alternate && !nz {
                    continue;
                }
                let rec = row["recipients"].as_array().unwrap();
                let total = row["distribution_points"].as_u64().unwrap();
                let mut points = vec![0; rec.len()];
                points[if alternate { rec.len() - 1 } else { 0 }] = total;
                let encode = |p: &[u64]| {
                    format!(
                        "alloc-{}",
                        p.iter().map(u64::to_string).collect::<Vec<_>>().join("-")
                    )
                };
                let value = encode(&points);
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("early-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
                for pre in row["prerequisites"].as_array().unwrap() {
                    let req = pre["id"].as_str().unwrap();
                    if pre["recorded"] == true || req.ends_with(".motorisation-confirmation") {
                        continue;
                    }
                    let cell =
                        pre["value"]
                            .as_str()
                            .unwrap_or(if alternate { "E3714" } else { "E3613" });
                    if nz {
                        let before = capture_tree(&save).unwrap();
                        assert!(
                            apply_setup_record(
                                &mut store,
                                &policy,
                                "forged-nz-location",
                                version,
                                token(side),
                                token(req),
                                token("E1430")
                            )
                            .is_err()
                        );
                        assert_eq!(capture_tree(&save).unwrap(), before);
                    }
                    place(&mut store, &mut version, req, cell);
                }
                for (actor, bad) in [
                    (if side == "cw" { "axis" } else { "cw" }, value.clone()),
                    (side, "alloc-unknown-unit".to_owned()),
                    (side, "alloc-0".to_owned()),
                ] {
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("bad-{version}"),
                            version,
                            token(actor),
                            token(id),
                            token(&bad)
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                for delta in [-1_i64, 1] {
                    let mut wrong = points.clone();
                    let i = wrong.iter().position(|n| *n > 0).unwrap();
                    wrong[i] = (wrong[i] as i64 + delta) as u64;
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("conserve-{version}-{delta}"),
                            version,
                            token(side),
                            token(id),
                            token(&encode(&wrong))
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("stale-{version}"),
                        version - 1,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
                place(&mut store, &mut version, id, &value);
                let saved = store
                    .store()
                    .state()
                    .confirmed_opening_motorisation_distribution(id)
                    .unwrap();
                assert_eq!(
                    saved
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r["attached_points"].as_u64().unwrap())
                        .sum::<u64>(),
                    total
                );
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("dup-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
            }
        }
        for side in ["axis", "cw"] {
            let out = invoke_hotseat(
                &save,
                &path,
                &selection,
                "source-hotseat-view",
                &viewer_side_arguments(side),
            );
            assert_success(&out, "reopen remaining");
            let view: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(view["schema"], expected_hotseat_view_schema(&contract));
            assert!(out.stdout.len() < 256 * 1024);
            assert_eq!(
                validate_client_hotseat_view(root, &view.to_string(), side),
                view
            );
            let rows = view["own"]["remaining_motorisation_distributions"]
                .as_array()
                .unwrap();
            assert_eq!(rows.len(), if side == "axis" { 6 } else { 5 });
            if side == "cw" {
                let nz = rows.last().unwrap();
                assert_eq!(
                    nz["recorded_location"],
                    if alternate { "E3714" } else { "E3613" }
                );
                assert_eq!(
                    nz["allocations"][if alternate { 5 } else { 0 }]["attached_points"],
                    20
                );
            }
            let mut forged = view.clone();
            forged["own"]["remaining_motorisation_distributions"][0]["recorded_location"] =
                json!("E1430");
            assert!(
                !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                    .status
                    .success()
            );
        }
    }
    let mut raw = serde_json::to_value(&policy).unwrap();
    raw["setup_contract"]["remaining_motorisation_distributions"]["by_side"]["cw"][0]["distribution_points"] =
        json!(99);
    refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(raw).unwrap()).is_err());
}

#[test]
fn exact_pre_unattached_motorisation_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    projection
        .as_object_mut()
        .unwrap()
        .remove("unattached_motorisation_pools");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "e07d84845ae3d68991789d408ac0ad0df4b07f3d",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v29-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v29 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v29");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v29");
        assert!(view["own"].get("unattached_motorisation_pools").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_unattached_motorisation_all_pools_conserved_and_private() {
    use cna_runtime::session_handoff::apply_setup_record;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("unattached.json");
    let selection = produce_public_hotseat(root, &path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let pool = &contract["unattached_motorisation_pools"]["by_side"];
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    for alternate in [false, true] {
        let save = temp.path().join(format!("save-{alternate}"));
        assert_success(
            &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
            "initialise unattached",
        );
        let repo = FileSaveRepository::new(&save).unwrap();
        let (mut store, _) = load_session_store(&repo, &policy).unwrap();
        let mut version = 0;
        for side in ["axis", "cw"] {
            for row in pool[side].as_array().unwrap() {
                let id = row["id"].as_str().unwrap();
                let locations = row["locations"].as_array().unwrap();
                let total = row["points"].as_u64().unwrap();
                let first = locations[0].as_str().unwrap();
                let last = locations.last().unwrap().as_str().unwrap();
                let value = if alternate && locations.len() > 1 {
                    format!("at-{first}-1-{last}-{}", total - 1)
                } else {
                    format!("at-{first}-{total}")
                };
                assert!(
                    store
                        .store()
                        .state()
                        .confirmed_unattached_motorisation(id)
                        .is_none()
                );
                let invalid = [
                    (if side == "axis" { "cw" } else { "axis" }, value.clone()),
                    (side, format!("at-{first}-{}", total - 1)),
                    (side, format!("at-{first}-{}", total + 1)),
                    (side, format!("at-{first}-1-{first}-{}", total - 1)),
                    (side, format!("at-A0101-{total}")),
                    (side, format!("at-{first}-0")),
                    (side, format!("at-{first}-0{total}")),
                    (side, format!("at-{last}-1-{first}-{}", total - 1)),
                ];
                for (actor, bad) in invalid {
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("bad-{version}"),
                            version,
                            token(actor),
                            token(id),
                            token(&bad)
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                if version > 0 {
                    let before = capture_tree(&save).unwrap();
                    assert!(
                        apply_setup_record(
                            &mut store,
                            &policy,
                            &format!("stale-{version}"),
                            version - 1,
                            token(side),
                            token(id),
                            token(&value)
                        )
                        .is_err()
                    );
                    assert_eq!(capture_tree(&save).unwrap(), before);
                }
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("allocate-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_ok()
                );
                version += 1;
                let saved = store
                    .store()
                    .state()
                    .confirmed_unattached_motorisation(id)
                    .unwrap();
                assert_eq!(
                    saved
                        .iter()
                        .map(|r| r["points"].as_u64().unwrap())
                        .sum::<u64>(),
                    total
                );
                let before = capture_tree(&save).unwrap();
                assert!(
                    apply_setup_record(
                        &mut store,
                        &policy,
                        &format!("dup-{version}"),
                        version,
                        token(side),
                        token(id),
                        token(&value)
                    )
                    .is_err()
                );
                assert_eq!(capture_tree(&save).unwrap(), before);
            }
        }
        let before = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                "air-excluded",
                version,
                token("axis"),
                token("setup.axis.trucks.2.unattached-motorisation"),
                token("at-A4827-50")
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
        for side in ["axis", "cw"] {
            let out = invoke_hotseat(
                &save,
                &path,
                &selection,
                "source-hotseat-view",
                &viewer_side_arguments(side),
            );
            assert_success(&out, "reopen unattached");
            let view: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(view["schema"], expected_hotseat_view_schema(&contract));
            assert!(out.stdout.len() < 256 * 1024);
            assert_eq!(
                validate_client_hotseat_view(root, &view.to_string(), side),
                view
            );
            let projection = &view["own"]["unattached_motorisation_pools"];
            let rows = projection["pools"].as_array().unwrap();
            assert_eq!(rows.len(), if side == "axis" { 2 } else { 3 });
            assert_eq!(projection["air_facility_exclusion"]["points"], 50);
            let mut forged = view.clone();
            forged["own"]["unattached_motorisation_pools"]["pools"][0]["allocations"][0]["points"] =
                json!(999);
            assert!(
                !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                    .status
                    .success()
            );
            let mut leak = view.clone();
            leak["own"]["unattached_motorisation_pools"]["pools"] =
                pool[if side == "axis" { "cw" } else { "axis" }].clone();
            assert!(
                !run_client_hotseat_view_parser(root, &leak.to_string(), side)
                    .status
                    .success()
            );
        }
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
    let mut raw = serde_json::to_value(&policy).unwrap();
    raw["setup_contract"]["unattached_motorisation_pools"]["by_side"]["cw"][0]["points"] =
        json!(99);
    refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(raw).unwrap()).is_err());
}

#[test]
fn exact_pre_opening_completion_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_completion");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "5f7363786353354687c4f4c649c43a45e054484d",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v30-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v30 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v30");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v30");
        assert!(view["own"].get("opening_completion").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn exact_v38_effective_contract_remains_compiled_replayable() {
    assert_exact_effective_contract_replay(
        38,
        3,
        "--historical-v38",
        [
            "580fc707417868896dde6c8ddd7207bfd1e1343a72b62a97eea2d8c94ea79bc0",
            "30196e868c4e225379befe56037b7fac64f6de25223aeeb13748c037b415b635",
        ],
    );
}

#[test]
fn exact_v39_reviewed_contract_remains_compiled_replayable() {
    assert_exact_effective_contract_replay(
        39,
        4,
        "--historical-v39",
        [
            "27d3a6e1b2d481b2edb6d809f5cf7c7631d9c8dfc4291f71e80a8b9ebf56dd7d",
            "886f20804d2a6c160a54a20fcda714038c73a6a113fd1332d51eb38869c561da",
        ],
    );
}

fn assert_exact_effective_contract_replay(version: u8, gate: u8, flag: &str, digests: [&str; 2]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("historical.json");
    let result = Command::new(venv_python(root))
        .current_dir(root.join("vendor/cna"))
        .env_remove("PYTHONPATH")
        .env_remove("PYTHONHOME")
        .arg(root.join("scripts/setup_contract.py"))
        .args([
            "produce-hotseat",
            "--scenario",
            "scenario:grazianis-offensive",
            "--mode",
            "land-only",
            flag,
            "--out",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert_success(&result, "produce historical effective contract");
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        contract["opening_unit_materialization"]["schema_version"],
        gate
    );
    assert!(digests.contains(&contract["contract_sha256"].as_str().unwrap()));
    let selection = HotseatSelection {
        scenario: "scenario:grazianis-offensive".to_owned(),
        other_scenario: String::new(),
        mode: "land-only".to_owned(),
        requirements: Vec::new(),
        initial_supplies: Vec::new(),
        conditional_reserve_candidates: Vec::new(),
        scheduled_arrivals: Vec::new(),
    };
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let save = temp.path().join("historical-save");
    assert_success(
        &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
        "init original historical effective contract",
    );
    let repo = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repo, &policy).unwrap();
    cna_runtime::session_handoff::apply_setup_record(
        &mut store,
        &policy,
        "historical-retained-bardia",
        0,
        SessionToken::new("axis").unwrap(),
        SessionToken::new("setup.axis.deployment.9.group.location").unwrap(),
        SessionToken::new("C4321").unwrap(),
    )
    .unwrap();
    let (reopened, _) = load_session_store(&repo, &policy).unwrap();
    let id = cna_clock::entities::RuntimeUnitId::new("unit:it:8th-gaf-s-di-c-arty-regt").unwrap();
    let strength = &reopened
        .store()
        .state()
        .materialized_opening_unit(&id)
        .unwrap()
        .strength;
    if version == 38 {
        assert!(matches!(
            strength,
            cna_runtime::session_handoff::PromotedOpeningStrength::Unknown(_)
        ));
    } else {
        assert_eq!(strength.counter_points(), Some(4));
        let conditional =
            cna_clock::entities::RuntimeUnitId::new("unit:it:30th-gaf-s-di-c-hq").unwrap();
        let saved = reopened
            .store()
            .state()
            .materialized_opening_unit(&conditional)
            .unwrap();
        assert!(matches!(
            &saved.strength,
            cna_runtime::session_handoff::PromotedOpeningStrength::Unknown(_)
        ));
        assert_eq!(
            reopened
                .store()
                .state()
                .opening_conditional_defense_status("axis", &conditional)
                .unwrap(),
            None
        );
    }
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let result = invoke_hotseat(
            &save,
            &path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&result, "reopen exact historical contract");
        let view: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(view["schema"], format!("cna-local-hotseat-view/v{version}"));
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(view["start_eligible"], false);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
    }
    assert_eq!(capture_tree(&save).unwrap(), before);
}

#[test]
fn effective_land_mode_rehashed_tamper_rejected_by_raw_policy() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("land-mode.json");
    let selection =
        produce_public_hotseat_version(root, &path, Some("scenario:grazianis-offensive"), true);
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    // Exercise both exact source-produced authority variants on every CI host.
    // A real Git autocrlf checkout changes only this file's size and SHA-256.
    let original = serde_json::to_value(&policy).unwrap();
    let mut variants = Vec::new();
    for (size, authority, effective_digest) in [
        (
            9112,
            "acde2009fcfd9c5ee2e24d2b79d516a63248bbe26084edc4903361fd407eb668",
            "a763cc2a9360d8b421264307af3d034702ac32c0405b18eeb3abb6f622272d2a",
        ),
        (
            9184,
            "b5e285a3d4c30c9522dc1cba83be3b487fc59fc31f403166ae5729b37fd5bc42",
            "e25b996ec23fd0078f0ff4bed679a169d35c3ccb091af30933ef3422c3c620f9",
        ),
    ] {
        let mut raw = original.clone();
        raw["setup_contract"]["mode_authority"]["size_bytes"] = json!(size);
        raw["setup_contract"]["mode_authority"]["sha256"] = json!(authority);
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        assert_eq!(raw["setup_contract"]["contract_sha256"], effective_digest);
        let alternate: SessionPolicy = serde_json::from_value(raw.clone()).unwrap();
        assert!(SessionState::new(alternate).is_ok());
        variants.push(raw);
    }
    assert!(variants.iter().any(|raw| raw == &original));
    // A rehashed authority with the other platform's size or an arbitrary
    // digest is not either authenticated complete body.
    for mut raw in variants {
        raw["setup_contract"]["mode_authority"]["size_bytes"] = json!(9113);
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }

    for (side, uid) in [
        ("axis", "unit:it:8th-gaf-s-di-c-arty-regt"),
        ("cw", "unit:cw:17-aus-hq"),
    ] {
        let mut raw = original.clone();
        let refinements = raw["setup_contract"]["opening_toe_refinements"]["by_side"][side]
            .as_array_mut()
            .unwrap();
        let row = refinements
            .iter_mut()
            .find(|r| r["unit_id"] == uid)
            .unwrap();
        row["current_toe_points"] = json!(99);
        let digest =
            canonical_state_hash(&raw["setup_contract"]["opening_toe_refinements"]).unwrap();
        raw["setup_contract"]["opening_unit_materialization"]["source_pool_sha256"]["opening_toe_refinements"] =
            json!(digest.strip_prefix("sha256:").unwrap());
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw).unwrap();
        assert!(SessionState::new(rejected).is_err());
    }
    for (field, unit, claimed) in [
        ("excluded_counters", "unit:it:benina-aa-battery", 0),
        ("removed_mixed_toe", "unit:it:201st-artillery-regt", 0),
    ] {
        let mut raw = serde_json::to_value(&policy).unwrap();
        raw["setup_contract"]["opening_unit_materialization"]["land_only_aa"][field][unit] =
            json!(claimed);
        refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
        let rejected: SessionPolicy = serde_json::from_value(raw.clone()).unwrap();
        assert!(SessionState::new(rejected).is_err());
        let invalid = temp.path().join(format!("{field}.json"));
        fs::write(
            &invalid,
            serde_json::to_vec(&raw["setup_contract"]).unwrap(),
        )
        .unwrap();
        assert!(
            verify_setup_hotseat_contract(&invalid, &selection.scenario, &selection.mode).is_err()
        );
    }
    let mut forged = original.clone();
    let group =
        &mut forged["setup_contract"]["opening_unit_materialization"]["conditional_normal_one"];
    let moved = group["headquarters"].as_array_mut().unwrap().pop().unwrap();
    group["engineers"].as_array_mut().unwrap().push(moved);
    refresh_hotseat_contract_digest(&mut forged["setup_contract"]);
    let rejected: SessionPolicy = serde_json::from_value(forged).unwrap();
    assert!(SessionState::new(rejected).is_err());
    // Actual opening placements promote the reviewed refinements, never a
    // guessed HQ aggregate. Verify owner snapshots and a freshly loaded save.
    use cna_clock::entities::RuntimeUnitId;
    use cna_runtime::session_handoff::{
        ConditionalDefenseStatus, PromotedOpeningStrength, apply_setup_records,
    };
    let save = temp.path().join("reviewed-strength-save");
    assert_success(
        &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
        "initialize reviewed strength",
    );
    let repo = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repo, &policy).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    let id = |s: &str| RuntimeUnitId::new(s).unwrap();
    let expected = [
        ("unit:it:8th-gaf-s-di-c-arty-regt", 4),
        ("unit:it:9th-gaf-s-di-c-arty-regt", 6),
        ("unit:it:10th-gaf-s-di-c-arty-regt", 7),
        ("unit:cw:1-a-s", 6),
    ];
    for (uid, _) in expected {
        assert!(
            store
                .store()
                .state()
                .materialized_opening_unit(&id(uid))
                .is_none()
        );
    }
    let axis = [
        (
            token("setup.axis.deployment.9.group.location"),
            token("C4321"),
        ),
        (
            token("setup.axis.deployment.0.group.location"),
            token("C4218"),
        ),
        (
            token("setup.axis.deployment.0.supplemental-roster"),
            token("C4218"),
        ),
    ];
    apply_setup_records(
        &mut store,
        &policy,
        "reviewed-axis",
        0,
        token("axis"),
        &axis,
    )
    .unwrap();
    let cw = [
        (
            token("setup.cw.deployment.10.unit.0.location"),
            token("E1829"),
        ),
        (
            token("setup.cw.deployment.10.supplemental-roster"),
            token("E1829"),
        ),
        (
            token("setup.cw.deployment.12.city-location"),
            token("E1430"),
        ),
    ];
    let version = store.store().version();
    apply_setup_records(
        &mut store,
        &policy,
        "reviewed-cw",
        version,
        token("cw"),
        &cw,
    )
    .unwrap();
    let (reopened, _) = load_session_store(&repo, &policy).unwrap();
    for (uid, hq) in [
        ("unit:it:30th-gaf-s-di-c-hq", true),
        ("unit:it:201st-engineer-bn", false),
    ] {
        let uid = id(uid);
        let saved = reopened
            .store()
            .state()
            .materialized_opening_unit(&uid)
            .unwrap();
        assert!(if hq {
            matches!(&saved.strength,PromotedOpeningStrength::ConditionalHeadquartersNormalOne(e) if e.printed_maximum_toe=="(1)")
        } else {
            matches!(&saved.strength,PromotedOpeningStrength::ConditionalEngineerNormalOne(e) if e.printed_maximum_toe=="(1)")
        });
        assert_eq!(saved.strength.counter_points(), None);
        assert_eq!(
            reopened
                .store()
                .state()
                .opening_conditional_defense_status("axis", &uid)
                .unwrap(),
            Some(ConditionalDefenseStatus::NoAuthenticatedAttack)
        );
        assert!(
            reopened
                .store()
                .state()
                .opening_conditional_defense_status("cw", &uid)
                .is_err()
        );
        assert_eq!(
            Some(saved),
            store.store().state().materialized_opening_unit(&uid)
        );
    }

    for (uid, points) in expected {
        let saved = reopened
            .store()
            .state()
            .materialized_opening_unit(&id(uid))
            .unwrap();
        assert_eq!(saved.strength.counter_points(), Some(points));
        assert_eq!(
            Some(saved),
            store.store().state().materialized_opening_unit(&id(uid))
        );
    }
    let hq = reopened
        .store()
        .state()
        .materialized_opening_unit(&id("unit:cw:17-aus-hq"))
        .unwrap();
    assert!(
        matches!(&hq.strength,PromotedOpeningStrength::HeadquartersOwnComponent(e) if e.current_toe_points==1)
    );
    assert_eq!(hq.strength.counter_points(), None);
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let out = invoke_hotseat(
            &save,
            &path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&out, "reopen reviewed owner view");
        let view: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v40");
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(view["start_eligible"], false);
        assert!(!view.to_string().contains(if side == "axis" {
            "unit:cw:17-aus-hq"
        } else {
            "unit:it:8th-gaf-s-di-c-arty-regt"
        }));
    }
    assert_eq!(capture_tree(&save).unwrap(), before);
}

#[test]
fn compiled_opening_completion_all_modeled_records_and_source_blockers() {
    use cna_runtime::session_handoff::{apply_setup_record, apply_setup_records, apply_start};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("completion.json");
    let selection =
        produce_public_hotseat_version(root, &path, Some("scenario:grazianis-offensive"), true);
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    assert_eq!(policy.requirements().len(), 113);
    let excluded = contract["opening_unit_materialization"]["land_only_aa"]["excluded_counters"]
        .as_object()
        .unwrap();
    assert_eq!(excluded.len(), 9);
    let save = temp.path().join("all-modeled-save");
    assert_success(
        &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
        "initialise completion",
    );
    let repo = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repo, &policy).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    let mut version = 0;
    let unchanged = capture_tree(&save).unwrap();
    for (side, id, loc) in [
        ("axis", "setup.axis.deployment.19.unit.0.location", "A4829"),
        ("cw", "setup.cw.deployment.14.unit.3.free-location", "D0101"),
    ] {
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                "excluded",
                0,
                token(side),
                token(id),
                token(loc)
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), unchanged);
    }
    use cna_clock::entities::{HexId, LocationNode, RuntimeUnitId, UnitLocation};
    use cna_runtime::session_handoff::{
        OpeningPaperAssignment, OpeningPhysicalBasis, PromotedOpeningActiveParent,
        PromotedOpeningStrength,
    };
    assert!(
        store
            .store()
            .state()
            .opening_unit_registry()
            .unwrap()
            .unwrap()
            .units()
            .is_empty()
    );

    use cna_runtime::session_handoff::OpeningCapability;
    assert!(
        store
            .store()
            .state()
            .opening_capabilities("axis")
            .unwrap()
            .unwrap()
            .is_empty()
    );
    for side in ["axis", "cw"] {
        let ledger = store
            .store()
            .state()
            .opening_logistics_ledger(side)
            .unwrap()
            .unwrap();
        assert!(
            ledger.attached.is_empty() && ledger.unattached.is_empty() && ledger.repairs.is_empty()
        );
        assert!(!ledger.no_extra_cargo_confirmed);
        assert_eq!(
            ledger.summary().unknown_ammo_supply_count,
            usize::from(side == "axis")
        );
    }
    for side in ["axis", "cw"] {
        let before = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("early-org-{side}"),
                version,
                token(side),
                token(&format!("setup.{side}.opening.organisation")),
                token("confirm-source-organisation")
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
    for side in ["axis", "cw"] {
        let id = format!("setup.{side}.opening.no-extra-cargo");
        let before = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("early-{side}"),
                version,
                token(side),
                token(&id),
                token("no-extra-cargo")
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
    for side in ["axis", "cw"] {
        let batch = |store: &mut _, version: &mut u64, records: Vec<(String, String)>| {
            if records.is_empty() {
                return;
            }
            let entries = records
                .iter()
                .map(|(id, value)| (token(id), token(value)))
                .collect::<Vec<_>>();
            let result = if entries.len() == 1 {
                apply_setup_record(
                    store,
                    &policy,
                    &format!("fixture-{version}"),
                    *version,
                    token(side),
                    entries[0].0.clone(),
                    entries[0].1.clone(),
                )
            } else {
                apply_setup_records(
                    store,
                    &policy,
                    &format!("fixture-{version}"),
                    *version,
                    token(side),
                    &entries,
                )
            };
            assert!(
                result.is_ok(),
                "fixture batch {records:?} failed: {:?}",
                result.err()
            );
            *version = store.store().version();
            // Supply promotion emits an additional event, use durable state version
            // rather than guessing from record count.
        };
        let mut placements = Vec::new();
        for r in contract["side_inputs"][side]["requirements"]
            .as_array()
            .unwrap()
        {
            placements.push((
                r["id"].as_str().unwrap().to_owned(),
                r["location"]["id"].as_str().unwrap().to_owned(),
            ));
        }
        for r in contract["fixed_groups"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            placements.push((
                r["id"].as_str().unwrap().to_owned(),
                r["location"]["id"].as_str().unwrap().to_owned(),
            ));
        }
        let free = &contract[format!("{side}_free_placements")];
        let mut cells = free["cell_limits"].as_object().unwrap().keys();
        for r in free["requirements"].as_array().unwrap() {
            placements.push((
                r["id"].as_str().unwrap().to_owned(),
                cells.next().unwrap().clone(),
            ));
        }
        if side == "axis" {
            placements.push((
                contract["saharan_opening_placement"]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                contract["saharan_opening_placement"]["locations"][0]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            ));
        } else {
            for (id, loc) in [
                ("setup.cw.deployment.12.city-location", "E1430"),
                ("setup.cw.deployment.13.city-location", "E1730"),
                ("setup.cw.deployment.11.alexandria-location", "E3613"),
                ("setup.cw.deployment.15.alexandria-marker-location", "E3714"),
            ] {
                placements.push((id.to_owned(), loc.to_owned()));
            }
        }
        for r in contract["supplemental_fixed_rosters"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            placements.push((
                r["id"].as_str().unwrap().to_owned(),
                r["location"].as_str().unwrap().to_owned(),
            ));
        }
        batch(&mut store, &mut version, placements);
        let registry = store
            .store()
            .state()
            .opening_unit_registry()
            .unwrap()
            .unwrap();
        assert_eq!(
            registry.units().len(),
            if side == "axis" { 211 } else { 276 }
        );
        assert_eq!(
            store.store().state().materialized_opening_unit_count(),
            registry.units().len()
        );
        let mut totals = [0, 0, 0, 0, 0];
        for owner in ["axis", "cw"] {
            for row in contract["opening_unit_registry"]["by_side"][owner]
                .as_array()
                .unwrap()
            {
                let uid = RuntimeUnitId::new(row["unit_id"].as_str().unwrap()).unwrap();
                if let Some((unit, meta)) = registry.get(&uid) {
                    let persisted = store
                        .store()
                        .state()
                        .materialized_opening_unit(&uid)
                        .unwrap();
                    assert_eq!(&persisted.state, unit);
                    assert_eq!(persisted.strength, meta.strength);
                    assert_eq!(persisted.requirement_id, meta.requirement_id);
                    totals[match persisted.strength {
                        PromotedOpeningStrength::Counter(_)
                        | PromotedOpeningStrength::RefinedCounter(_) => 0,
                        PromotedOpeningStrength::HeadquartersOwnComponent(_) => 1,
                        PromotedOpeningStrength::Unknown(_) => 2,
                        PromotedOpeningStrength::HeadquartersOwnComponentNotApplicable(_) => 3,
                        PromotedOpeningStrength::ConditionalHeadquartersNormalOne(_)
                        | PromotedOpeningStrength::ConditionalEngineerNormalOne(_) => 4,
                    }] += 1;
                }
            }
        }
        assert_eq!(
            totals,
            if side == "axis" {
                [166, 22, 0, 0, 23]
            } else {
                [217, 28, 0, 8, 23]
            }
        );

        if side == "cw" {
            let c = store
                .store()
                .state()
                .opening_capabilities("cw")
                .unwrap()
                .unwrap();
            let id = RuntimeUnitId::new("unit:cw:1-krrc").unwrap();
            assert_eq!(c[&id].movement_cpa, Some(10));
            assert!(c[&id].flags & OpeningCapability::ORGANISATION_UNRESOLVED != 0);
        }
        let mut motors = Vec::new();
        for r in contract["first_line_truck_splits"]["allocations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["side"] == side)
        {
            motors.push((
                r["requirement_id"].as_str().unwrap().to_owned(),
                r["choices"][0]["value"].as_str().unwrap().to_owned(),
            ));
        }
        for r in contract["opening_motorisation"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            motors.push((
                r["id"].as_str().unwrap().to_owned(),
                r["location"].as_str().unwrap().to_owned(),
            ));
        }
        for field in [
            "opening_motorisation_distributions",
            "remaining_motorisation_distributions",
        ] {
            for r in contract[field]["by_side"][side].as_array().unwrap() {
                let mut pts = r["recipients"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| r["minimum_points"].as_u64().unwrap())
                    .collect::<Vec<_>>();
                for (index, recipient) in r["recipients"].as_array().unwrap().iter().enumerate() {
                    pts[index] += match recipient["unit_id"].as_str().unwrap() {
                        "unit:cw:1-a-s" => 6,
                        "unit:it:8th-gaf-s-di-c-arty-regt" => 1,
                        "unit:it:9th-gaf-s-di-c-arty-regt" => 2,
                        "unit:it:10th-gaf-s-di-c-arty-regt" => 3,
                        _ => 0,
                    };
                }
                let rem = r["distribution_points"].as_u64().unwrap() - pts.iter().sum::<u64>();
                *pts.last_mut().unwrap() += rem;
                motors.push((
                    r["id"].as_str().unwrap().to_owned(),
                    format!(
                        "alloc-{}",
                        pts.iter().map(u64::to_string).collect::<Vec<_>>().join("-")
                    ),
                ));
            }
        }
        for r in contract["unattached_motorisation_pools"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            motors.push((
                r["id"].as_str().unwrap().to_owned(),
                format!(
                    "at-{}-{}",
                    r["locations"][0].as_str().unwrap(),
                    r["points"].as_u64().unwrap()
                ),
            ));
        }
        if side == "axis" {
            let mut bad = motors.clone();
            let row = bad
                .iter_mut()
                .find(|(id, _)| id == "setup.axis.deployment.9.motorisation-distribution")
                .unwrap();
            row.1.push_str("-0"); // extra slot is not in effective recipient whitelist
            let invalid = bad
                .iter()
                .map(|(id, value)| (token(id), token(value)))
                .collect::<Vec<_>>();
            let before = capture_tree(&save).unwrap();
            assert!(
                apply_setup_records(
                    &mut store,
                    &policy,
                    "excluded-motor-recipient",
                    version,
                    token(side),
                    &invalid
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        batch(&mut store, &mut version, motors);
        // Supply choices are applied individually because each promotion alters occupancy.
        for field in ["player_supply_groups", "opening_dummy_supply_groups"] {
            for r in contract[field]["groups"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["owner"] == side)
            {
                let id = r["requirement_id"].as_str().unwrap();
                let value = r["distribution_options"]
                    .as_array()
                    .and_then(|rs| rs.first())
                    .unwrap_or(&r["location_options"][0])
                    .as_str()
                    .unwrap();
                let result = apply_setup_record(
                    &mut store,
                    &policy,
                    &format!("supply-{version}"),
                    version,
                    token(side),
                    token(id),
                    token(value),
                );
                assert!(result.is_ok(), "supply {id} {value}: {:?}", result.err());
                version = store.store().version();
            }
        }
        if side == "axis" {
            let result = apply_setup_record(
                &mut store,
                &policy,
                &format!("reserve-{version}"),
                version,
                token(side),
                token("setup.axis.rule.60.31.autoblinda-40.reserve-candidate"),
                token("tobruk-replacement-reserve"),
            );
            assert!(result.is_ok());
            version = store.store().version();
        }
    }
    assert_eq!(store.store().state().missing_requirements().len(), 7);
    apply_setup_record(
        &mut store,
        &policy,
        "fleet-confirm",
        version,
        token("cw"),
        token("setup.cw.opening.fleet-ports"),
        token("alexandria-all"),
    )
    .unwrap();
    version = store.store().version();
    assert_eq!(store.store().state().missing_requirements().len(), 6);
    for side in ["axis", "cw"] {
        let cargo = format!("setup.{side}.opening.no-extra-cargo");
        let repair = format!("setup.{side}.opening.repair-facilities");
        let before = capture_tree(&save).unwrap();
        for (actor, id, value) in [
            (
                if side == "axis" { "cw" } else { "axis" },
                cargo.as_str(),
                "no-extra-cargo",
            ),
            (side, cargo.as_str(), "extra-cargo"),
            (side, repair.as_str(), "invented-facilities"),
        ] {
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    &format!("bad-{version}"),
                    version,
                    token(actor),
                    token(id),
                    token(value)
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("repair-{version}"),
                version,
                token(side),
                token(&repair),
                token("confirm-source-facilities")
            )
            .is_ok()
        );
        version = store.store().version();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("cargo-{version}"),
                version,
                token(side),
                token(&cargo),
                token("no-extra-cargo")
            )
            .is_ok()
        );
        version = store.store().version();
        assert!(store.store().state().confirmed_no_extra_opening_cargo(side));
        assert_eq!(
            store
                .store()
                .state()
                .confirmed_opening_repair_facilities(side)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            if side == "axis" { 3 } else { 8 }
        );
    }
    assert_eq!(store.store().state().missing_requirements().len(), 2);
    let mut axis_before_hidden_org = None;
    let audit_unit = RuntimeUnitId::new("unit:it:xviii-libyan-bn").unwrap();
    for side in ["axis", "cw"] {
        let id = format!("setup.{side}.opening.organisation");
        let claim = store
            .store()
            .state()
            .opening_organisation_view(side)
            .unwrap()
            .unwrap();
        assert_eq!(claim["confirmed"], false);
        assert_eq!(claim["dispositions"], Value::Null);
        let before = capture_tree(&save).unwrap();
        for (actor, value, expected_version) in [
            (
                if side == "axis" { "cw" } else { "axis" },
                "confirm-source-organisation",
                version,
            ),
            (side, "invented-organisation", version),
            (side, "confirm-source-organisation", version - 1),
        ] {
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    &format!("bad-org-{version}"),
                    expected_version,
                    token(actor),
                    token(&id),
                    token(value)
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("org-{version}"),
                version,
                token(side),
                token(&id),
                token("confirm-source-organisation")
            )
            .is_ok()
        );
        version = store.store().version();
        let before = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                &format!("dup-org-{version}"),
                version,
                token(side),
                token(&id),
                token("confirm-source-organisation")
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
        let own_preview = store
            .store()
            .state()
            .opening_map_preview("axis", &audit_unit, None)
            .unwrap();
        if side == "axis" {
            axis_before_hidden_org = Some(own_preview);
        } else {
            assert_eq!(
                axis_before_hidden_org.take(),
                Some(own_preview),
                "opponent hidden organisation cannot affect owner map preview"
            );
        }
    }
    for side in ["axis", "cw"] {
        let ledger = store
            .store()
            .state()
            .opening_logistics_ledger(side)
            .unwrap()
            .unwrap();
        let expected_allocations = if side == "axis" {
            vec![
                ("unit:it:8th-gaf-s-di-c-arty-regt", 1, 0),
                ("unit:it:9th-gaf-s-di-c-arty-regt", 2, 0),
                ("unit:it:10th-gaf-s-di-c-arty-regt", 3, 0),
            ]
        } else {
            vec![("unit:cw:1-a-s", 6, 6), ("unit:cw:2-qns", 14, 6)]
        };
        for (uid, attached, transport) in expected_allocations {
            let actual = ledger
                .attached
                .iter()
                .find(|r| r.unit.as_str() == uid)
                .unwrap();
            assert_eq!(
                (
                    actual.attached_points,
                    actual.transport_points,
                    actual.nontransport_points
                ),
                (attached, transport, attached - transport)
            );
        }
        let l = ledger.summary();
        assert_eq!(
            (
                l.first_line_points,
                l.transport_points,
                l.nontransport_points,
                l.unattached_points
            ),
            if side == "axis" {
                (305, 25, 280, 305)
            } else {
                (147, 37, 110, 115)
            }
        );
        assert_eq!(
            (
                l.regular_supply_count,
                l.known_fuel_points,
                l.known_ammo_points,
                l.unknown_ammo_supply_count,
                l.dummy_supply_count,
                l.repair_count
            ),
            if side == "axis" {
                (22, 1036, 375, 1, 6, 3)
            } else {
                (15, 810, 600, 0, 3, 8)
            }
        );
        assert!(l.no_extra_cargo_confirmed);
        if side == "axis" {
            let derna = &ledger.regular_supplies["opening:axis:derna:partial:1"];
            assert_eq!(derna.ammo_points, None);
            assert_eq!(derna.fuel_points, 10);
        }
    }
    if let Some(dir) = std::env::var_os("CNA_COMPLETION_FIXTURE_DIR") {
        let dir = PathBuf::from(dir);
        assert!(!dir.exists());
        fs::create_dir_all(&dir).unwrap();
        for (relative, bytes) in capture_tree(&save).unwrap() {
            let target = dir.join(relative);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, bytes).unwrap();
        }
    }
    let axis_stacks = store
        .store()
        .state()
        .opening_stack_snapshot("axis")
        .unwrap();
    let cw_stacks = store.store().state().opening_stack_snapshot("cw").unwrap();
    assert_eq!(axis_stacks.holding_box_counters, 23);
    assert_eq!(cw_stacks.holding_box_counters, 0);
    assert_eq!(
        axis_stacks
            .occupied
            .values()
            .map(|r| r.confirmed_counters)
            .sum::<u32>(),
        188
    );
    assert_eq!(
        cw_stacks
            .occupied
            .values()
            .map(|r| r.confirmed_counters)
            .sum::<u32>(),
        65
    );
    for stacks in [&axis_stacks, &cw_stacks] {
        for r in stacks.occupied.values() {
            assert_eq!(r.counted_roots + r.attached_counters, r.confirmed_counters);
            assert_eq!(r.sp_lower, r.roots.iter().map(|c| c.sp_lower).sum::<u32>());
            assert_eq!(r.sp_upper, r.roots.iter().map(|c| c.sp_upper).sum::<u32>());
            assert!(r.forced_exception_ceiling.is_none());
            assert_ne!(r.status, "discretionary-over-ceiling");
        }
    }
    let cairo = &cw_stacks.occupied[&HexId::new("E1730").unwrap()];
    assert_eq!(
        (
            cairo.sp_lower,
            cairo.sp_upper,
            cairo.terrain_ceiling,
            cairo.discretionary_counters
        ),
        (4, 4, Some(8), 4)
    );
    assert_eq!(
        (
            cairo.zoc_inputs.combat_sp_lower,
            cairo.zoc_inputs.combat_sp_upper
        ),
        (4, 4)
    );
    assert_eq!(
        (
            cairo.zoc_inputs.raw_defence_lower,
            cairo.zoc_inputs.raw_defence_upper
        ),
        (42, Some(48))
    );
    assert_eq!(
        cairo.zoc_inputs.qualification,
        "cohesion-and-availability-unresolved"
    );
    let french_stack = &cw_stacks.occupied[&HexId::new("C3926").unwrap()];
    assert_eq!((french_stack.sp_lower, french_stack.sp_upper), (0, 0));
    assert_eq!(
        french_stack.zoc_inputs.qualification,
        "below-input-threshold"
    );
    assert!(!french_stack.zoc_inputs.declaration_permitted);
    assert!(!french_stack.zoc_inputs.cohesion_known);
    assert!(
        axis_stacks
            .occupied
            .values()
            .any(|r| r.status == "terrain-bound-unresolved")
    );
    if let Some(path) = std::env::var_os("CNA_OPENING_STACK_AUDIT_FILE") {
        fs::write(
            path,
            serde_json::to_vec(&json!({"axis":axis_stacks.occupied,"cw":cw_stacks.occupied}))
                .unwrap(),
        )
        .unwrap();
    }
    use cna_runtime::map_geometry::{Direction, PreviewMode};
    let french = RuntimeUnitId::new("unit:cw:1-fr-mtr-marine").unwrap();
    let scots = RuntimeUnitId::new("unit:cw:2-sctgds").unwrap();
    let before_map = capture_tree(&save).unwrap();
    let geo = store
        .store()
        .state()
        .opening_map_preview("cw", &french, None)
        .unwrap();
    assert_eq!(geo.origin.id.as_str(), "C3926");
    assert_eq!(geo.supply_trace.trace_mode, "medium-truck");
    assert_eq!(geo.supply_trace.budget_cp_quarters, Some(40));
    assert!(!geo.supply_trace.trace_verified);
    let cairo_unit = RuntimeUnitId::new("unit:cw:1-ches").unwrap();
    let cairo_trace = store
        .store()
        .state()
        .opening_map_preview("cw", &cairo_unit, None)
        .unwrap();
    assert_eq!(cairo_trace.supply_trace.trace_mode, "foot-infantry");
    assert!(
        cairo_trace
            .supply_trace
            .normal
            .candidates
            .iter()
            .any(|c| c.stock.hex_id.as_str() == "E1830"
                && c.unit_to_dump.cp_quarters == 4
                && c.dump_to_unit.cp_quarters == 4)
    );
    assert!(
        cairo_trace
            .supply_trace
            .normal
            .candidates
            .iter()
            .all(|c| c.stock.hex_id.as_str() != "E1730" && !c.stock.regular.is_empty())
    );

    assert_eq!(geo.mode, PreviewMode::Motorised);
    assert_eq!(geo.movement_allowance, Some(20));
    assert_eq!(geo.neighbors.len(), 6);
    assert_eq!(geo.origin_stack.confirmed_counters, 1);
    assert_eq!(geo.origin_stack.sp_upper, 0);
    assert!(geo.neighbors.iter().all(|r| r.own_stack.is_some()));
    assert_eq!(geo.origin_supply.hex_id.as_str(), "C3926");
    assert!(!geo.origin_supply.expenditure_permitted);
    assert_eq!(geo.supply_tariff.ammo_half_points_defend, Some(1));
    assert_eq!(geo.supply_tariff.ammo_half_points_phasing_barrage, Some(4));
    assert!(!geo.supply_tariff.expenditure_permitted);
    assert!(geo.neighbors.iter().all(|r| r.own_supply.is_some()));
    use cna_runtime::opening_supply::DirectOpeningSupply;
    let axis_ledger = store
        .store()
        .state()
        .opening_logistics_ledger("axis")
        .unwrap()
        .unwrap();
    let derna = DirectOpeningSupply::at(&axis_ledger, &HexId::new("B5925").unwrap());
    assert_eq!(
        (
            derna.regular.len(),
            derna.known_fuel,
            derna.known_ammo,
            derna.unknown_ammo_count
        ),
        (1, 10, 0, 1)
    );
    assert_eq!(derna.regular[0].ammo_points, None);
    let bardia = DirectOpeningSupply::at(&axis_ledger, &HexId::new("C4321").unwrap());
    assert_eq!(
        (bardia.regular.len(), bardia.known_fuel, bardia.known_ammo),
        (2, 80, 20)
    );
    let cw_ledger = store
        .store()
        .state()
        .opening_logistics_ledger("cw")
        .unwrap()
        .unwrap();
    let matruh = DirectOpeningSupply::at(&cw_ledger, &HexId::new("D3714").unwrap());
    assert_eq!(
        (matruh.regular.len(), matruh.known_fuel, matruh.known_ammo),
        (5, 300, 200)
    );

    assert!(!geo.execution_permitted);
    let target = HexId::new("C3925").unwrap();
    let one = store
        .store()
        .state()
        .opening_map_preview("cw", &french, Some(&target))
        .unwrap();
    assert_eq!(one.neighbors[0].direction, Direction::W);
    assert_eq!(one.neighbors[0].base_terrain_cp, Some(2.0));
    use cna_runtime::map_geometry::{CrossingStatus, RouteKind};
    let track = geo
        .neighbors
        .iter()
        .find(|r| r.destination.id.as_str() == "C3826")
        .unwrap();
    assert_eq!(
        track
            .route_options
            .iter()
            .find(|r| r.route == RouteKind::Track)
            .unwrap()
            .normal
            .cp_quarters,
        Some(4)
    );
    assert_eq!(
        one.neighbors[0].route_options[0].normal.cp_quarters,
        Some(8)
    );
    let krrc = RuntimeUnitId::new("unit:cw:1-krrc").unwrap();
    let uphill = store
        .store()
        .state()
        .opening_map_preview("cw", &krrc, Some(&HexId::new("C4021").unwrap()))
        .unwrap();
    assert_eq!(uphill.movement_allowance, Some(20));
    assert!(
        uphill.neighbors[0]
            .route_options
            .iter()
            .all(|r| r.normal.status == CrossingStatus::Prohibited)
    );
    let foot = store
        .store()
        .state()
        .opening_map_preview("cw", &scots, None)
        .unwrap();
    assert_eq!(foot.mode, PreviewMode::Foot);
    assert_eq!(foot.route_mode, "unresolved-partial-attachment");
    assert!(
        foot.neighbors
            .iter()
            .flat_map(|r| &r.route_options)
            .all(|r| r.normal.status != CrossingStatus::Hypothetical)
    );
    assert!(
        foot.neighbors
            .iter()
            .flat_map(|r| &r.route_options)
            .any(|r| r.normal.reason == "partial-motorisation-mixed-mode")
    );
    let ches = RuntimeUnitId::new("unit:cw:1-ches").unwrap();
    let independent = store
        .store()
        .state()
        .opening_map_preview("cw", &ches, None)
        .unwrap();
    assert_eq!(independent.route_mode, "foot");
    assert!(
        independent
            .neighbors
            .iter()
            .flat_map(|r| &r.route_options)
            .any(|r| r.normal.status == CrossingStatus::Hypothetical)
    );

    assert!(
        store
            .store()
            .state()
            .opening_map_preview("axis", &french, None)
            .is_err()
    );
    assert!(
        store
            .store()
            .state()
            .opening_map_preview("cw", &french, Some(&HexId::new("A0101").unwrap()))
            .is_err()
    );
    assert!(
        store
            .store()
            .state()
            .opening_map_preview("cw", &RuntimeUnitId::new("unit:cw:2-1-aus").unwrap(), None)
            .is_err()
    );
    assert_eq!(capture_tree(&save).unwrap(), before_map);
    let cw = store
        .store()
        .state()
        .opening_capabilities("cw")
        .unwrap()
        .unwrap();
    let axis = store
        .store()
        .state()
        .opening_capabilities("axis")
        .unwrap()
        .unwrap();
    let krrc = RuntimeUnitId::new("unit:cw:1-krrc").unwrap();
    assert_eq!(cw[&krrc].movement_cpa, Some(20));
    assert!(cw[&krrc].flags & OpeningCapability::MOTORISED != 0);
    let scots = RuntimeUnitId::new("unit:cw:2-sctgds").unwrap();
    assert_eq!(cw[&scots].movement_cpa, Some(10));
    let as_id = RuntimeUnitId::new("unit:cw:1-a-s").unwrap();
    assert_eq!(cw[&as_id].movement_cpa, Some(20));
    assert!(cw[&as_id].flags & OpeningCapability::MOTORISED != 0);
    let id = RuntimeUnitId::new("unit:cw:1-fr-mtr-marine").unwrap();
    let preview = store
        .store()
        .state()
        .preview_opening_capability("cw", &id, true, 22)
        .unwrap();
    assert_eq!(
        (
            preview.allowance,
            preview.disorganisation_points,
            preview.execution_permitted
        ),
        (20, 2, false)
    );
    assert!(
        store
            .store()
            .state()
            .preview_opening_capability("axis", &id, true, 1)
            .is_err()
    );
    assert_eq!(
        axis.values()
            .filter(|r| r.flags & OpeningCapability::IMMOBILE != 0
                && r.movement_cpa.is_none()
                && r.nonmovement_cpa == Some(10))
            .count(),
        8
    );
    assert!(axis.values().any(
        |r| r.flags & OpeningCapability::HOLDING_BOX != 0 && r.formation_movement_cpa.is_none()
    ));
    assert!(
        cw.values()
            .any(|r| r.flags & OpeningCapability::TRAINING != 0)
    );
    assert!(store.store().state().missing_requirements().is_empty());
    let before = capture_tree(&save).unwrap();
    assert!(apply_start(&mut store, &policy, "start-still-blocked", version).is_err());
    assert_eq!(capture_tree(&save).unwrap(), before);
    for side in ["axis", "cw"] {
        let out = invoke_hotseat(
            &save,
            &path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&out, "reopen complete modeled records");
        let view: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v40");
        assert!(out.stdout.len() < 256 * 1024);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        let ledger = store
            .store()
            .state()
            .opening_logistics_ledger(side)
            .unwrap()
            .unwrap();
        assert_eq!(
            view["own"]["opening_logistics"],
            serde_json::to_value(ledger.summary()).unwrap()
        );
        let mut forged = view.clone();
        forged["own"]["opening_logistics"]["known_ammo_points"] = json!(999);
        assert!(
            !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                .status
                .success()
        );
        if side == "cw" {
            let args = vec![
                "--viewer-side".to_owned(),
                "cw".to_owned(),
                "--preview-unit".to_owned(),
                french.as_str().to_owned(),
                "--preview-target".to_owned(),
                "C3925".to_owned(),
                "--expected-version".to_owned(),
                version.to_string(),
                "--preview-digest".to_owned(),
                view["session_binding"]["snapshot_digest"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            ];
            let out = invoke_hotseat(&save, &path, &selection, "source-hotseat-nearby", &args);
            assert_success(&out, "read-only source nearby");
            let query: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(query["session_binding"], view["session_binding"]);
            assert_eq!(query["neighbors"][0]["destination"]["id"], "C3925");
            assert_eq!(query["execution_permitted"], false);
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        let capabilities = view["own"]["opening_capabilities"].as_array().unwrap();
        assert_eq!(capabilities.len(), if side == "axis" { 211 } else { 65 });
        assert!(capabilities.iter().all(|r| r.is_array()));
        let mut forged = view.clone();
        forged["own"]["opening_capabilities"][0][1] = json!(999);
        assert!(
            !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                .status
                .success()
        );
        let c = &view["own"]["opening_completion"];
        assert_eq!(
            c["recorded_deployment_rows"],
            if side == "axis" { 26 } else { 16 }
        );
        assert_eq!(c["missing_records"], json!([]));
        assert_eq!(c["reserve_pending"], json!([]));
        assert_eq!(c["cargo"]["confirmed"], true);
        assert_eq!(c["repair"]["confirmed"], true);
        assert_eq!(
            c["unresolved_toe"].as_array().unwrap().len(),
            if side == "axis" { 0 } else { 8 }
        );
        assert_eq!(
            c["actual_state"]["recorded_regular_supply_count"],
            if side == "axis" { 21 } else { 15 }
        );
        assert_eq!(
            c["actual_state"]["confirmed_dummy_count"],
            if side == "axis" { 6 } else { 3 }
        );
        assert_eq!(
            c["actual_state"]["authoritative_unit_count"],
            if side == "axis" { 211 } else { 65 }
        );
        let summary = &view["own"]["opening_unit_registry"];
        let (total, counter, hq, unknown, explicit, holding, legacy) = if side == "axis" {
            (211, 166, 22, 0, 5, 23, 2)
        } else {
            (65, 51, 6, 0, 5, 0, 0)
        };
        assert_eq!(
            *summary,
            json!({"expected_units":total,"confirmed_units":total,"counter_strength":counter,"headquarters_own_component":hq,"unknown_strength":unknown,"conditional_normal_one":if side=="axis"{23}else{0},"conditional_headquarters_ids":if side=="axis"{contract["opening_unit_materialization"]["conditional_normal_one"]["headquarters"].clone()}else{json!([])},"conditional_engineer_ids":if side=="axis"{contract["opening_unit_materialization"]["conditional_normal_one"]["engineers"].clone()}else{json!([])},"headquarters_own_component_not_applicable":if side=="axis"{0}else{8},"headquarters_own_component_not_applicable_ids":if side=="axis"{json!([])}else{contract["opening_unit_materialization"]["headquarters_own_component_not_applicable"].clone()},"explicit_active_relations":explicit,"unresolved_active_relations":total-explicit,"holding_box_units":holding,"legacy_seed_overlap":legacy})
        );
        let org = &view["own"]["opening_organisation"];
        assert_eq!(org["confirmed"], true);
        let rows = org["dispositions"].as_array().unwrap();
        assert_eq!(rows.len(), total);
        let attached = rows.iter().filter(|r| !r[1].is_null()).count();
        assert_eq!(attached, if side == "axis" { 121 } else { 36 });
        let box_unknown = rows.iter().filter(|r| r[2] == "box-unresolved").count();
        assert_eq!(box_unknown, if side == "axis" { 15 } else { 0 });
        let unknown_paper = rows.iter().filter(|r| r[0] == "unknown").count();
        assert_eq!(unknown_paper, if side == "axis" { 0 } else { 1 });
        let training = rows.iter().filter(|r| r[3] == true).count();
        assert_eq!(training, if side == "axis" { 0 } else { 10 });
        let mut bad = view.clone();
        bad["own"]["opening_organisation"]["dispositions"][0][1] = json!(999);
        assert!(
            !run_client_hotseat_view_parser(root, &bad.to_string(), side)
                .status
                .success()
        );
        let mut forged = view.clone();
        forged["own"]["opening_unit_registry"]["confirmed_units"] = json!(999);
        assert!(
            !run_client_hotseat_view_parser(root, &forged.to_string(), side)
                .status
                .success()
        );
        let mut bad = view.clone();
        bad["own"]["opening_completion"]["cargo"]["confirmed"] = json!(false);
        assert!(
            !run_client_hotseat_view_parser(root, &bad.to_string(), side)
                .status
                .success()
        );
    }
    let registry = store
        .store()
        .state()
        .opening_unit_registry()
        .unwrap()
        .unwrap();
    let id = |s: &str| RuntimeUnitId::new(s).unwrap();
    assert_eq!(registry.units().len(), 276);
    for (uid, points) in [
        ("unit:cw:1-a-s", 6),
        ("unit:it:8th-gaf-s-di-c-arty-regt", 4),
        ("unit:it:9th-gaf-s-di-c-arty-regt", 6),
        ("unit:it:10th-gaf-s-di-c-arty-regt", 7),
    ] {
        assert_eq!(registry.counter_strength_for_action(&id(uid)), Some(points));
    }
    let (_, hq_meta) = registry.get(&id("unit:cw:17-aus-hq")).unwrap();
    assert!(
        matches!(&hq_meta.strength,PromotedOpeningStrength::HeadquartersOwnComponent(e) if e.current_toe_points==1)
    );
    assert_eq!(
        registry.counter_strength_for_action(&id("unit:cw:17-aus-hq")),
        None
    );

    for uid in excluded.keys() {
        assert!(registry.get(&id(uid)).is_none());
    }
    for (uid, points) in [
        ("unit:it:201st-artillery-regt", 9),
        ("unit:it:202nd-artillery-regt", 9),
        ("unit:it:204th-artillery-regt", 9),
        ("unit:it:2nd-tobruk-cd-arty-group", 6),
        ("unit:it:3rd-tobruk-cd-arty-group", 4),
        ("unit:it:4th-tobruk-cd-arty-group", 6),
        ("unit:it:5th-tobruk-cd-arty-group", 6),
    ] {
        assert_eq!(registry.counter_strength_for_action(&id(uid)), Some(points));
    }
    let (tank, meta) = registry.get(&id("unit:it:im-tank-bn")).unwrap();
    assert_eq!(tank.side().as_str(), "axis");
    assert!(
        matches!(tank.location(),UnitLocation::At(LocationNode::Hex(h)) if h.as_str()=="C4218")
    );
    assert_eq!(
        meta.nominal_parent.as_ref().unwrap().as_str(),
        "unit:it:aresca-1st-regt-hq"
    );
    assert!(
        matches!(&meta.active_parent,PromotedOpeningActiveParent::Explicit(a) if a.parent=="unit:it:1st-ccnn-div-hq")
    );
    assert!(
        registry
            .counter_strength_for_action(&id("unit:it:im-tank-bn"))
            .is_some()
    );
    let current = meta.organisation.as_ref().unwrap();
    assert!(
        matches!(&current.assigned_to,OpeningPaperAssignment::Assigned(p) if p.as_str()=="unit:it:aresca-1st-regt-hq")
    );
    assert_eq!(
        current.attached_to.as_ref().unwrap().as_str(),
        "unit:it:1st-ccnn-div-hq"
    );
    let org = |uid: &str| {
        registry
            .get(&id(uid))
            .unwrap()
            .1
            .organisation
            .as_ref()
            .unwrap()
    };
    let buff = org("unit:cw:1-buffs");
    assert!(
        matches!(&buff.assigned_to,OpeningPaperAssignment::Assigned(p) if p.as_str()=="unit:cw:selby-force-the-matruh-garrison")
    );
    assert_eq!(buff.physical_basis, OpeningPhysicalBasis::AssignedSameHex);
    let essex = org("unit:cw:1-essex");
    assert!(
        matches!(&essex.assigned_to,OpeningPaperAssignment::Assigned(p) if p.as_str()=="unit:cw:23rd-infantry-bde-hq")
    );
    assert_eq!(
        essex.attached_to.as_ref().unwrap().as_str(),
        "unit:cw:selby-force-the-matruh-garrison"
    );
    let kh = org("unit:cw:1-krrc");
    assert!(
        matches!(&kh.assigned_to,OpeningPaperAssignment::Assigned(p) if p.as_str()=="unit:cw:7-spt-hq")
    );
    assert_eq!(kh.physical_basis, OpeningPhysicalBasis::SourceDetached);
    assert!(kh.attached_to.is_none());
    let h = org("unit:cw:11-hus");
    assert!(matches!(h.assigned_to, OpeningPaperAssignment::Unresolved));
    assert_eq!(h.physical_basis, OpeningPhysicalBasis::SourceDetached);
    assert_eq!(
        org("unit:cw:4-nz-hq").physical_basis,
        OpeningPhysicalBasis::AloneHq
    );
    assert_eq!(
        org("unit:cw:18-nz").physical_basis,
        OpeningPhysicalBasis::AssignedSameHex
    );
    assert_eq!(
        org("unit:it:131st-infantry-bn").physical_basis,
        OpeningPhysicalBasis::BoxUnresolved
    );
    assert!(!org("unit:it:131st-infantry-bn").physical_attachment_resolved());
    assert!(org("unit:cw:6-aus-hq").formation_in_training);
    assert!(registry.get(&id("unit:cw:7-in-hq")).is_none());
    let (_, hq) = registry.get(&id("unit:it:1st-ccnn-div-hq")).unwrap();
    assert!(matches!(
        hq.strength,
        PromotedOpeningStrength::HeadquartersOwnComponent(_)
    ));
    assert_eq!(
        registry.counter_strength_for_action(&id("unit:it:1st-ccnn-div-hq")),
        None
    );
    let (_, conditional) = registry.get(&id("unit:it:201st-engineer-bn")).unwrap();
    assert!(matches!(
        &conditional.strength,
        PromotedOpeningStrength::ConditionalEngineerNormalOne(e)
            if e.printed_maximum_toe == "(1)" && e.current_toe_points.is_none()
    ));
    assert_eq!(
        registry.counter_strength_for_action(&id("unit:it:201st-engineer-bn")),
        None
    );
    assert!(
        matches!(registry.get(&id("unit:it:2nd-ccnn-div-hq")).unwrap().0.location(),UnitLocation::At(LocationNode::HoldingBox(b)) if b.as_str()=="tripoli")
    );
    assert!(registry.get(&id("unit:cw:1-fr-mtr-marine")).is_some());
    assert!(registry.get(&id("unit:it:the-san-giorgio")).is_none());
    let (reopened, _) = load_session_store(&repo, &policy).unwrap();
    assert_eq!(
        reopened
            .store()
            .state()
            .opening_unit_registry()
            .unwrap()
            .unwrap(),
        registry
    );
    let mut forged = serde_json::to_value(&policy).unwrap();
    forged["setup_contract"]["opening_unit_registry"]["by_side"]["axis"][0]["nominal_parent"] =
        json!("unit:it:fake");
    refresh_hotseat_contract_digest(&mut forged["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(forged).unwrap()).is_err());
    let mut forged = serde_json::to_value(&policy).unwrap();
    forged["setup_contract"]["opening_capabilities"]["by_side"]["axis"][0]["base_cpa"] = json!(99);
    refresh_hotseat_contract_digest(&mut forged["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(forged).unwrap()).is_err());
    let mut forged = serde_json::to_value(&policy).unwrap();
    forged["setup_contract"]["opening_logistics"]["by_side"]["axis"]["partial_supply"][0]["ammo_points"] =
        json!(0);
    refresh_hotseat_contract_digest(&mut forged["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(forged).unwrap()).is_err());
    let mut forged = serde_json::to_value(&policy).unwrap();
    forged["setup_contract"]["opening_organisation"]["by_side"]["cw"]["rows"][0]["assigned_to"] =
        json!("unit:cw:fake");
    refresh_hotseat_contract_digest(&mut forged["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(forged).unwrap()).is_err());
    let mut raw = serde_json::to_value(&policy).unwrap();
    raw["setup_contract"]["opening_completion"]["by_side"]["axis"]["repair"]["facilities"][1]["kind"] =
        json!("major");
    refresh_hotseat_contract_digest(&mut raw["setup_contract"]);
    assert!(SessionState::new(serde_json::from_value(raw).unwrap()).is_err());
}

#[test]
fn exact_pre_opening_unit_registry_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_registry");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "d524f94843cf9cc61554e3202b4f8c98acba213d",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v31-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v31 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v31");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v31");
        assert!(view["own"].get("opening_unit_registry").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn exact_pre_opening_organisation_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_organisation");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "df00551e1f6b7a246d64018ad48ec5c419309fc8",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v32-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v32 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v32");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v32");
        assert!(view["own"].get("opening_organisation").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn exact_pre_opening_logistics_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_logistics");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "22eb6991afa9530079916b07f6a55385743deb89",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v33-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v33 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v33");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v33");
        assert!(view["own"].get("opening_logistics").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn exact_pre_opening_capabilities_producer_remains_compiled_replayable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let current_path = temp.path().join("current.json");
    let selection =
        produce_public_hotseat(root, &current_path, Some("scenario:grazianis-offensive"));
    let mut projection: Value = serde_json::from_slice(&fs::read(&current_path).unwrap()).unwrap();
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_unit_materialization");
    projection.as_object_mut().unwrap().remove("opening_fleet");
    projection
        .as_object_mut()
        .unwrap()
        .remove("opening_capabilities");
    refresh_hotseat_contract_digest(&mut projection);
    let historical_path = temp.path().join("historical.json");
    let historical = produce_hotseat_from_commit(
        root,
        &temp,
        "81f85d45d814c1296470b6a2b410a16afb32334d",
        &historical_path,
    );
    assert!(json_difference_paths(&historical, &projection).is_empty());
    let save = temp.path().join("v34-save");
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-init",
            &[],
        ),
        "initialize exact v34 contract",
    );
    let requirement = historical["axis_free_placements"]["requirements"][0]["id"]
        .as_str()
        .unwrap();
    assert_success(
        &invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-record",
            &[
                "--requirement-id".to_owned(),
                requirement.to_owned(),
                "--request-id".to_owned(),
                "legacy-axis-placement".to_owned(),
                "--expected-version".to_owned(),
                "0".to_owned(),
                "--actor".to_owned(),
                "axis".to_owned(),
                "--value".to_owned(),
                "A0101".to_owned(),
            ],
        ),
        "record exact prior Axis placement",
    );
    let before = capture_tree(&save).unwrap();
    for side in ["axis", "cw"] {
        let output = invoke_hotseat(
            &save,
            &historical_path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&output, "reopen v34");
        let view: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(view["schema"], "cna-local-hotseat-view/v34");
        assert!(view["own"].get("opening_capabilities").is_none());
        assert_eq!(view["session_binding"]["store_version"], 1);
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(capture_tree(&save).unwrap(), before);
    }
}

#[test]
fn compiled_opening_fleet_exact_choices_and_privacy() {
    use cna_runtime::session_handoff::apply_setup_record;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("fleet.json");
    let selection = produce_public_hotseat(root, &path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        contract["opening_fleet"]["choices"]
            .as_array()
            .unwrap()
            .len(),
        88
    );
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    for (i, choice) in ["alexandria-all", "valletta-dido-jervis-nubian"]
        .into_iter()
        .enumerate()
    {
        let save = temp.path().join(format!("fleet-{i}"));
        assert_success(
            &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
            "initialise fleet",
        );
        let repo = FileSaveRepository::new(&save).unwrap();
        let (mut store, _) = load_session_store(&repo, &policy).unwrap();
        assert!(store.store().state().confirmed_opening_fleet().is_none());
        let pending = invoke_hotseat(
            &save,
            &path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments("cw"),
        );
        assert_success(&pending, "pending fleet view");
        let pending_view: Value = serde_json::from_slice(&pending.stdout).unwrap();
        assert!(
            pending_view["own"]["opening_fleet"]["roster"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["port"].is_null())
        );
        let module_path = serde_json::to_string(
            &root
                .join("client/src/hotseat-side-view-parser.js")
                .to_string_lossy()
                .to_string(),
        )
        .unwrap();
        let script = format!(
            r#"import {{pathToFileURL}} from 'node:url';
          import assert from 'node:assert/strict';
          const {{parseHotseatSideView,prepareOpeningFleetCommand}}=await import(pathToFileURL({module_path}).href);
          let input=''; for await(const chunk of process.stdin)input+=chunk;
          const v=parseHotseatSideView(JSON.parse(input),'cw');
          const cmd=prepareOpeningFleetCommand(v,'cw',{choice:?},'fleet-test-command');
          assert.equal(cmd.operation,'opening-completion-confirmation');
          assert.equal(cmd.requirement_id,'setup.cw.opening.fleet-ports');
          assert.equal(cmd.actor,'cw'); assert.equal(cmd.value,{choice:?});
          assert.throws(()=>prepareOpeningFleetCommand(v,'cw','valletta-jervis','bad'));
          assert.throws(()=>prepareOpeningFleetCommand(v,'axis',{choice:?},'bad'));
          const forged=structuredClone(v);forged.own.opening_fleet.roster[0].port='valletta';
          assert.throws(()=>parseHotseatSideView(forged,'cw'));
          const leaked=structuredClone(v);leaked.own.opening_fleet.roster[0].gun_rating=6;
          assert.throws(()=>parseHotseatSideView(leaked,'cw'));
        "#
        );
        let mut child = Command::new("node")
            .arg("--input-type=module")
            .arg("-e")
            .arg(script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&pending.stdout)
            .unwrap();
        let prepared = child.wait_with_output().unwrap();
        assert_success(
            &prepared,
            "client fleet choice builder and tamper rejection",
        );
        let before = capture_tree(&save).unwrap();
        for (actor, value, v) in [
            ("axis", choice, 0),
            ("cw", "valletta-arethusa-dido", 0),
            ("cw", "valletta-jervis", 0),
            ("cw", "valletta-jervis-jervis", 0),
            ("cw", "valletta-ajax", 0),
            ("cw", "valletta-valiant", 0),
            ("cw", choice, 1),
        ] {
            assert!(
                apply_setup_record(
                    &mut store,
                    &policy,
                    "bad",
                    v,
                    token(actor),
                    token("setup.cw.opening.fleet-ports"),
                    token(value)
                )
                .is_err()
            );
            assert_eq!(capture_tree(&save).unwrap(), before);
        }
        apply_setup_record(
            &mut store,
            &policy,
            "confirm",
            0,
            token("cw"),
            token("setup.cw.opening.fleet-ports"),
            token(choice),
        )
        .unwrap();
        let fleet = store.store().state().confirmed_opening_fleet().unwrap();
        let ships = fleet["roster"].as_array().unwrap();
        assert_eq!(ships.len(), 11);
        assert_eq!(
            ships.iter().filter(|r| r["port"] == "valletta").count(),
            if i == 0 { 0 } else { 3 }
        );
        assert_eq!(
            ships.iter().filter(|r| r["port"] == "alexandria").count(),
            if i == 0 { 11 } else { 8 }
        );
        assert_eq!(fleet["first_sail"], json!({"game_turn":2,"opstage":1}));
        assert!(
            ships
                .iter()
                .all(|r| r.get("gun_rating").is_none() && r.get("aa_rating").is_none())
        );
        let after = capture_tree(&save).unwrap();
        assert!(
            apply_setup_record(
                &mut store,
                &policy,
                "duplicate",
                1,
                token("cw"),
                token("setup.cw.opening.fleet-ports"),
                token(choice)
            )
            .is_err()
        );
        assert_eq!(capture_tree(&save).unwrap(), after);
        let (reopened, _) = load_session_store(&repo, &policy).unwrap();
        assert_eq!(
            reopened.store().state().confirmed_opening_fleet(),
            Some(fleet.clone())
        );
        for side in ["cw", "axis"] {
            let out = invoke_hotseat(
                &save,
                &path,
                &selection,
                "source-hotseat-view",
                &viewer_side_arguments(side),
            );
            assert_success(&out, "fleet owner view");
            let view: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(view["schema"], "cna-local-hotseat-view/v37");
            assert_eq!(
                view["own"]["opening_fleet"],
                if side == "cw" {
                    fleet.clone()
                } else {
                    Value::Null
                }
            );
            assert_eq!(
                validate_client_hotseat_view(root, &view.to_string(), side),
                view
            );
            if side == "axis" {
                assert!(!view.to_string().contains("valletta-dido-jervis-nubian"));
            }
            assert_eq!(view["start_eligible"], false);
        }
    }
}

#[test]
fn compiled_durable_opening_materialization_atomic_replay() {
    use cna_clock::entities::{HexId, LocationNode, LocationNodeId, RuntimeUnitId, UnitLocation};
    use cna_runtime::session_handoff::{
        PromotedOpeningStrength, apply_setup_records, apply_start, load_session_state,
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let temp = TestDirectory::new();
    let path = temp.path().join("materialized.json");
    let selection = produce_public_hotseat(root, &path, Some("scenario:grazianis-offensive"));
    let contract: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        contract["opening_unit_materialization"]["schema_version"],
        2
    );
    let verified =
        verify_setup_hotseat_contract(&path, &selection.scenario, &selection.mode).unwrap();
    let policy = SessionPolicy::from_verified_setup_hotseat(&verified).unwrap();
    let save = temp.path().join("materialized-save");
    assert_success(
        &invoke_hotseat(&save, &path, &selection, "source-hotseat-init", &[]),
        "initialise materialized opening",
    );
    let repo = FileSaveRepository::new(&save).unwrap();
    let (mut store, _) = load_session_store(&repo, &policy).unwrap();
    let token = |s: &str| SessionToken::new(s).unwrap();
    let id = |s: &str| RuntimeUnitId::new(s).unwrap();
    assert_eq!(store.store().state().materialized_opening_unit_count(), 0);
    assert!(
        store
            .store()
            .state()
            .materialized_opening_unit(&id("unit:cw:8-med"))
            .is_none()
    );
    let axis = vec![
        (
            token("setup.axis.deployment.0.group.location"),
            token("C4218"),
        ),
        (
            token("setup.axis.deployment.0.supplemental-roster"),
            token("C4218"),
        ),
        (
            token("setup.axis.deployment.24.group.location"),
            token("tripoli"),
        ),
    ];
    let cw = vec![
        (
            token("setup.cw.deployment.11.alexandria-location"),
            token("E3613"),
        ),
        (
            token("setup.cw.deployment.14.unit.0.free-location"),
            token("D0101"),
        ),
        (
            token("setup.cw.deployment.1.unit.0.location"),
            token("C3926"),
        ),
    ];
    let mut bad = axis.clone();
    bad[1].1 = token("C4219");
    let before = capture_tree(&save).unwrap();
    assert!(
        apply_setup_records(&mut store, &policy, "bad-mid-batch", 0, token("axis"), &bad).is_err()
    );
    assert_eq!(capture_tree(&save).unwrap(), before);
    assert_eq!(store.store().state().materialized_opening_unit_count(), 0);
    assert!(apply_setup_records(&mut store, &policy, "foreign", 0, token("cw"), &axis).is_err());
    assert_eq!(capture_tree(&save).unwrap(), before);
    apply_setup_records(&mut store, &policy, "axis-confirm", 0, token("axis"), &axis).unwrap();
    assert_eq!(store.store().state().materialized_opening_unit_count(), 36);
    let before = capture_tree(&save).unwrap();
    assert!(apply_setup_records(&mut store, &policy, "stale", 0, token("cw"), &cw).is_err());
    assert_eq!(capture_tree(&save).unwrap(), before);
    apply_setup_records(&mut store, &policy, "cw-confirm", 1, token("cw"), &cw).unwrap();
    assert_eq!(store.store().state().materialized_opening_unit_count(), 46);
    let registry = store
        .store()
        .state()
        .opening_unit_registry()
        .unwrap()
        .unwrap();
    assert_eq!(registry.units().len(), 46);
    for (uid, side, points, cell) in [
        ("unit:it:129th-infantry-bn", "axis", 5, "C4218"),
        ("unit:cw:27-nz", "cw", 2, "E3613"),
        ("unit:cw:8-med", "cw", 4, "D0101"),
    ] {
        let uid = id(uid);
        let saved = store
            .store()
            .state()
            .materialized_opening_unit(&uid)
            .unwrap();
        let (unit, meta) = registry.get(&uid).unwrap();
        assert_eq!(&saved.state, unit);
        assert_eq!(saved.strength, meta.strength);
        assert_eq!(unit.side().as_str(), side);
        assert_eq!(
            unit.location(),
            &UnitLocation::at(LocationNode::Hex(HexId::new(cell).unwrap()))
        );
        assert_eq!(saved.strength.counter_points(), Some(points));
    }
    let french = store
        .store()
        .state()
        .materialized_opening_unit(&id("unit:cw:1-fr-mtr-marine"))
        .unwrap();
    // If refined source currently provides exact count, preserve that evidence;
    // unknown HQs and counter strength remain explicitly differentiated below.
    assert_eq!(french.state.side().as_str(), "cw");
    let mut boxes = 0;
    let mut hq = 0;
    let mut unknown = 0;
    let mut na = 0;
    for side in ["axis", "cw"] {
        for row in contract["opening_unit_registry"]["by_side"][side]
            .as_array()
            .unwrap()
        {
            let uid = id(row["unit_id"].as_str().unwrap());
            if let Some(saved) = store.store().state().materialized_opening_unit(&uid) {
                if saved.state.location()
                    == &UnitLocation::at(LocationNode::HoldingBox(
                        LocationNodeId::new("tripoli").unwrap(),
                    ))
                {
                    boxes += 1;
                }
                match &saved.strength {
                    PromotedOpeningStrength::HeadquartersOwnComponent(_) => {
                        hq += 1;
                        assert_eq!(saved.strength.counter_points(), None);
                    }
                    PromotedOpeningStrength::Unknown(_) => {
                        unknown += 1;
                        assert_eq!(saved.strength.counter_points(), None);
                    }
                    PromotedOpeningStrength::HeadquartersOwnComponentNotApplicable(_) => {
                        na += 1;
                        assert_eq!(saved.strength.counter_points(), None);
                    }
                    _ => (),
                }
            }
        }
    }
    assert_eq!(na, 2);
    assert_eq!(boxes, 22);
    assert!(hq > 0 && unknown > 0);
    let before = capture_tree(&save).unwrap();
    assert!(apply_setup_records(&mut store, &policy, "duplicate", 2, token("cw"), &cw).is_err());
    assert!(apply_start(&mut store, &policy, "still-fenced", 2).is_err());
    assert_eq!(capture_tree(&save).unwrap(), before);
    let snapshot = repo.load_latest_json().unwrap();
    let raw: Value = serde_json::from_str(snapshot.json()).unwrap();
    assert_eq!(
        raw["state"]["materialized_opening_units"]
            .as_object()
            .unwrap()
            .len(),
        46
    );
    let key = "unit:cw:8-med";
    let bundle = store.store().bundle_identity().clone();
    for edit in 0..5 {
        let mut forged = raw.clone();
        match edit {
            0 => {
                forged["state"]["materialized_opening_units"]
                    .as_object_mut()
                    .unwrap()
                    .remove(key);
            }
            1 => {
                forged["state"]["materialized_opening_units"]["forged-extra"] =
                    raw["state"]["materialized_opening_units"][key].clone();
            }
            2 => {
                forged["state"]["materialized_opening_units"][key]["strength"]["evidence"]["current_toe_points"] =
                    json!(99);
            }
            4 => {
                forged["state"]["materialized_opening_units"]["unit:cw:2-nz-hq"]["strength"]["scope"] =
                    json!("unknown");
            }
            _ => {
                forged["state"]["materialized_opening_units"][key]["state"]["location"] =
                    serde_json::to_value(UnitLocation::at(LocationNode::Hex(
                        HexId::new("D0102").unwrap(),
                    )))
                    .unwrap();
            }
        }
        forged["state_hash"] = json!(canonical_state_hash(&forged["state"]).unwrap());
        assert!(load_session_state(&forged.to_string(), &bundle, &policy).is_err());
    }
    let mut forged_seed = raw.clone();
    forged_seed["initial_state"] = raw["state"].clone();
    forged_seed["transactions"] = json!([]);
    forged_seed["version"] = json!(0);
    forged_seed["next_event_sequence"] = json!(1);
    assert!(load_session_state(&forged_seed.to_string(), &bundle, &policy).is_err());
    let (reopened, _) = load_session_store(&repo, &policy).unwrap();
    assert_eq!(
        reopened.store().state().materialized_opening_unit_count(),
        46
    );
    assert_eq!(
        reopened.store().state().materialized_opening_unit(&id(key)),
        store.store().state().materialized_opening_unit(&id(key))
    );
    for side in ["axis", "cw"] {
        let out = invoke_hotseat(
            &save,
            &path,
            &selection,
            "source-hotseat-view",
            &viewer_side_arguments(side),
        );
        assert_success(&out, "materialized owner view");
        let view: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            view["own"]["opening_unit_registry"]["confirmed_units"],
            if side == "axis" { 36 } else { 10 }
        );
        assert!(!view.to_string().contains(if side == "axis" {
            key
        } else {
            "unit:it:129th-infantry-bn"
        }));
        assert_eq!(
            validate_client_hotseat_view(root, &view.to_string(), side),
            view
        );
        assert_eq!(view["start_eligible"], false);
    }
}
