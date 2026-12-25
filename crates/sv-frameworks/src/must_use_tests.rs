//! Backlog 0926: the types that stand for what was found are marked `#[must_use]`, so a call that works one out and
//! drops it is a warning, and CI fails on a warning. The compiler holds the rule; this holds the marks, since a mark
//! taken off fails nothing by itself.

use std::path::Path;

/// Each marked type: its file under `crates/`, and the line that declares it.
const MARKED: [(&str, &str); 19] = [
    ("av-record/src/checkpoint.rs", "pub enum Standing {"),
    ("av-record/src/claims.rs", "pub enum Standing {"),
    ("av-record/src/claims.rs", "pub enum Held {"),
    ("av-record/src/groups.rs", "pub enum Verdict {"),
    ("av-record/src/outside_note.rs", "pub enum Standing {"),
    ("av-record/src/task_word.rs", "pub enum Standing {"),
    ("cv-cli/src/tools.rs", "pub enum Status {"),
    ("cv-live/src/cloudflare.rs", "pub enum Standing {"),
    ("cv-rules/src/lib.rs", "pub struct Checked {"),
    ("cv-rules/src/outcome.rs", "pub enum Outcome {"),
    ("sv-check/src/adapters.rs", "pub enum Outcome {"),
    ("sv-check/src/config.rs", "pub enum Outcome {"),
    ("sv-check/src/config.rs", "pub struct ConfigReport {"),
    ("sv-check/src/suite.rs", "pub enum SuiteOutcome<'a> {"),
    ("sv-core/src/finding.rs", "pub struct Finding {"),
    ("sv-core/src/verified.rs", "pub struct Verified {"),
    ("sv-report/src/lib.rs", "pub enum Status {"),
    ("sv-report/src/lib.rs", "pub enum RunStatus {"),
    ("sv-report/src/threats.rs", "pub enum ThreatStatus {"),
];

/// Whether the declaration on line `at` carries the mark among the attributes just above it.
fn marked(lines: &[&str], at: usize) -> bool {
    lines[..at]
        .iter()
        .rev()
        .take_while(|line| {
            let line = line.trim_start();
            line.starts_with("#[")
                || line.starts_with(")]")
                || !line.starts_with("//") && line.starts_with(' ')
        })
        .any(|line| line.starts_with("#[must_use"))
}

#[test]
fn every_type_that_stands_for_what_was_found_is_marked_must_use() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for (file, declared) in MARKED {
        let text = std::fs::read_to_string(crates.join(file))
            .unwrap_or_else(|e| panic!("the setup: {file} is read: {e}"));
        let lines: Vec<&str> = text.lines().collect();
        let at: Vec<usize> = (0..lines.len()).filter(|&i| lines[i] == declared).collect();
        assert_eq!(
            at.len(),
            1,
            "the setup: `{declared}` is declared once in {file}"
        );
        assert!(
            marked(&lines, at[0]),
            "`{declared}` in {file} is not marked `#[must_use]`: a call that works it out and drops it would compile \
             without a word"
        );
    }
}

#[test]
fn the_mark_is_looked_for_among_the_attributes_above_and_no_further() {
    let with = [
        "/// What it is.",
        "#[must_use = \"why\"]",
        "#[derive(Debug)]",
        "pub enum A {",
    ];
    assert!(marked(&with, 3));
    let without = [
        "#[must_use]",
        "pub enum B {}",
        "",
        "/// Another.",
        "#[derive(Debug)]",
        "pub enum A {",
    ];
    assert!(!marked(&without, 5));
}
