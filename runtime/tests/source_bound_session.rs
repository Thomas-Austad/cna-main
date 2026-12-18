use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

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
        &record_arguments("wrong-owner", 0, &wrong_owner, &selection.value),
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
        reopened_output
            .contains("opened version=1 phase=session.setup started=false missing=none")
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
    root.join(".venv/Scripts/python.exe")
}

#[cfg(not(windows))]
fn venv_python(root: &Path) -> PathBuf {
    root.join(".venv/bin/python")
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

fn start_arguments(request: &str, version: u64) -> Vec<String> {
    [
        "--request-id".to_owned(),
        request.to_owned(),
        "--expected-version".to_owned(),
        version.to_string(),
    ]
    .into()
}

fn other_side(side: &str) -> &'static str {
    if side == "axis" { "cw" } else { "axis" }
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
