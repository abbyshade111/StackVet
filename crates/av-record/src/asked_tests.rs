//! What the hook record shows of the permissions asked for (backlog 0718): an asking the tool then ran after, one it
//! did not, the same call coming again, and what a hook cannot tell.

use super::*;
use crate::hook_record::line_of;
use serde_json::{Value, json};

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// The record's bytes for these hook inputs, each as `sv hook-record` would write it, in order.
fn record(inputs: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-11-22T03:57:{n:02}Z");
        let line = line_of(input, Path::new("/app"), &at, rules()).expect("a line");
        text.push_str(&line.to_string());
        text.push('\n');
    }
    text.into_bytes()
}

fn asks(session: &str, tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PermissionRequest", "session_id": session, "tool_name": tool, "tool_input": input })
}

fn ran(session: &str, tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PostToolUse", "session_id": session, "tool_name": tool, "tool_input": input })
}

const CHECK: &str = "mcp__stackvet__stackvet_check";
const STATUS: &str = "mcp__stackvet__stackvet_status";

#[test]
fn an_asking_the_tool_ran_after_is_counted_as_run_and_one_it_did_not_is_listed() {
    // As the owner's trial of 22 November 2026 went: a status approved, a check refused, then a turn's end.
    let seen = of(&record(&[
        asks("s", STATUS, json!({})),
        ran("s", STATUS, json!({})),
        asks("s", CHECK, json!({ "section": "all" })),
        json!({ "hook_event_name": "Stop", "session_id": "s" }),
    ]));
    assert_eq!((seen.asked, seen.ran), (2, 1), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1);
    let no = &seen.not_run[0];
    assert_eq!(no.tool, CHECK);
    assert_eq!(no.summary, r#"{"section":"all"}"#);
    assert_eq!((no.asked_again, no.ran_later), (0, 0));
    assert_eq!(no.next.as_deref(), Some("the turn ended"));
    assert!(!no.last_of_session);
}

#[test]
fn the_same_call_asked_for_again_or_run_later_in_the_session_is_counted_and_another_call_is_not() {
    let seen = of(&record(&[
        asks("s", "Bash", json!({ "command": "rm -rf data" })),
        // Asked again, the same thing, and not let again.
        asks("s", "Bash", json!({ "command": "rm -rf data" })),
        // Another command: not the same call.
        asks("s", "Bash", json!({ "command": "ls" })),
        ran("s", "Bash", json!({ "command": "ls" })),
        // And then the first one ran.
        asks("s", "Bash", json!({ "command": "rm -rf data" })),
        ran("s", "Bash", json!({ "command": "rm -rf data" })),
    ]));
    assert_eq!((seen.asked, seen.ran), (4, 2), "{seen:?}");
    assert_eq!(seen.not_run.len(), 2);
    let first = &seen.not_run[0];
    assert_eq!(first.summary, "rm -rf data");
    // Asked twice more, and ran once.
    assert_eq!((first.asked_again, first.ran_later), (2, 1), "{first:?}");
    assert_eq!(first.next.as_deref(), Some("asked for Bash: rm -rf data"));
    let second = &seen.not_run[1];
    assert_eq!((second.asked_again, second.ran_later), (1, 1), "{second:?}");
}

#[test]
fn another_session_s_run_does_not_answer_an_asking() {
    // The same call, the same fingerprint, run in another session without that session asking: it is not the answer
    // to this session's asking.
    let seen = of(&record(&[
        asks("one", CHECK, json!({})),
        ran("two", CHECK, json!({})),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 0), "{seen:?}");
    let no = &seen.not_run[0];
    // Nothing follows it in its own session: the prompt may still be open, and the other session's call is not
    // this one coming again.
    assert!(no.last_of_session, "{no:?}");
    assert_eq!((no.asked_again, no.ran_later), (0, 0));
}

/// A Bash command, as the hook is handed it.
fn bash(command: &str) -> Value {
    json!({ "command": command })
}

// Backlog 0800. Before it, a run with no asking of its own answered "the newest open asking for that tool", so a
// refusal dropped out of the report as soon as the tool ran anything it need not ask about.

#[test]
fn a_command_that_was_never_asked_about_does_not_answer_an_asking_nothing_answered() {
    // As tried by hand with the real hook on 10 December 2026: asked for `rm scrap.txt`, no run, then `ls`.
    let seen = of(&record(&[
        asks("s", "Bash", bash("rm scrap.txt")),
        ran("s", "Bash", bash("ls")),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 0), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1, "{seen:?}");
    let no = &seen.not_run[0];
    assert_eq!(no.summary, "rm scrap.txt");
    assert_eq!(no.next.as_deref(), Some("ran: ls"));
    assert!(
        no.other_next,
        "the next thing is the same tool given something else: {no:?}"
    );
    assert_eq!((no.asked_again, no.ran_later), (0, 0));
}

#[test]
fn an_interrupted_run_is_not_answered_by_a_later_command_that_needed_no_asking() {
    // As the owner's second session at the keyboard went, 10 December 2026: a test run allowed and stopped with
    // Escape (no hook after it), the same test asked for again to run in the background and run, then a `cat`.
    let slow = "python3 -m unittest test_slow.py";
    let background = json!({ "command": slow, "run_in_background": true });
    let seen = of(&record(&[
        asks("s", "Bash", bash(slow)),
        asks("s", "Bash", background.clone()),
        ran("s", "Bash", background),
        ran("s", "Bash", bash("cat tasks/output")),
    ]));
    assert_eq!((seen.asked, seen.ran), (2, 1), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1, "{seen:?}");
    assert_eq!(seen.not_run[0].summary, slow);
    assert_eq!(
        seen.not_run[0].at, "2026-11-22T03:57:00Z",
        "the first asking, not the second"
    );
    // What came next was another asking, not a run of the same tool.
    assert!(!seen.not_run[0].other_next, "{seen:?}");
}

#[test]
fn a_command_that_ends_while_a_prompt_is_open_does_not_answer_it_and_the_one_asked_about_still_does()
 {
    let seen = of(&record(&[
        asks("s", "Bash", bash("rm scrap.txt")),
        ran("s", "Bash", bash("ls")),
        ran("s", "Bash", bash("rm scrap.txt")),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 1), "{seen:?}");
    assert_eq!(seen.not_run, Vec::<NotRun>::new());
}

#[test]
fn each_run_answers_one_asking_for_the_same_thing_and_no_more() {
    let seen = of(&record(&[
        asks("s", "Bash", bash("make test")),
        asks("s", "Bash", bash("make test")),
        ran("s", "Bash", bash("make test")),
    ]));
    assert_eq!((seen.asked, seen.ran), (2, 1), "{seen:?}");
    // The newer asking is the one answered; the older is listed, with the same call asked for again and run.
    assert_eq!(seen.not_run.len(), 1);
    assert_eq!(seen.not_run[0].at, "2026-11-22T03:57:00Z");
    assert_eq!(
        (seen.not_run[0].asked_again, seen.not_run[0].ran_later),
        (1, 1)
    );
}

#[test]
fn two_askings_for_the_same_thing_are_each_answered_by_a_run_of_it() {
    let seen = of(&record(&[
        asks("s", "Bash", bash("make test")),
        asks("s", "Bash", bash("make test")),
        ran("s", "Bash", bash("make test")),
        ran("s", "Bash", bash("make test")),
    ]));
    assert_eq!((seen.asked, seen.ran), (2, 2), "{seen:?}");
    assert_eq!(seen.not_run, Vec::<NotRun>::new());
}

#[test]
fn another_tool_given_the_very_same_thing_does_not_answer_an_asking() {
    // Two tools that take nothing are given the same thing, so their fingerprints are the same.
    let seen = of(&record(&[
        asks("s", CHECK, json!({})),
        ran("s", STATUS, json!({})),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 0), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1, "{seen:?}");
    assert!(!seen.not_run[0].other_next, "{seen:?}");
}

#[test]
fn a_run_whose_input_was_changed_after_the_asking_is_listed_with_the_run_beside_it() {
    // The record cannot tell this from a no the tool went on from: the same tool, given something else, next. So
    // it is listed, never counted as run, and marked so that the report can say both readings.
    let seen = of(&record(&[
        asks(
            "s",
            "Write",
            json!({ "file_path": "/app/a.py", "content": "x" }),
        ),
        ran(
            "s",
            "Write",
            json!({ "file_path": "/app/a.py", "content": "x changed" }),
        ),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 0), "{seen:?}");
    assert_eq!(seen.not_run.len(), 1);
    assert!(seen.not_run[0].other_next, "{seen:?}");
    assert_eq!(seen.not_run[0].next.as_deref(), Some("wrote a.py"));
}

#[test]
fn another_tool_s_run_next_is_not_marked_as_the_same_tool_given_something_else() {
    let seen = of(&record(&[
        asks("s", "Bash", bash("rm scrap.txt")),
        ran(
            "s",
            "Write",
            json!({ "file_path": "/app/a.py", "content": "x" }),
        ),
        ran("s2", "Bash", bash("ls")),
    ]));
    assert_eq!((seen.asked, seen.ran), (1, 0), "{seen:?}");
    assert!(!seen.not_run[0].other_next, "{seen:?}");
}

#[test]
fn a_record_with_no_asking_shows_none_and_does_not_call_that_a_refusal() {
    let seen = of(&record(&[ran("s", "Bash", json!({ "command": "ls" }))]));
    assert_eq!((seen.asked, seen.ran), (0, 0));
    assert_eq!(seen.not_run, Vec::<NotRun>::new());
}

#[test]
fn a_key_in_what_a_tool_was_to_be_given_is_cut_from_the_asking() {
    // Built from pieces, so no key is written here whole.
    let key = format!("sk-ant-api03-{}", "A1b2C3d4E5f6G7h8".repeat(6));
    let bytes = record(&[asks(
        "s",
        "Bash",
        json!({ "command": format!("curl -H 'x-api-key: {key}' https://api.example") }),
    )]);
    let text = String::from_utf8(bytes).unwrap();
    assert!(
        text.contains("curl -H"),
        "the setup's command is there: {text}"
    );
    assert!(!text.contains(&key), "the key was written down");
}
