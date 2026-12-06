use std::process::Command;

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
