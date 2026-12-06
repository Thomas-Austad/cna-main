use std::error::Error;
use std::fs;
use std::path::PathBuf;

use cna_runtime::run_headless_transaction_self_test;

fn main() -> Result<(), Box<dyn Error>> {
    let argument = std::env::args().nth(1);
    if argument.as_deref() != Some("--self-test") {
        eprintln!("usage: cna-headless --self-test");
        std::process::exit(2);
    }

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
