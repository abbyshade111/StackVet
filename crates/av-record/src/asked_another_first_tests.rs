//! An asking answered only after a run of the same tool given something else (backlog 0805; ADR-159, Later, 11
//! December 2026): asked, the same tool ran on another thing, and then what was asked about ran. The record cannot
//! tell a yes that came late from a no followed by a later allowing, so how many there were is said beside the count
//! of askings run after, and that count is as it was.

use super::*;
use crate::hook_record::line_of;
use serde_json::{Value, json};

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn record(inputs: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T03:57:{n:02}Z");
        let line = line_of(input, Path::new("/app"), &at, rules()).expect("a line");
        text.push_str(&line.to_string());
        text.push('\n');
    }
    text.into_bytes()
}

fn handed(event: &str, session: &str, tool: &str, input: Value, helper: Option<&str>) -> Value {
    let mut handed = json!({ "hook_event_name": event, "session_id": session, "tool_name": tool, "tool_input": input });
    if let Some(id) = helper {
        handed["agent_id"] = json!(id);
    }
    handed
}

fn asks(tool: &str, input: Value) -> Value {
    handed("PermissionRequest", "s", tool, input, None)
}

fn ran(tool: &str, input: Value) -> Value {
    handed("PostToolUse", "s", tool, input, None)
}

const FETCH: &str = "mcp__docs__fetch";

#[test]
fn an_asking_run_only_after_another_run_of_its_tool_is_counted_as_run_and_said_apart() {
    // As backlog 0805 found it: asked for one call, a run of another call of that tool, then a run of the first.
    let seen = of(&record(&[
        asks(FETCH, json!({ "page": "one" })),
        ran(FETCH, json!({ "page": "two" })),
        ran(FETCH, json!({ "page": "one" })),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 1), "{seen:?}");
    assert_eq!(seen.ran_after_another, 1, "{seen:?}");
    assert_eq!(seen.not_run, []);
    // A command, the same way.
    let seen = of(&record(&[
        asks("Bash", json!({ "command": "rm -rf data" })),
        ran("Bash", json!({ "command": "ls" })),
        ran("Bash", json!({ "command": "rm -rf data" })),
    ]));
    assert_eq!((seen.ran, seen.ran_after_another), (1, 1), "{seen:?}");
}

#[test]
fn an_asking_run_straight_after_is_not_said_apart() {
    let seen = of(&record(&[
        asks(FETCH, json!({ "page": "one" })),
        ran(FETCH, json!({ "page": "one" })),
        ran(FETCH, json!({ "page": "two" })),
    ]));
    assert_eq!((seen.ran, seen.ran_after_another), (1, 0), "{seen:?}");
}

#[test]
fn a_run_of_another_tool_or_of_another_session_or_runner_in_between_is_not_one() {
    for (between, why) in [
        (ran("Bash", json!({ "command": "ls" })), "another tool"),
        (
            handed("PostToolUse", "t", FETCH, json!({ "page": "two" }), None),
            "another session",
        ),
        (
            handed(
                "PostToolUse",
                "s",
                FETCH,
                json!({ "page": "two" }),
                Some("a1b2c3"),
            ),
            "a helper",
        ),
    ] {
        let seen = of(&record(&[
            asks(FETCH, json!({ "page": "one" })),
            between,
            ran(FETCH, json!({ "page": "one" })),
        ]));
        assert_eq!(
            (seen.ran, seen.ran_after_another),
            (1, 0),
            "{why}: {seen:?}"
        );
    }
}

#[test]
fn an_asking_never_run_is_not_said_apart_however_much_ran_after_it() {
    let seen = of(&record(&[
        asks(FETCH, json!({ "page": "one" })),
        ran(FETCH, json!({ "page": "two" })),
    ]));
    assert_eq!((seen.ran, seen.ran_after_another), (0, 0), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1);
}

#[test]
fn a_report_s_file_names_the_count_only_when_there_is_one() {
    let none = serde_json::to_value(of(&record(&[
        asks(FETCH, json!({ "page": "one" })),
        ran(FETCH, json!({ "page": "one" })),
    ])))
    .unwrap();
    assert!(none.get("ran_after_another").is_none(), "{none}");
    let one = serde_json::to_value(of(&record(&[
        asks(FETCH, json!({ "page": "one" })),
        ran(FETCH, json!({ "page": "two" })),
        ran(FETCH, json!({ "page": "one" })),
    ])))
    .unwrap();
    assert_eq!(one["ran_after_another"], 1, "{one}");
}
