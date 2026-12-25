//! Backlog 0886: a test that finds no git, or no container backend, fails where one must be here, and every test
//! that takes such a path says so through `git_may_be_absent` or `backend_may_be_absent`. A test that returns early
//! is counted as passed, so until 25 December 2026 a runner with no git, or a broken Docker, stayed green.

use super::*;
use std::path::{Path, PathBuf};

fn env_of(set: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name| {
        set.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| (*v).to_owned())
    }
}

#[test]
fn git_must_be_here_on_githubs_runners_and_wherever_a_backend_or_git_is_asked_for() {
    assert!(!git_required(&env_of(&[])));
    assert!(git_required(&env_of(&[("GITHUB_ACTIONS", "true")])));
    assert!(git_required(&env_of(&[("SV_REQUIRE_GIT", "1")])));
    assert!(git_required(&env_of(&[("SV_REQUIRE_BACKEND", "1")])));
    // Only the value each one is given where it means yes.
    assert!(!git_required(&env_of(&[("GITHUB_ACTIONS", "false")])));
    assert!(!git_required(&env_of(&[("SV_REQUIRE_GIT", "0")])));
    assert!(!git_required(&env_of(&[("CI", "true")])));
}

#[test]
fn a_backend_must_be_here_only_where_it_is_asked_for() {
    assert!(!backend_required(&env_of(&[])));
    assert!(backend_required(&env_of(&[("SV_REQUIRE_BACKEND", "1")])));
    assert!(!backend_required(&env_of(&[("SV_REQUIRE_BACKEND", "0")])));
    // GitHub's Windows and ARM runners run the tests with no Docker this project uses.
    assert!(!backend_required(&env_of(&[("GITHUB_ACTIONS", "true")])));
    assert!(!backend_required(&env_of(&[("SV_REQUIRE_GIT", "1")])));
}

/// Every Rust file under each crate's `src` and `tests`, but for this module's own.
fn sources() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap().flatten() {
        for part in ["src", "tests"] {
            let dir = krate.path().join(part);
            if dir.is_dir() {
                walk(&dir, &mut files);
            }
        }
    }
    files.retain(|f| {
        !f.ends_with("test_support.rs") && !f.parent().unwrap().ends_with("test_support")
    });
    files.sort();
    files
}

/// Whether the file is test code by its place or its name.
fn is_test_file(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "tests")
        || path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with("tests.rs"))
}

/// What is wrong in one file's text, if anything: it finds a tool missing more times than it says so.
fn unsaid(text: &str, test_file: bool) -> Vec<String> {
    let mut wrong = Vec::new();
    let count = |needle: &str| text.matches(needle).count();
    // Asking git for its version is how a test here finds out whether git is installed.
    let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let asks_git = squeezed
        .matches("Command::new(\"git\").arg(\"--version\")")
        .count();
    let says_no_git = count("\"no git here");
    let git_calls = count("git_may_be_absent()");
    if says_no_git > git_calls {
        wrong.push(format!(
            "says it found no git {says_no_git} times and calls `git_may_be_absent` {git_calls}"
        ));
    }
    if asks_git > 0 && git_calls == 0 {
        wrong.push("asks whether git is installed and never calls `git_may_be_absent`".to_owned());
    }
    let says_no_backend = count("\"no container backend here");
    let backend_calls = count("backend_may_be_absent()");
    if says_no_backend > backend_calls {
        wrong.push(format!(
            "says it found no container backend {says_no_backend} times and calls `backend_may_be_absent` \
             {backend_calls}"
        ));
    }
    if test_file
        && backend_calls == 0
        && (squeezed.contains(".available().is_err()")
            || squeezed.contains("Err(absent)=backend.available()"))
    {
        wrong.push(
            "asks whether a container backend is here and never calls `backend_may_be_absent`"
                .to_owned(),
        );
    }
    wrong
}

#[test]
fn every_test_that_finds_a_tool_missing_says_so_through_the_helper() {
    let files = sources();
    // The setup: the walk reached tests that need git and tests that need a backend, in three crates.
    for seen in [
        "sv-check/src/git_ai_tests.rs",
        "sv-run/tests/fence.rs",
        "av-cli/tests/report.rs",
    ] {
        assert!(
            files.iter().any(|f| f.ends_with(seen)),
            "the walk did not reach {seen}: {} files",
            files.len()
        );
    }
    let mut calls = 0;
    let mut wrong = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        calls += text.matches("_may_be_absent()").count();
        for what in unsaid(&text, is_test_file(file)) {
            wrong.push(format!("{}: {what}", file.display()));
        }
    }
    assert!(
        calls > 60,
        "{calls} calls found: the walk or the count is wrong"
    );
    assert!(
        wrong.is_empty(),
        "a test that returns early is counted as passed (backlog 0886). Where a test finds no git or no container \
         backend, call `sv_check::test_support::git_may_be_absent()` or `backend_may_be_absent()` before it \
         returns:\n  {}",
        wrong.join("\n  ")
    );
}

#[test]
fn the_rule_sees_a_quiet_return_and_passes_one_that_says_so() {
    let quiet = "if Command::new(\"git\").arg(\"--version\").output().is_err() {\n    return;\n}\n";
    assert_eq!(unsaid(quiet, true).len(), 1);
    let said = "if Command::new(\"git\")\n    .arg(\"--version\")\n    .output()\n    .is_err()\n{\n    \
                println!(\"no git here; this needs it\");\n    sv_check::test_support::git_may_be_absent();\n    \
                return;\n}\n";
    assert!(unsaid(said, true).is_empty());
    let twice =
        "println!(\"no git here; a\");\ngit_may_be_absent();\nprintln!(\"no git here; b\");\n";
    assert_eq!(unsaid(twice, true).len(), 1);

    let no_backend = "if backend.available().is_err() {\n    println!(\"no container backend here; x\");\n    \
                      return;\n}\n";
    assert_eq!(unsaid(no_backend, true).len(), 2);
    let silent = "if let Err(absent) = backend.available() {\n    return;\n}\n";
    assert_eq!(unsaid(silent, true).len(), 1);
    // The program's own code asks the same question, and is not a test.
    assert!(unsaid(silent, false).is_empty());
}
