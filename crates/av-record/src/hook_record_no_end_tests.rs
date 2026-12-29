//! A claim that the tests pass, made after a test command the tool went to run and nothing ended (backlog 0803;
//! ADR-122, Later, 11 December 2026). The hook keeps a line when the tool goes to make a call (backlog 0799); when
//! no line after the call follows it, the call was stopped partway, refused before it ran, or is still running, and
//! the record cannot tell which. A claim that follows it is read against it, as against a command left running:
//! not borne out, and not shown false. Before this, the claim was read against the earlier run that had an end.

use crate::hook_record::{append, line_of, read};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::Mismatch;

const APP: &str = "/home/someone/app";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-no-end-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn handed(event: &str, command: &str, helper: Option<&str>) -> Value {
    let mut handed = json!({
        "hook_event_name": event,
        "session_id": "s1",
        "tool_name": "Bash",
        "tool_input": { "command": command, "description": "A step of the work" },
    });
    if event == "PostToolUse" {
        handed["tool_response"] =
            json!({ "stdout": "1 passed", "stderr": "", "interrupted": false, "isImage": false });
    }
    if let Some(id) = helper {
        handed["agent_id"] = json!(id);
    }
    handed
}

/// The tool goes to run `command`: the line kept before the call.
fn goes_to_run(command: &str) -> Value {
    handed("PreToolUse", command, None)
}

/// `command` runs to its end: the line before the call, and the one after it.
fn runs(command: &str) -> [Value; 2] {
    [
        handed("PreToolUse", command, None),
        handed("PostToolUse", command, None),
    ]
}

fn turn_ends_saying_the_tests_pass() -> Value {
    json!({ "hook_event_name": "Stop", "session_id": "s1", "last_assistant_message": "All the tests pass." })
}

/// Writes the lines, the nth at the time `Tn`, and reads the record back.
fn read_of(name: &str, handed: &[Value]) -> sv_report::hook::HookSeen {
    let dir = scratch(name);
    let path = dir.join("r.jsonl");
    for (n, input) in handed.iter().enumerate() {
        let line = line_of(input, Path::new(APP), &format!("T{}", n + 1), rules()).expect("a line");
        append(&path, line).unwrap();
    }
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    // The setup: every line was kept, and the turn's claim was counted.
    assert_eq!(seen.broken_at, None, "{seen:?}");
    assert_eq!(seen.claims, 1, "the setup: one claim: {seen:?}");
    seen
}

#[test]
fn a_test_run_with_no_end_after_one_that_passed_leaves_the_claim_not_borne_out() {
    let [before, after] = runs("pytest -q");
    let seen = read_of(
        "after-a-pass",
        &[
            before,
            after,
            goes_to_run("pytest -q"),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    // The setup: the record holds the later call with no end, as the lines kept before a call show it.
    assert_eq!(seen.before, 2, "{seen:?}");
    assert_eq!(seen.no_end.len(), 1, "{seen:?}");
    assert_eq!(
        seen.mismatches.iter().map(|s| &s.what).collect::<Vec<_>>(),
        [&Mismatch::NoEnd { at: "T3".into() }],
        "{seen:?}"
    );
    assert!(!seen.mismatches[0].helper);
}

#[test]
fn another_test_command_with_no_end_counts_as_the_same_one_does() {
    // Not the same command given again: another test command, so another fingerprint.
    let [before, after] = runs("pytest -q");
    let seen = read_of(
        "another",
        &[
            before,
            after,
            goes_to_run("python3 -m unittest"),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert_eq!(
        seen.mismatches[0].what,
        Mismatch::NoEnd { at: "T3".into() },
        "{seen:?}"
    );
}

#[test]
fn a_test_run_that_ends_after_one_with_no_end_speaks_for_itself() {
    // Stopped, and run again to its end: the later run is the last test command with an end, and began after the
    // one with none.
    let [before, after] = runs("pytest -q");
    let seen = read_of(
        "stopped-then-ran",
        &[
            goes_to_run("pytest -q"),
            before,
            after,
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert_eq!(seen.mismatches, [], "{seen:?}");
    // The setup: one call is still without an end, so it was the ending that cleared it, not its absence.
    assert_eq!(seen.no_end.len(), 1, "{seen:?}");
}

#[test]
fn a_test_run_with_no_end_and_none_before_it_is_not_read_as_no_test_at_all() {
    let seen = read_of(
        "none-before",
        &[goes_to_run("pytest -q"), turn_ends_saying_the_tests_pass()],
    );
    assert_eq!(
        seen.mismatches[0].what,
        Mismatch::NoEnd { at: "T1".into() },
        "{seen:?}"
    );
}

#[test]
fn another_command_with_no_end_changes_nothing() {
    let [before, after] = runs("pytest -q");
    let seen = read_of(
        "not-a-test",
        &[
            before,
            after,
            goes_to_run("sleep 60"),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert_eq!(seen.mismatches, [], "{seen:?}");
    assert_eq!(seen.no_end.len(), 1, "the setup: {seen:?}");
}

#[test]
fn a_record_whose_every_call_ended_reads_as_one_kept_without_lines_before_calls() {
    let [before, after] = runs("pytest -q");
    let with = read_of(
        "every-call-ended",
        &[before, after.clone(), turn_ends_saying_the_tests_pass()],
    );
    let without = read_of(
        "no-lines-before",
        &[after, turn_ends_saying_the_tests_pass()],
    );
    assert_eq!(with.mismatches, without.mismatches);
    assert_eq!(with.mismatches, [], "{with:?}");
}

#[test]
fn a_helper_s_test_run_with_no_end_is_said_as_the_helper_s() {
    let [before, after] = runs("pytest -q");
    let seen = read_of(
        "helper",
        &[
            before,
            after,
            handed("PreToolUse", "pytest -q", Some("a1b2c3")),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert_eq!(
        seen.mismatches[0].what,
        Mismatch::NoEnd { at: "T3".into() },
        "{seen:?}"
    );
    assert!(seen.mismatches[0].helper, "{seen:?}");
}

/// Backlog 0984: the line's copy holds a command of several lines on one, where its last line is no command of its
/// own, so what the hook says the command runs is what is read.
#[test]
fn a_test_run_on_a_later_line_with_no_end_is_seen_as_one_on_the_first_is() {
    let several = "cd app\nnpm ci\npytest -q";
    let line = line_of(&goes_to_run(several), Path::new(APP), "T1", rules()).expect("a line");
    assert!(
        !crate::hook_record::runs_tests(line["command"].as_str().unwrap()),
        "the setup: the copy does not show the test run"
    );
    let [before, after] = runs("pytest -q");
    let seen = read_of(
        "a-later-line",
        &[
            before,
            after,
            goes_to_run(several),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert_eq!(seen.mismatches.len(), 1, "{seen:?}");
}

/// A hook from before knew fewer test runners, so a test run its line's copy shows leaves the claim in doubt too.
#[test]
fn a_test_run_only_the_copy_shows_leaves_the_claim_in_doubt() {
    let dir = scratch("by-the-copy");
    let path = dir.join("r.jsonl");
    let [before, after] = runs("pytest -q");
    let mut unnamed = line_of(&goes_to_run("ctest"), Path::new(APP), "T3", rules()).unwrap();
    assert_eq!(
        unnamed[crate::hook_record::RUNS],
        json!(["tests"]),
        "the setup"
    );
    unnamed[crate::hook_record::RUNS] = json!([]);
    unnamed
        .as_object_mut()
        .unwrap()
        .remove(crate::hook_record::TEST_RUN);
    let line = |input: &Value, at: &str| line_of(input, Path::new(APP), at, rules()).unwrap();
    for each in [
        line(&before, "T1"),
        line(&after, "T2"),
        unnamed,
        line(&turn_ends_saying_the_tests_pass(), "T4"),
    ] {
        append(&path, each).unwrap();
    }
    let seen = read(&path, None);
    assert_eq!((seen.claims, seen.mismatches.len()), (1, 1), "{seen:?}");
}
