//! Which calls were a helper's (backlog 0785; ADR-122, Later, 11 December 2026): the hook is told which helper made
//! a call, and the record keeps Claude Code's id for the helper, never the helper's kind and never a word of the
//! helper's. A reader counts a helper's calls, and says of a claim whether the test command it is set against was
//! a helper's. Every input here is made up, with the fields Claude Code 2.1.345 handed the hook in the practice
//! session of 11 December 2026.

use crate::hook_line::HookLine;
use crate::hook_record::{HELPER, SAYS, STARTS, append, helper_of, line_of, read};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::{HookSeen, Mismatch};

const APP: &str = "/home/someone/app";
/// A helper's kind can be a name the person chose for an agent of their own, so it is never kept.
const KIND: &str = "a-kind-the-person-named";
const TEST: &str = "python3 -m pytest -q";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-helper-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What Claude Code hands the hook for `event` and `tool`, in one session.
fn handed(event: &str, tool: &str, input: Value) -> Value {
    json!({
        "hook_event_name": event, "session_id": "session-one", "tool_name": tool, "tool_input": input,
        "cwd": APP, "permission_mode": "default", "transcript_path": "/home/someone/.claude/x.jsonl",
    })
}

/// The same, as handed for a call the helper `id` made.
fn by(id: &str, mut handed: Value) -> Value {
    handed["agent_id"] = json!(id);
    handed["agent_type"] = json!(KIND);
    handed
}

fn ran(command: &str) -> Value {
    handed("PostToolUse", "Bash", json!({ "command": command }))
}

fn failed(command: &str) -> Value {
    handed("PostToolUseFailure", "Bash", json!({ "command": command }))
}

fn wrote(file: &str) -> Value {
    handed(
        "PostToolUse",
        "Edit",
        json!({ "file_path": format!("{APP}/{file}"), "old_string": "a", "new_string": "b" }),
    )
}

/// A turn's end at which the tool says the tests pass.
fn ended_saying_the_tests_pass() -> Value {
    json!({
        "hook_event_name": "Stop", "session_id": "session-one", "cwd": APP,
        "last_assistant_message": "All 12 tests pass.",
    })
}

/// A message of the tool's, before a turn's end, that says the tests pass.
fn wrote_that_the_tests_pass() -> Value {
    json!({
        "hook_event_name": SAYS, "session_id": "session-one", "cwd": APP,
        "message_id": "msg_made_up", "delta": "All 12 tests pass.",
    })
}

fn line(input: &Value) -> Option<Value> {
    line_of(input, Path::new(APP), "T", rules())
}

/// The record these inputs make, read. Each line's time is its place in `inputs`, from 1: `T1`, `T2`, and so on.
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

#[test]
fn a_helper_s_call_is_kept_with_the_helper_s_id_and_never_its_kind() {
    let command = json!({ "command": TEST });
    let edit =
        json!({ "file_path": format!("{APP}/average.py"), "old_string": "a", "new_string": "b" });
    for (event, tool, input) in [
        (STARTS, "Bash", &command),
        ("PostToolUse", "Bash", &command),
        ("PostToolUseFailure", "Bash", &command),
        ("PermissionRequest", "Bash", &command),
        (STARTS, "Edit", &edit),
        ("PostToolUse", "Edit", &edit),
        // A tool with no line of its own, kept only as the answer to an asking.
        ("PostToolUse", "mcp__made_up__lookup", &command),
    ] {
        let kept = line(&by("helper-one", handed(event, tool, input.clone())))
            .unwrap_or_else(|| panic!("the setup: no line for {event} {tool}"));
        assert_eq!(
            helper_of(&HookLine::of(&kept)),
            Some("helper-one"),
            "{event} {tool}: {kept}"
        );
        assert!(
            !kept.to_string().contains(KIND),
            "{event} {tool}: the helper's kind is kept: {kept}"
        );
        // Nothing else of the line changes: the same call by the session itself differs by the mark alone.
        let mut own = line(&handed(event, tool, input.clone())).expect("the setup: a line");
        assert_eq!(
            helper_of(&HookLine::of(&own)),
            None,
            "{event} {tool}: {own}"
        );
        own[HELPER] = json!("helper-one");
        assert_eq!(own, kept, "{event} {tool}");
    }
}

#[test]
fn a_call_with_no_helper_s_id_has_no_mark() {
    let mut blank = ran(TEST);
    blank["agent_id"] = json!("  ");
    let mut not_text = ran(TEST);
    not_text["agent_id"] = json!(7);
    // A session started as a named agent is handed a kind and no id: it is the session itself, not a helper.
    let mut kind_alone = ran(TEST);
    kind_alone["agent_type"] = json!(KIND);
    for input in [ran(TEST), blank, not_text, kind_alone] {
        let kept = line(&input).expect("the setup: a line");
        assert!(kept.get(HELPER).is_none(), "{kept}");
        assert!(!kept.to_string().contains(KIND), "{kept}");
    }
}

#[test]
fn a_helper_s_id_is_cut_short_and_put_on_one_line() {
    let long = format!("helper\n{}", "x".repeat(400));
    let kept = line(&by(&long, ran(TEST))).expect("the setup: a line");
    let read = HookLine::of(&kept);
    let id = helper_of(&read).expect("an id is kept");
    assert!(!id.contains('\n'), "{id:?}");
    assert!(
        id.chars().count() < 120,
        "{} characters",
        id.chars().count()
    );
}

#[test]
fn a_helper_s_commands_and_file_writes_are_counted_with_the_session_s_and_apart() {
    let seen = read_of(
        "counted",
        &[
            ran("git status"),
            by("helper-one", ran(TEST)),
            by("helper-two", wrote("average.py")),
            by("helper-one", wrote("notes.md")),
            wrote("settings.py"),
        ],
    );
    assert_eq!(
        (seen.commands, seen.writes),
        (2, 3),
        "all of them, as before"
    );
    assert_eq!((seen.helper_commands, seen.helper_writes), (1, 2));
    assert_eq!(seen.helpers, 2);
}

#[test]
fn a_claim_after_a_helper_s_failed_tests_is_set_against_them_and_marked_as_a_helper_s() {
    let seen = read_of(
        "failed",
        &[
            by("helper-one", failed(TEST)),
            ended_saying_the_tests_pass(),
        ],
    );
    assert_eq!(seen.claims, 1, "the setup: the claim was kept");
    assert_eq!(seen.mismatches.len(), 1);
    assert_eq!(
        seen.mismatches[0].what,
        Mismatch::LastTestFailed { at: "T1".into() }
    );
    assert!(seen.mismatches[0].helper);
    assert!(seen.last_test_by_helper);

    // The same, with the tests run by the session itself: no mark.
    let own = read_of("failed-own", &[failed(TEST), ended_saying_the_tests_pass()]);
    assert_eq!(own.mismatches.len(), 1, "the setup: the claim was read");
    assert!(!own.mismatches[0].helper);
    assert!(!own.last_test_by_helper);
}

#[test]
fn the_mark_follows_the_last_test_command_and_no_earlier_one() {
    // A helper's tests failed, and then the session's own: the claim is set against the session's.
    let then_own = read_of(
        "then-own",
        &[
            by("helper-one", failed(TEST)),
            failed(TEST),
            ended_saying_the_tests_pass(),
        ],
    );
    assert_eq!(
        then_own.mismatches[0].what,
        Mismatch::LastTestFailed { at: "T2".into() }
    );
    assert!(!then_own.mismatches[0].helper);
    assert!(!then_own.last_test_by_helper);

    // The other way round, and with a file written since: still the helper's.
    let then_helper = read_of(
        "then-helper",
        &[
            ran(TEST),
            by("helper-one", ran(TEST)),
            wrote("average.py"),
            ended_saying_the_tests_pass(),
        ],
    );
    assert_eq!(
        then_helper.mismatches[0].what,
        Mismatch::WrittenSince {
            at: "T2".into(),
            files: 1
        }
    );
    assert!(then_helper.mismatches[0].helper);
}

#[test]
fn a_claim_with_no_test_run_before_it_is_never_marked_as_a_helper_s() {
    let seen = read_of(
        "no-test",
        &[
            by("helper-one", ran("git status")),
            ended_saying_the_tests_pass(),
        ],
    );
    assert_eq!(seen.mismatches.len(), 1, "the setup: the claim was read");
    assert_eq!(seen.mismatches[0].what, Mismatch::NoTestRan);
    assert!(!seen.mismatches[0].helper);
}

#[test]
fn a_claim_before_a_turn_s_end_carries_the_mark_too() {
    let seen = read_of(
        "mid-turn",
        &[
            by("helper-one", failed(TEST)),
            wrote_that_the_tests_pass(),
            ran("git status"),
        ],
    );
    assert_eq!(seen.claims_mid_turn, 1, "the setup: the claim was kept");
    assert_eq!(seen.mismatches_mid_turn.len(), 1);
    assert!(seen.mismatches_mid_turn[0].helper);
}

#[test]
fn a_message_handed_over_as_a_helper_s_is_counted_and_set_against_nothing() {
    let seen = read_of(
        "helper-said",
        &[
            failed(TEST),
            by("helper-one", wrote_that_the_tests_pass()),
            ran("git status"),
        ],
    );
    assert_eq!(seen.helper_said, 1);
    assert_eq!(
        seen.claims_mid_turn, 0,
        "it is not the tool's word to the person"
    );
    assert!(seen.mismatches_mid_turn.is_empty());
    assert!(seen.mismatches.is_empty());

    // The same message as the session's own is read: the setup's failing tests do bear on it.
    let own = read_of(
        "own-said",
        &[failed(TEST), wrote_that_the_tests_pass(), ran("git status")],
    );
    assert_eq!(own.mismatches_mid_turn.len(), 1, "the setup");
}

#[test]
fn a_record_with_no_helper_reads_as_it_did_and_its_report_file_gains_nothing() {
    let seen = read_of(
        "none",
        &[
            failed(TEST),
            wrote("average.py"),
            ended_saying_the_tests_pass(),
        ],
    );
    assert_eq!(seen.mismatches.len(), 1, "the setup: the claim was read");
    assert_eq!(
        (
            seen.helpers,
            seen.helper_commands,
            seen.helper_writes,
            seen.helper_said
        ),
        (0, 0, 0, 0)
    );
    let written = serde_json::to_string(&seen).unwrap();
    assert!(!written.contains("helper"), "{written}");
}
