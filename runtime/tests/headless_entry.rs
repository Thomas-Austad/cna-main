use std::process::Command;

#[test]
fn headless_entry_point_runs_synthetic_persistence_round_trip() {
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
        "headless synthetic save/replay passed"
    );
}
