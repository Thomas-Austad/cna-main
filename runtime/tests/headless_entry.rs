use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEST_DIRECTORY: AtomicU64 = AtomicU64::new(0);

#[test]
fn headless_entry_point_checks_synthetic_cross_system_formation_transaction_and_replay() {
    let output = Command::new(env!("CARGO_BIN_EXE_cna-headless"))
        .arg("--self-test")
        .output()
        .expect("run headless self-test");

    assert!(
        output.status.success(),
        "headless self-test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "headless command/phase/inventory/formation/placement/cross-system/save/replay transaction boundary passed"
    );
}

#[test]
fn compiled_phase_cli_persists_rejects_stale_and_out_of_order_and_reopens() {
    let test_directory = TestDirectory::new();
    let save_directory = test_directory.path().join("phase-save");

    let initialized = invoke_phase(&save_directory, "init", &[], &["--initial", "phase-a"]);
    assert_success(&initialized, "initialize phase save");
    assert!(
        String::from_utf8_lossy(&initialized.stdout)
            .contains("initialized version=0 phase=phase-a")
    );

    let opened = invoke_phase(&save_directory, "open", &[], &[]);
    assert_success(&opened, "open initial phase save in a separate process");
    let initialized_state = String::from_utf8_lossy(&initialized.stdout)
        .trim()
        .strip_prefix("initialized ")
        .expect("initialized status line")
        .to_owned();
    let opened_initial_state = String::from_utf8_lossy(&opened.stdout)
        .trim()
        .strip_prefix("opened ")
        .expect("opened initial status line")
        .to_owned();
    assert_eq!(initialized_state, opened_initial_state);

    let accepted = invoke_phase(
        &save_directory,
        "advance",
        &[],
        &[
            "--request-id",
            "request-0001",
            "--expected-version",
            "0",
            "--from",
            "phase-a",
            "--to",
            "phase-b",
        ],
    );
    assert_success(&accepted, "publish allowed phase transition");
    assert!(String::from_utf8_lossy(&accepted.stdout).contains("accepted version=1 phase=phase-b"));
    let accepted_generation = capture_save_tree(&save_directory);

    let stale = invoke_phase(
        &save_directory,
        "advance",
        &[],
        &[
            "--request-id",
            "request-stale",
            "--expected-version",
            "0",
            "--from",
            "phase-a",
            "--to",
            "phase-b",
        ],
    );
    assert!(!stale.status.success(), "stale command must fail");
    assert!(
        String::from_utf8_lossy(&stale.stderr)
            .contains("stale expected version 0; current version is 1")
    );
    assert_eq!(
        capture_save_tree(&save_directory),
        accepted_generation,
        "stale command must leave every save generation byte-for-byte unchanged"
    );

    let out_of_order = invoke_phase(
        &save_directory,
        "advance",
        &[],
        &[
            "--request-id",
            "request-out-of-order",
            "--expected-version",
            "1",
            "--from",
            "phase-b",
            "--to",
            "phase-c",
        ],
    );
    assert!(!out_of_order.status.success(), "unlisted edge must fail");
    assert!(
        String::from_utf8_lossy(&out_of_order.stderr)
            .contains("injected machine rejected the phase transition")
    );
    assert_eq!(
        capture_save_tree(&save_directory),
        accepted_generation,
        "out-of-order command must leave every save generation byte-for-byte unchanged"
    );

    let reopened = invoke_phase(&save_directory, "open", &[], &[]);
    assert_success(&reopened, "reopen and replay committed phase save");
    let accepted_state = String::from_utf8_lossy(&accepted.stdout)
        .trim()
        .strip_prefix("accepted ")
        .expect("accepted status line")
        .to_owned();
    let replayed_state = String::from_utf8_lossy(&reopened.stdout)
        .trim()
        .strip_prefix("opened ")
        .expect("replayed status line")
        .to_owned();
    assert_eq!(accepted_state, replayed_state);
    assert_eq!(
        capture_save_tree(&save_directory),
        accepted_generation,
        "read-only reopen must not change the committed save"
    );

    let changed_policy = invoke_phase(
        &save_directory,
        "open",
        &["--transition", "phase-b:phase-c"],
        &[],
    );
    assert!(
        !changed_policy.status.success(),
        "changed policy must fail replay"
    );
    assert!(String::from_utf8_lossy(&changed_policy.stderr).contains("save is bound to bundle"));
    assert_eq!(
        capture_save_tree(&save_directory),
        accepted_generation,
        "policy mismatch must leave the save unchanged"
    );

    let reinitialize = invoke_phase(&save_directory, "init", &[], &["--initial", "phase-a"]);
    assert!(
        !reinitialize.status.success(),
        "init must not replace an existing save"
    );
    assert_eq!(capture_save_tree(&save_directory), accepted_generation);
}

fn invoke_phase(
    save_directory: &Path,
    action: &str,
    additional_policy: &[&str],
    command_arguments: &[&str],
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cna-headless"));
    command
        .arg("phase")
        .arg(action)
        .arg("--save-dir")
        .arg(save_directory)
        .args([
            "--phase",
            "phase-a",
            "--phase",
            "phase-b",
            "--phase",
            "phase-c",
            "--transition",
            "phase-a:phase-b",
        ])
        .args(additional_policy)
        .args(command_arguments)
        .output()
        .expect("run compiled phase command")
}

fn assert_success(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn capture_save_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, directory: &Path, captured: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(directory).expect("list save directory") {
            let entry = entry.expect("read save directory entry");
            let path = entry.path();
            let file_type = entry.file_type().expect("inspect save entry");
            if file_type.is_dir() {
                captured.insert(
                    path.strip_prefix(root)
                        .expect("save directory stays below save root")
                        .to_path_buf(),
                    Vec::new(),
                );
                visit(root, &path, captured);
            } else {
                assert!(file_type.is_file(), "save entries must be regular files");
                captured.insert(
                    path.strip_prefix(root)
                        .expect("save entry stays below save root")
                        .to_path_buf(),
                    fs::read(path).expect("read save entry"),
                );
            }
        }
    }

    let mut captured = BTreeMap::new();
    visit(root, root, &mut captured);
    captured
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let sequence = NEXT_TEST_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cna-headless-phase-cli-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create unique phase CLI test directory");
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
