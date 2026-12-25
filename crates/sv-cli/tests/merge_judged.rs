//! `tools/merge_judged.py` and the workflow that runs it after each push to `main` (backlog 0927; ADR-158, Later, 25
//! December 2026).
//!
//! The required "Decision records" check is only a name to GitHub, and while the policy that lets the real one start
//! is not in force, a pull request that adds a job of that name passes it (backlog 0918). The script says afterwards
//! which workflow and which trigger the check on each merged commit came from. Its own test holds how it decides;
//! these hold that the test runs, that the workflow runs the script on every push to `main` with a token that may
//! only read, and that both are code-owned.

use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

/// The lines that are not comments.
fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn the_merge_check_passes_its_own_test() {
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/merge_judged.py"))
        .arg("--self-test")
        .env_remove("GITHUB_TOKEN")
        .output()
        .expect("python3 runs");
    let said =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("merge_judged self-test: ok"), "{said}");
}

#[test]
fn it_watches_the_real_workflow_and_its_trigger() {
    let script = read("tools/merge_judged.py");
    for line in [
        "REPO = \"abbyshade111/StackVet\"\n",
        "CHECK = \"Decision records\"\n",
        "WORKFLOW = \".github/workflows/decision-records.yml\"\n",
        "EVENT = \"pull_request_target\"\n",
    ] {
        assert!(script.contains(line), "the script does not say {line}");
    }
    // What it watches is really there: the workflow file, the trigger it starts on, and the job's name.
    let real = code(&read(".github/workflows/decision-records.yml"));
    assert!(
        real.contains("\non:\n  pull_request_target:\n"),
        "the real workflow's trigger moved"
    );
    assert!(
        real.contains("    name: Decision records\n"),
        "the real job's name moved"
    );
}

#[test]
fn every_push_to_main_runs_it_with_a_token_that_may_only_read() {
    let workflow = code(&read(".github/workflows/merge-judged.yml"));
    assert!(
        workflow.contains("on:\n  push:\n    branches: [main]\n"),
        "the workflow is not started by a push to main:\n{workflow}"
    );
    assert!(
        workflow
            .contains("permissions:\n  contents: read\n  checks: read\n  actions: read\n\njobs:"),
        "the token may do more than read, or less than the script needs"
    );
    assert!(
        !workflow.contains(": write"),
        "something in the workflow may write"
    );
    assert_eq!(
        workflow.matches("permissions:").count(),
        1,
        "a job sets permissions of its own"
    );
    assert!(workflow.contains("          persist-credentials: false\n"));
    assert_eq!(
        workflow.matches("uses:").count(),
        1,
        "a step other than the checkout uses somebody else's code"
    );
    assert!(
        workflow
            .contains("python3 -I tools/merge_judged.py --before \"$BEFORE\" --after \"$AFTER\"\n"),
        "the workflow does not judge what the push brought"
    );
    assert!(
        workflow.contains(
            "          BEFORE: ${{ github.event.before }}\n          AFTER: ${{ github.sha }}\n"
        ),
        "the two commits do not reach the script through the environment"
    );
    assert!(workflow.contains("python3 -I tools/merge_judged.py --self-test\n"));
    // Nothing softens a failure: the step that judges is not allowed to fail quietly.
    assert!(
        !workflow.contains("continue-on-error"),
        "a failure here would not turn the run red"
    );
    assert!(
        !workflow.contains("|| true"),
        "a failure here would not turn the run red"
    );
}

#[test]
fn the_script_is_code_owned() {
    let owners = read(".github/CODEOWNERS");
    assert!(
        owners
            .lines()
            .any(|line| line.starts_with("/tools/merge_judged.py ")
                && line.ends_with("@abbyshade111"))
    );
    assert!(
        owners
            .lines()
            .any(|line| line.starts_with("/.github/workflows/ "))
    );
}
