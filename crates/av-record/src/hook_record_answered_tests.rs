//! Which runs of a tool with no line of its own the hook keeps (backlog 0801; ADR-122, Later, 10 December 2026): each
//! run in a session while an asking for that tool there is unanswered, and an asking is answered only by a run of
//! the very call that was asked about.

use crate::hook_record::{ASKED, RAN, asked_and_waiting, line_of};
use serde_json::{Value, json};
use std::path::Path;

const TOOL: &str = "mcp__notes__delete";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// The line the hook makes when Claude Code asks about `TOOL` given `given`, or when it then ran.
fn made(event: &str, session: &str, tool: &str, given: Value) -> Value {
    line_of(
        &json!({ "hook_event_name": event, "session_id": session, "tool_name": tool, "tool_input": given }),
        Path::new("/app"),
        "T",
        rules(),
    )
    .expect("a line")
}

fn asked(given: Value) -> Value {
    made("PermissionRequest", "s", TOOL, given)
}

fn ran(given: Value) -> Value {
    made("PostToolUse", "s", TOOL, given)
}

fn record(lines: &[Value]) -> Vec<u8> {
    lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        .into_bytes()
}

fn waiting(lines: &[Value]) -> bool {
    asked_and_waiting(&record(lines), "s", TOOL)
}

#[test]
fn the_setup_makes_the_lines_the_hook_makes() {
    let (asking, run) = (asked(json!({ "id": 1 })), ran(json!({ "id": 1 })));
    assert_eq!(asking["event"], ASKED);
    assert_eq!(run["event"], RAN);
    assert_eq!(asking["print"], run["print"]);
    assert_ne!(asking["print"], ran(json!({ "id": 2 }))["print"]);
}

#[test]
fn a_run_of_something_else_does_not_answer_an_asking_and_a_run_of_the_same_call_does() {
    let one = json!({ "id": 1 });
    let two = json!({ "id": 2 });
    // What backlog 0801 found: asked about one thing, ran another, then ran the thing asked about.
    assert!(waiting(&[asked(one.clone())]));
    assert!(
        waiting(&[asked(one.clone()), ran(two.clone())]),
        "the run of something else leaves the asking open, so the next run is kept too"
    );
    assert!(!waiting(&[
        asked(one.clone()),
        ran(two.clone()),
        ran(one.clone())
    ]));
    // And answered at once when the call asked about is the one that runs.
    assert!(!waiting(&[asked(one.clone()), ran(one.clone())]));
    // A tool that failed answers it as one that worked does.
    let failed = made("PostToolUseFailure", "s", TOOL, one.clone());
    assert_eq!(failed["failed"], true, "the setup: a failed run");
    assert!(!waiting(&[asked(one), failed]));
}

#[test]
fn each_run_answers_one_asking_and_a_run_before_an_asking_answers_none() {
    let one = json!({ "id": 1 });
    let two = json!({ "id": 2 });
    assert!(waiting(&[
        asked(one.clone()),
        asked(one.clone()),
        ran(one.clone())
    ]));
    assert!(!waiting(&[
        asked(one.clone()),
        asked(one.clone()),
        ran(one.clone()),
        ran(one.clone())
    ]));
    // Two askings for different calls: each waits for its own.
    assert!(waiting(&[
        asked(one.clone()),
        asked(two.clone()),
        ran(one.clone())
    ]));
    assert!(waiting(&[
        asked(one.clone()),
        asked(two.clone()),
        ran(two.clone())
    ]));
    assert!(!waiting(&[
        asked(one.clone()),
        asked(two.clone()),
        ran(two),
        ran(one.clone())
    ]));
    // A run written before the asking is not its answer.
    assert!(waiting(&[ran(one.clone()), asked(one)]));
}

#[test]
fn an_asking_keeps_runs_coming_in_its_own_session_and_for_its_own_tool_only() {
    let one = json!({ "id": 1 });
    let lines = [asked(one.clone())];
    assert!(asked_and_waiting(&record(&lines), "s", TOOL), "the setup");
    assert!(!asked_and_waiting(&record(&lines), "another-session", TOOL));
    assert!(!asked_and_waiting(&record(&lines), "s", "mcp__notes__list"));
    // And the same call run in another session, or by another tool, does not answer it.
    let elsewhere = made("PostToolUse", "another-session", TOOL, one.clone());
    let another = made("PostToolUse", "s", "mcp__notes__list", one.clone());
    assert_eq!(
        elsewhere["print"], lines[0]["print"],
        "the setup: the same call"
    );
    assert!(waiting(&[asked(one.clone()), elsewhere]));
    assert!(waiting(&[asked(one), another]));
}

#[test]
fn a_line_with_no_fingerprint_answers_nothing() {
    // A record is a file on the person's computer: a line written by hand, or by an older hook.
    let asking = json!({ "event": ASKED, "session": "s", "tool": TOOL });
    let run = json!({ "event": RAN, "session": "s", "tool": TOOL });
    assert!(waiting(&[asking.clone(), run.clone()]));
    let empty = json!({ "event": RAN, "session": "s", "tool": TOOL, "print": "" });
    assert!(waiting(&[
        json!({ "event": ASKED, "session": "s", "tool": TOOL, "print": "" }),
        empty
    ]));
    assert!(waiting(&[asked(json!({ "id": 1 })), run]));
}

#[test]
fn a_reader_then_finds_the_asking_answered_and_the_run_of_something_else_beside_it() {
    // The three lines the hook now keeps for what backlog 0801 found, read as a report reads them.
    let one = json!({ "id": 1 });
    let two = json!({ "id": 2 });
    let seen = crate::asked::of(&record(&[
        asked(one.clone()),
        ran(two.clone()),
        ran(one.clone()),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 1), "{seen:?}");
    assert!(seen.not_run.is_empty(), "{seen:?}");
    // Refused, and then the tool went on to other calls: each is on the record, and none is taken for the answer.
    let seen = crate::asked::of(&record(&[asked(one), ran(two), ran(json!({ "id": 3 }))]));
    assert_eq!((seen.asked, seen.ran), (1, 0), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1);
    assert!(seen.not_run[0].other_next, "{seen:?}");
    assert_eq!(seen.not_run[0].ran_later, 0);
}
