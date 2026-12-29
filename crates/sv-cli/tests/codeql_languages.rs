//! CodeQL reads every kind of code this repository runs, the workflow files included. They went unread from 23 September
//! to 29 December 2026, when the committed workflow took the place of GitHub's default setup with one language fewer, and
//! nothing said so (backlog 1020, ADR-051).

use std::path::Path;

#[test]
fn codeql_reads_every_language_this_repository_runs() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/codeql.yml");
    let workflow = std::fs::read_to_string(file).unwrap();
    let list = workflow
        .lines()
        .find_map(|l| l.trim().strip_prefix("language: ["))
        .and_then(|l| l.strip_suffix(']'))
        .expect("the workflow lists its languages");
    let mut read: Vec<&str> = list
        .split(',')
        .map(|l| l.trim().trim_matches('\''))
        .collect();
    read.sort_unstable();
    assert_eq!(read, ["actions", "javascript-typescript", "python", "rust"]);
    // Each is what the scan is told to read, and what its results are kept under.
    for used in [
        "languages: ${{ matrix.language }}",
        "category: '/language:${{ matrix.language }}'",
    ] {
        assert!(workflow.contains(used), "{used}");
    }
}
