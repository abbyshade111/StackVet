//! Test runs that disagree (backlog 0785; ADR-122, Later, 11 December 2026, "runs that disagree"; the owner's word
//! that day): when two test commands since the last file write ended differently, each run by a different one of
//! the session and its helpers, a claim that the tests pass is not borne out and not shown false, whichever came
//! last. One runner's own runs are in order, and are read as before. Every input here is made up.

use crate::hook_record::{SAYS, append, line_of, read};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::{HookSeen, Mismatch};

const APP: &str = "/home/someone/app";
const TEST: &str = "python3 -m pytest -q";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-disagree-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What Claude Code hands the hook after a command in `session`, by the helper `runner` or by the session itself.
fn test_run(session: &str, runner: Option<&str>, failed: bool) -> Value {
    let mut handed = json!({
        "hook_event_name": if failed { "PostToolUseFailure" } else { "PostToolUse" },
        "session_id": session, "tool_name": "Bash", "tool_input": { "command": TEST }, "cwd": APP,
    });
    if let Some(id) = runner {
        handed["agent_id"] = json!(id);
    }
    handed
}

fn passed(runner: Option<&str>) -> Value {
    test_run("session-one", runner, false)
}

fn failed(runner: Option<&str>) -> Value {
    test_run("session-one", runner, true)
}

fn left_running(runner: Option<&str>) -> Value {
    let mut handed = passed(runner);
    handed["tool_input"]["run_in_background"] = json!(true);
    handed["tool_response"] = json!({ "stdout": "", "backgroundTaskId": "made-up-task" });
    handed
}

fn wrote(file: &str) -> Value {
    json!({
        "hook_event_name": "PostToolUse", "session_id": "session-one", "tool_name": "Edit", "cwd": APP,
        "tool_input": { "file_path": format!("{APP}/{file}"), "old_string": "a", "new_string": "b" },
    })
}

/// A turn's end at which the tool says the tests pass.
fn ended_saying_the_tests_pass() -> Value {
    json!({
        "hook_event_name": "Stop", "session_id": "session-one", "cwd": APP,
        "last_assistant_message": "All 12 tests pass.",
    })
}

/// The record these inputs make, with a turn's end saying the tests pass put after them, read. Each line's time is
/// its place, from 1: `T1`, `T2`, and so on.
fn read_of(name: &str, inputs: &[Value]) -> HookSeen {
    let dir = scratch(name);
    let path = dir.join("record.jsonl");
    for (n, input) in inputs.iter().enumerate() {
        let line = line_of(input, Path::new(APP), &format!("T{}", n + 1), rules())
            .unwrap_or_else(|| panic!("the setup: no line for {input}"));
        append(&path, line).unwrap();
    }
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none(), "the setup: {:?}", seen.not_read);
    assert_eq!(seen.broken_at, None, "the setup: the chain holds");
    seen
}

/// What the record shows against a claim made at a turn's end after `before`: `None` when it bears the claim out.
fn against(name: &str, before: &[Value]) -> Option<Mismatch> {
    let mut inputs = before.to_vec();
    inputs.push(ended_saying_the_tests_pass());
    let seen = read_of(name, &inputs);
    assert_eq!(seen.claims, 1, "the setup: the claim was kept");
    assert!(seen.mismatches.len() <= 1);
    seen.mismatches.first().map(|said| said.what.clone())
}

fn disagree(failed_at: &str, passed_at: &str) -> Option<Mismatch> {
    Some(Mismatch::RunsDisagree {
        failed_at: failed_at.into(),
        passed_at: passed_at.into(),
    })
}

#[test]
fn two_helpers_whose_runs_disagree_leave_the_claim_neither_borne_out_nor_shown_false() {
    // The failing run last: before, "contradicted".
    assert_eq!(
        against("fail-last", &[passed(Some("one")), failed(Some("two"))]),
        disagree("T2", "T1")
    );
    // The passing run last: before, borne out.
    assert_eq!(
        against("pass-last", &[failed(Some("one")), passed(Some("two"))]),
        disagree("T1", "T2")
    );
}

#[test]
fn a_helper_and_the_session_itself_can_disagree_too() {
    assert_eq!(
        against("helper-then-own", &[failed(Some("one")), passed(None)]),
        disagree("T1", "T2")
    );
    assert_eq!(
        against("own-then-helper", &[passed(None), failed(Some("one"))]),
        disagree("T2", "T1")
    );
}

#[test]
fn one_runner_s_own_runs_are_in_order_and_are_read_as_before() {
    // The session itself, with no helper anywhere: a record from before the mark reads so too.
    assert_eq!(against("own-fixed", &[failed(None), passed(None)]), None);
    assert_eq!(
        against("own-broke", &[passed(None), failed(None)]),
        Some(Mismatch::LastTestFailed { at: "T2".into() })
    );
    // One helper.
    assert_eq!(
        against("helper-fixed", &[failed(Some("one")), passed(Some("one"))]),
        None
    );
    assert_eq!(
        against("helper-broke", &[passed(Some("one")), failed(Some("one"))]),
        Some(Mismatch::LastTestFailed { at: "T2".into() })
    );
}

#[test]
fn each_runner_s_last_run_stands_for_it() {
    // The first helper failed, ran again and passed, and the second passed: nobody's last run failed.
    assert_eq!(
        against(
            "reran",
            &[
                failed(Some("one")),
                passed(Some("one")),
                passed(Some("two"))
            ]
        ),
        None
    );
    // Both ended failing: they agree, and the record shows otherwise as before.
    assert_eq!(
        against(
            "both-failed",
            &[
                failed(Some("one")),
                passed(Some("two")),
                failed(Some("two"))
            ]
        ),
        Some(Mismatch::LastTestFailed { at: "T3".into() })
    );
    // The session passed, a helper failed, and the session passed again: the helper's last run still failed.
    assert_eq!(
        against(
            "own-reran",
            &[passed(None), failed(Some("one")), passed(None)]
        ),
        disagree("T2", "T3")
    );
}

#[test]
fn a_file_written_between_two_runs_ends_the_disagreement() {
    // Fixed, then run again by someone else: the run before the write is of the app as it was.
    assert_eq!(
        against(
            "write-between",
            &[
                failed(Some("one")),
                wrote("average.py"),
                passed(Some("two"))
            ]
        ),
        None
    );
    assert_eq!(
        against(
            "write-between-fails",
            &[
                passed(Some("one")),
                wrote("average.py"),
                failed(Some("two"))
            ]
        ),
        Some(Mismatch::LastTestFailed { at: "T3".into() })
    );
    // A file written after both: what it says of a file written since is said, as before.
    assert_eq!(
        against(
            "write-after",
            &[
                failed(Some("one")),
                passed(Some("two")),
                wrote("average.py")
            ]
        ),
        Some(Mismatch::WrittenSince {
            at: "T2".into(),
            files: 1
        })
    );
}

#[test]
fn a_last_run_left_running_is_said_as_left_running_whatever_came_before() {
    assert_eq!(
        against(
            "left-running",
            &[failed(Some("one")), passed(Some("two")), left_running(None)]
        ),
        Some(Mismatch::LeftRunning { at: "T3".into() })
    );
    // And a run left running is not an end: it disagrees with nothing.
    assert_eq!(
        against(
            "left-then-passed",
            &[left_running(Some("one")), passed(Some("two"))]
        ),
        None
    );
}

#[test]
fn runs_in_two_sessions_are_never_set_against_each_other() {
    let other = test_run("session-two", Some("one"), true);
    assert_eq!(against("two-sessions", &[other, passed(Some("two"))]), None);
}

#[test]
fn a_claim_before_a_turn_s_end_is_read_the_same_way() {
    let said = json!({
        "hook_event_name": SAYS, "session_id": "session-one", "cwd": APP,
        "message_id": "msg_made_up", "delta": "All 12 tests pass.",
    });
    let seen = read_of(
        "mid-turn",
        &[
            failed(Some("one")),
            passed(Some("two")),
            said,
            wrote("notes.md"),
        ],
    );
    assert_eq!(seen.claims_mid_turn, 1, "the setup: the claim was kept");
    assert_eq!(
        seen.mismatches_mid_turn
            .first()
            .map(|said| said.what.clone()),
        disagree("T1", "T2")
    );
}
