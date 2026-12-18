use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEST_DIRECTORY: AtomicU64 = AtomicU64::new(0);

#[test]
fn compiled_session_handoff_starts_only_complete_setup_and_persists_both_orders() {
    let test_directory = TestDirectory::new();
    let save_first = test_directory.path().join("choice-first");
    let initialized = invoke(&save_first, "init", &[]);
    assert_success(&initialized, "initialize fixture session");
    assert!(String::from_utf8_lossy(&initialized.stdout)
        .contains("initialized version=0 phase=session.setup started=false missing=placement.alpha,placement.beta"));

    let initial_bytes = capture_save_tree(&save_first);
    let changed_policy = invoke_with_needs(
        &save_first,
        "open",
        &[],
        "placement.alpha:side-a:west,east",
        "placement.beta:side-b:north,changed",
    );
    assert_failure_contains(&changed_policy, "save is bound to bundle");
    assert_eq!(
        capture_save_tree(&save_first),
        initial_bytes,
        "changed setup policy must not reinterpret or mutate the save"
    );

    let incomplete_start = invoke(
        &save_first,
        "start",
        &[
            "--request-id",
            "start-incomplete",
            "--expected-version",
            "0",
        ],
    );
    assert_failure_contains(
        &incomplete_start,
        "setup incomplete; missing required records: placement.alpha,placement.beta",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        initial_bytes,
        "incomplete Start must publish nothing"
    );

    let before_start_choice = invoke(
        &save_first,
        "choose-order",
        &[
            "--request-id",
            "order-before-start",
            "--expected-version",
            "0",
            "--actor",
            "side-a",
            "--order",
            "first",
        ],
    );
    assert_failure_contains(
        &before_start_choice,
        "first-order choice is available only after Start",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        initial_bytes,
        "choice before Start must publish nothing"
    );

    let wrong_setup_owner = invoke(
        &save_first,
        "record",
        &[
            "--request-id",
            "wrong-setup-owner",
            "--expected-version",
            "0",
            "--actor",
            "side-b",
            "--record",
            "placement.alpha",
            "--value",
            "west",
        ],
    );
    assert_failure_contains(
        &wrong_setup_owner,
        "does not own setup requirement placement.alpha",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        initial_bytes,
        "wrong-owner setup record must publish nothing"
    );

    let first_record = invoke(
        &save_first,
        "record",
        &[
            "--request-id",
            "record-alpha",
            "--expected-version",
            "0",
            "--actor",
            "side-a",
            "--record",
            "placement.alpha",
            "--value",
            "west",
        ],
    );
    assert_success(&first_record, "record first legal setup requirement");

    let after_one_record = capture_save_tree(&save_first);
    let stale_record = invoke(
        &save_first,
        "record",
        &[
            "--request-id",
            "stale-record-beta",
            "--expected-version",
            "0",
            "--actor",
            "side-b",
            "--record",
            "placement.beta",
            "--value",
            "north",
        ],
    );
    assert_failure_contains(
        &stale_record,
        "stale expected version 0; current version is 1",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        after_one_record,
        "stale setup record must publish nothing"
    );

    let missing_second_start = invoke(
        &save_first,
        "start",
        &[
            "--request-id",
            "start-still-incomplete",
            "--expected-version",
            "1",
        ],
    );
    assert_failure_contains(
        &missing_second_start,
        "setup incomplete; missing required records: placement.beta",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        after_one_record,
        "incomplete Start must preserve the prior generation"
    );

    let invalid_value = invoke(
        &save_first,
        "record",
        &[
            "--request-id",
            "invalid-value",
            "--expected-version",
            "1",
            "--actor",
            "side-b",
            "--record",
            "placement.beta",
            "--value",
            "unknown-place",
        ],
    );
    assert_failure_contains(
        &invalid_value,
        "is not allowed for setup requirement placement.beta",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        after_one_record,
        "invalid setup value must publish nothing"
    );

    let second_record = invoke(
        &save_first,
        "record",
        &[
            "--request-id",
            "record-beta",
            "--expected-version",
            "1",
            "--actor",
            "side-b",
            "--record",
            "placement.beta",
            "--value",
            "north",
        ],
    );
    assert_success(&second_record, "record second legal setup requirement");
    assert!(
        String::from_utf8_lossy(&second_record.stdout)
            .contains("accepted version=2 phase=session.setup started=false missing=none")
    );

    let start = invoke(
        &save_first,
        "start",
        &["--request-id", "start-valid", "--expected-version", "2"],
    );
    assert_success(&start, "Start complete setup");
    assert!(
        String::from_utf8_lossy(&start.stdout)
            .contains("started version=3 phase=session.first-choice started=true missing=none")
    );

    let after_start = capture_save_tree(&save_first);
    let repeated_start = invoke(
        &save_first,
        "start",
        &["--request-id", "start-repeat", "--expected-version", "3"],
    );
    assert_failure_contains(&repeated_start, "Start has already been accepted");
    assert_eq!(
        capture_save_tree(&save_first),
        after_start,
        "repeated Start must publish nothing"
    );

    let stale_choice = invoke(
        &save_first,
        "choose-order",
        &[
            "--request-id",
            "stale-choice",
            "--expected-version",
            "2",
            "--actor",
            "side-a",
            "--order",
            "first",
        ],
    );
    assert_failure_contains(
        &stale_choice,
        "stale expected version 2; current version is 3",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        after_start,
        "stale order choice must publish nothing"
    );

    let wrong_choice_side = invoke(
        &save_first,
        "choose-order",
        &[
            "--request-id",
            "wrong-choice-side",
            "--expected-version",
            "3",
            "--actor",
            "side-b",
            "--order",
            "first",
        ],
    );
    assert_failure_contains(&wrong_choice_side, "only designated side side-a may choose");
    assert_eq!(
        capture_save_tree(&save_first),
        after_start,
        "wrong-side choice must publish nothing"
    );

    let first_choice = invoke(
        &save_first,
        "choose-order",
        &[
            "--request-id",
            "choose-first",
            "--expected-version",
            "3",
            "--actor",
            "side-a",
            "--order",
            "first",
        ],
    );
    assert_success(&first_choice, "eligible side chooses to act first");
    assert!(String::from_utf8_lossy(&first_choice.stdout).contains("accepted version=4 phase=session.active started=true missing=none choice_side=side-a order_choice=first acting_order=side-a,side-b"));
    let first_choice_bytes = capture_save_tree(&save_first);

    let repeated_choice = invoke(
        &save_first,
        "choose-order",
        &[
            "--request-id",
            "choose-first-again",
            "--expected-version",
            "4",
            "--actor",
            "side-a",
            "--order",
            "first",
        ],
    );
    assert_failure_contains(
        &repeated_choice,
        "first-order choice has already been recorded",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        first_choice_bytes,
        "repeated order choice must publish nothing"
    );

    let reused_request_id = invoke(
        &save_first,
        "choose-order",
        &[
            "--request-id",
            "choose-first",
            "--expected-version",
            "4",
            "--actor",
            "side-a",
            "--order",
            "first",
        ],
    );
    assert_failure_contains(&reused_request_id, "request id has already been used");
    assert_eq!(
        capture_save_tree(&save_first),
        first_choice_bytes,
        "reused request ID must publish nothing"
    );

    let reopened_first = invoke(&save_first, "open", &[]);
    assert_success(&reopened_first, "reopen first-order choice");
    assert_same_state(
        &first_choice.stdout,
        &reopened_first.stdout,
        "accepted ",
        "opened ",
    );
    assert_eq!(
        capture_save_tree(&save_first),
        first_choice_bytes,
        "read-only replay must preserve save bytes"
    );

    let save_second = test_directory.path().join("choice-second");
    assert_success(
        &invoke(&save_second, "init", &[]),
        "initialize second-order fixture",
    );
    assert_success(
        &invoke(
            &save_second,
            "record",
            &[
                "--request-id",
                "record-alpha",
                "--expected-version",
                "0",
                "--actor",
                "side-a",
                "--record",
                "placement.alpha",
                "--value",
                "east",
            ],
        ),
        "record first setup requirement for second choice",
    );
    assert_success(
        &invoke(
            &save_second,
            "record",
            &[
                "--request-id",
                "record-beta",
                "--expected-version",
                "1",
                "--actor",
                "side-b",
                "--record",
                "placement.beta",
                "--value",
                "south",
            ],
        ),
        "record second setup requirement for second choice",
    );
    assert_success(
        &invoke(
            &save_second,
            "start",
            &["--request-id", "start-valid", "--expected-version", "2"],
        ),
        "Start second complete fixture",
    );
    let second_choice = invoke(
        &save_second,
        "choose-order",
        &[
            "--request-id",
            "choose-second",
            "--expected-version",
            "3",
            "--actor",
            "side-a",
            "--order",
            "second",
        ],
    );
    assert_success(&second_choice, "eligible side chooses to act second");
    assert!(
        String::from_utf8_lossy(&second_choice.stdout)
            .contains("order_choice=second acting_order=side-b,side-a")
    );
    let reopened_second = invoke(&save_second, "open", &[]);
    assert_success(&reopened_second, "reopen second-order choice");
    assert_same_state(
        &second_choice.stdout,
        &reopened_second.stdout,
        "accepted ",
        "opened ",
    );
}

fn invoke(save_dir: &Path, action: &str, command_args: &[&str]) -> Output {
    invoke_with_needs(
        save_dir,
        action,
        command_args,
        "placement.alpha:side-a:west,east",
        "placement.beta:side-b:north,south",
    )
}

fn invoke_with_needs(
    save_dir: &Path,
    action: &str,
    command_args: &[&str],
    need_a: &str,
    need_b: &str,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cna-headless"));
    command
        .args(["session", action, "--save-dir"])
        .arg(save_dir)
        .args([
            "--side",
            "side-a",
            "--side",
            "side-b",
            "--choice-side",
            "side-a",
            "--need",
            need_a,
            "--need",
            need_b,
        ])
        .args(command_args);
    command.output().expect("run compiled session command")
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

fn assert_same_state(
    accepted: &[u8],
    reopened: &[u8],
    accepted_prefix: &str,
    reopened_prefix: &str,
) {
    let accepted = String::from_utf8_lossy(accepted)
        .trim()
        .strip_prefix(accepted_prefix)
        .expect("accepted status prefix")
        .to_owned();
    let reopened = String::from_utf8_lossy(reopened)
        .trim()
        .strip_prefix(reopened_prefix)
        .expect("reopened status prefix")
        .to_owned();
    assert_eq!(
        accepted, reopened,
        "replay must reproduce the exact accepted status"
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
            "cna-headless-session-handoff-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create unique session test directory");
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
