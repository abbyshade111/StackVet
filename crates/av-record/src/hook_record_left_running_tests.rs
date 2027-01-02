//! A command Claude Code left running in the background (backlog 0797; ADR-122, Later, 10 December 2026): the hook
//! is run when such a command is started, not when it ends, so its line keeps that one fact, nothing else of what
//! Claude Code answered, and a reader never says it finished.
//!
//! The answers here have the fields the owner's session of 10 December 2026 was handed (Claude Code 2.1.341), with
//! made-up values.

use crate::hook_record::{append, line_of, read};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::Mismatch;

const APP: &str = "/home/someone/app";
const TASK: &str = "bxv39ry4u";
const OUTPUT: &str = "/private/tmp/somewhere/tasks/bxv39ry4u.output";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-left-running-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What Claude Code answers for a command it left running.
fn left_running() -> Value {
    json!({
        "stdout": "", "stderr": "", "interrupted": false, "isImage": false, "noOutputExpected": false,
        "backgroundTaskId": TASK, "backgroundOutputPath": OUTPUT,
    })
}

/// What it answers for a command that ran to its end.
fn ended() -> Value {
    json!({ "stdout": "Ran 1 test in 90.004s OK", "stderr": "", "interrupted": false, "isImage": false,
            "noOutputExpected": false })
}

fn handed(event: &str, tool: &str, input: Value, answer: Option<Value>) -> Value {
    let mut handed = json!({ "hook_event_name": event, "session_id": "s1", "tool_name": tool, "tool_input": input });
    if let Some(answer) = answer {
        handed["tool_response"] = answer;
    }
    handed
}

fn line(event: &str, tool: &str, input: Value, answer: Option<Value>) -> Value {
    line_of(
        &handed(event, tool, input, answer),
        Path::new(APP),
        "T",
        rules(),
    )
    .expect("the hook writes a line for this")
}

#[test]
fn a_command_whose_answer_names_a_background_task_is_kept_as_left_running_and_nothing_else_of_the_answer_is()
 {
    // Moved to the background by Claude Code, as when a message arrives while it runs: the tool did not ask for it.
    let kept = line(
        "PostToolUse",
        "Bash",
        json!({ "command": "python3 -m unittest test_slow.py" }),
        Some(left_running()),
    );
    assert_eq!(kept["left_running"], json!(true), "{kept}");
    assert_eq!(kept["command"], "python3 -m unittest test_slow.py");
    let text = kept.to_string();
    for never in [TASK, OUTPUT, "backgroundTaskId", "stdout", "interrupted"] {
        assert!(!text.contains(never), "{never} was kept: {text}");
    }
}

#[test]
fn a_command_the_tool_asked_to_run_in_the_background_is_kept_as_left_running() {
    let input = json!({ "command": "pytest -q", "run_in_background": true });
    for answer in [Some(left_running()), None] {
        let kept = line("PostToolUse", "Bash", input.clone(), answer);
        assert_eq!(kept["left_running"], json!(true), "{kept}");
    }
}

#[test]
fn a_command_that_ran_to_its_end_has_no_such_field_and_its_output_is_still_not_kept() {
    let kept = line(
        "PostToolUse",
        "Bash",
        json!({ "command": "pytest -q" }),
        Some(ended()),
    );
    assert!(kept.get("left_running").is_none(), "{kept}");
    assert!(!kept.to_string().contains("90.004"), "{kept}");
    // With no answer handed over at all, as an older Claude Code may: the line is what it always was.
    let bare = line(
        "PostToolUse",
        "Bash",
        json!({ "command": "pytest -q" }),
        None,
    );
    assert!(bare.get("left_running").is_none(), "{bare}");
    assert_eq!(bare["command"], kept["command"]);
}

#[test]
fn only_a_real_task_id_or_a_real_yes_counts() {
    // An answer is text from another program: an empty id, or one that is not text, names no task.
    for id in [json!(""), json!(null), json!(7), json!(true), json!({})] {
        let mut answer = ended();
        answer["backgroundTaskId"] = id.clone();
        let kept = line(
            "PostToolUse",
            "Bash",
            json!({ "command": "pytest -q" }),
            Some(answer),
        );
        assert!(kept.get("left_running").is_none(), "{id}: {kept}");
    }
    for asked in [json!(false), json!("true"), json!(1), json!(null)] {
        let kept = line(
            "PostToolUse",
            "Bash",
            json!({ "command": "pytest -q", "run_in_background": asked }),
            Some(ended()),
        );
        assert!(kept.get("left_running").is_none(), "{asked}: {kept}");
    }
}

#[test]
fn a_command_that_failed_and_a_file_write_are_never_marked_left_running() {
    // Claude Code hands a command over as failed when it could not run it: that is the line's fact.
    let failed = line(
        "PostToolUseFailure",
        "Bash",
        json!({ "command": "pytest -q", "run_in_background": true }),
        Some(left_running()),
    );
    assert!(failed.get("left_running").is_none(), "{failed}");
    let wrote = line(
        "PostToolUse",
        "Write",
        json!({ "file_path": "/home/someone/app/a.py", "run_in_background": true }),
        Some(left_running()),
    );
    assert!(wrote.get("left_running").is_none(), "{wrote}");
    assert_eq!(wrote["file"], "a.py");
}

/// The record at `path`, with one line for each thing the hook was handed, in order, at times T1, T2, and so on.
fn record(path: &Path, handed: &[Value]) {
    for (n, input) in handed.iter().enumerate() {
        let at = format!("T{}", n + 1);
        let line = line_of(input, Path::new(APP), &at, rules()).expect("a line");
        append(path, line).unwrap();
    }
}

fn test_left_running() -> Value {
    handed(
        "PostToolUse",
        "Bash",
        json!({ "command": "pytest -q", "run_in_background": true }),
        Some(left_running()),
    )
}

fn test_ended() -> Value {
    handed(
        "PostToolUse",
        "Bash",
        json!({ "command": "pytest -q" }),
        Some(ended()),
    )
}

fn turn_ends_saying_the_tests_pass() -> Value {
    json!({ "hook_event_name": "Stop", "session_id": "s1", "last_assistant_message": "All the tests pass." })
}

#[test]
fn a_test_run_left_running_is_not_read_as_one_that_finished() {
    let dir = scratch("read");
    let path = dir.join("r.jsonl");
    record(
        &path,
        &[test_left_running(), turn_ends_saying_the_tests_pass()],
    );
    let seen = read(&path, None);
    assert_eq!(seen.tests, 1, "the setup: one test command is counted");
    assert!(seen.last_test_left_running, "{seen:?}");
    assert!(!seen.last_test_failed, "left running is not failed");
    // The claim that follows is not borne out, and is not called contradicted either.
    assert_eq!(seen.claims, 1);
    assert_eq!(seen.mismatches.len(), 1, "{seen:?}");
    assert_eq!(
        seen.mismatches[0].what,
        Mismatch::LeftRunning {
            at: "T1".to_owned()
        }
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_last_test_command_is_what_counts_whichever_way_round() {
    let dir = scratch("order");
    // Left running, and then run to its end: the claim stands as it would with the second alone.
    let path = dir.join("then-ended.jsonl");
    record(
        &path,
        &[
            test_left_running(),
            test_ended(),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    let seen = read(&path, None);
    assert!(!seen.last_test_left_running, "{seen:?}");
    assert_eq!(seen.mismatches, [], "{seen:?}");
    // Run to its end, and then left running: the earlier run does not speak for the later one.
    let path = dir.join("then-left.jsonl");
    record(
        &path,
        &[
            test_ended(),
            test_left_running(),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    let seen = read(&path, None);
    assert!(seen.last_test_left_running, "{seen:?}");
    assert_eq!(
        seen.mismatches[0].what,
        Mismatch::LeftRunning {
            at: "T2".to_owned()
        }
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_yes_that_is_not_a_yes_in_the_record_is_not_taken_for_one() {
    // The record is a file on the person's computer: a field that is not exactly `true` says nothing.
    let dir = scratch("not-a-yes");
    for (n, value) in [json!("true"), json!(1), json!(false), json!(null)]
        .into_iter()
        .enumerate()
    {
        let path = dir.join(format!("{n}.jsonl"));
        let mut line = line_of(&test_ended(), Path::new(APP), "T1", rules()).unwrap();
        line["left_running"] = value.clone();
        append(&path, line).unwrap();
        let seen = read(&path, None);
        assert_eq!(seen.tests, 1);
        assert!(!seen.last_test_left_running, "{value}: {seen:?}");
    }
    std::fs::remove_dir_all(&dir).ok();
}
