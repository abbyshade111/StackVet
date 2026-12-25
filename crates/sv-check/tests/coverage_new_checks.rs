//! `tools/coverage_new_checks.json` (ADR-051, Later, 25 December 2026): where a check written in Rust is cited
//! since `tools/coverage.py` became code-owned, so that a new check does not wait for a change to that script. The
//! guard is that the file only adds, and the script that holds it to that is the code-owned one. The script's own
//! test tries made-up files; this runs it, and holds the two files to who owns them.

use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_script_passes_its_own_test_of_what_the_file_may_add() {
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/coverage.py"))
        .arg("--self-test")
        .output()
        .expect("python3 runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");
    assert!(said.contains("coverage.py self-test: ok"), "{said}");
}

#[test]
fn the_script_is_code_owned_and_the_file_of_new_checks_is_not() {
    let owners = std::fs::read_to_string(root().join(".github/CODEOWNERS")).unwrap();
    let owned = |path: &str| {
        owners
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(|line| line.split_whitespace().next() == Some(path))
    };
    // The guard is the script: were it not owned, the rule that the file only adds could be taken out unseen.
    assert!(owned("/tools/coverage.py"), "{owners}");
    // And the point of the file: a new check lands without the owner's review of the script.
    assert!(!owned("/tools/coverage_new_checks.json"), "{owners}");
    assert!(
        !owners
            .lines()
            .any(|line| line.trim_start().starts_with("/tools/ ")),
        "the whole tools folder is owned, so the file is too: {owners}"
    );
}

#[test]
fn the_committed_file_is_read_and_holds_only_what_it_may() {
    let text = std::fs::read_to_string(root().join("tools/coverage_new_checks.json")).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).expect("the file is JSON");
    let keys: Vec<&str> = file
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["about", "checks", "mentions"]);
    // The script reads it on every run, and stops on a fault in it: `the_coverage_document_matches_the_checks`
    // (`coverage_doc.rs`) is the run. Here, only that the script names this file as the one it reads.
    let script = std::fs::read_to_string(root().join("tools/coverage.py")).unwrap();
    assert!(script.contains("NEW_CHECKS_FILE = HERE / \"coverage_new_checks.json\""));
    assert!(script.contains("\nadd_new_checks()\n"));
}
