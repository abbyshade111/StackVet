//! The marks Claude Code writes beside its answer to a call (backlog 0798; ADR-159, Later, 10 December 2026): that
//! a call refused or stopped is noted with the fingerprint the hook record keeps for it, that only the exact values
//! seen count, that nothing of an answer's words is read or kept, and that a read without marks notes none. Every
//! file here is made up, in the form Claude Code 2.1.341 wrote in the owner's sessions of 10 December 2026.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";
/// What Claude Code's answer says, which no reader here may keep.
const ANSWER: &str = "The user doesn't want to proceed with this tool use. ANSWER-WORDS-NEVER-KEPT";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

/// A line in which the tool calls `name`, given `input`, under the file's name `id` for the call.
fn calls(id: &str, name: &str, input: Value) -> Value {
    json!({
        "type": "assistant", "cwd": APP, "sessionId": "session-one", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:00.000Z", "version": MARKS_SEEN_IN,
        "message": { "role": "assistant", "content": [
            { "type": "tool_use", "id": id, "name": name, "input": input }
        ] },
    })
}

/// The line that holds Claude Code's answer to the call `id`, with these two marks beside it (null for none).
fn answers(id: &str, ended: Value, kind: Value) -> Value {
    let mut line = json!({
        "type": "user", "cwd": APP, "sessionId": "session-one", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:05.000Z",
        "message": { "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": id, "is_error": true, "content": ANSWER }
        ] },
        "toolUseResult": ANSWER,
    });
    if !ended.is_null() {
        line["toolCallEnded"] = ended;
    }
    if !kind.is_null() {
        line["toolDenialKind"] = kind;
    }
    line
}

fn refused(id: &str) -> Value {
    answers(id, json!("refused"), json!("user-rejected"))
}

fn stopped(id: &str) -> Value {
    answers(id, json!("stopped_during_run"), json!("user-rejected"))
}

fn said(text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": APP, "sessionId": "session-one", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:09.000Z", "version": MARKS_SEEN_IN,
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

fn file_of(name: &str, lines: &[Value]) -> (sv_frameworks::scratch::Scratch, PathBuf) {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-marks-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("session.jsonl");
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    (dir, file)
}

/// The file read with its marks, as a run that reads the hook record too reads it.
fn marks_of(name: &str, lines: &[Value]) -> Seen {
    let (dir, file) = file_of(name, lines);
    let seen = read_with_marks(&file, Path::new(APP), rules());
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none(), "the setup: {:?}", seen.not_read);
    assert!(seen.marks_read, "the setup");
    seen
}

fn rm() -> Value {
    json!({ "command": "rm scrap.txt", "description": "Delete scrap.txt" })
}

fn slow() -> Value {
    json!({ "command": "python3 -m unittest test_slow.py" })
}

#[test]
fn a_refusal_and_a_stop_are_noted_with_the_fingerprint_the_hook_keeps_for_the_call() {
    let seen = marks_of(
        "noted",
        &[
            calls("call-1", "Bash", rm()),
            refused("call-1"),
            calls("call-2", "Bash", slow()),
            stopped("call-2"),
            said("Stopped."),
        ],
    );
    // The fingerprint is the one the hook writes for the same call, so the two can be set side by side.
    let hook_line = crate::hook_record::line_of(
        &json!({ "hook_event_name": "PermissionRequest", "session_id": "session-one", "tool_name": "Bash",
                 "tool_input": rm() }),
        Path::new(APP),
        "T",
        rules(),
    )
    .expect("the hook writes a line for an asking");
    let print = hook_line["print"]
        .as_str()
        .expect("the setup: a fingerprint");
    assert_eq!(print.len(), 64, "the setup");
    assert_eq!(
        seen.marked,
        [
            Marked {
                line: 2,
                at: "2026-12-10T20:00:05.000Z".to_owned(),
                session: "session-one".to_owned(),
                print: print.to_owned(),
                command: true,
                how: Ended::Refused,
                helper: None,
            },
            Marked {
                line: 4,
                at: "2026-12-10T20:00:05.000Z".to_owned(),
                session: "session-one".to_owned(),
                print: crate::plain::sha256(slow().to_string().as_bytes()),
                command: true,
                how: Ended::StoppedDuringRun,
                helper: None,
            },
        ]
    );
    assert_eq!(
        (
            seen.marks_not_known,
            seen.marks_elsewhere,
            seen.marks_not_kept
        ),
        (0, 0, 0)
    );
    // The lines that hold answers are still not turns, and still not the tool's own.
    assert_eq!(seen.messages, 1);
}

#[test]
fn a_call_to_the_editor_is_marked_as_one_and_not_as_a_command() {
    let write = json!({ "file_path": "/work/app/notes.md", "content": "x" });
    let seen = marks_of(
        "editor",
        &[calls("call-1", "Write", write), refused("call-1")],
    );
    assert_eq!(seen.marked.len(), 1);
    assert!(!seen.marked[0].command);
    assert_eq!(seen.marked[0].how, Ended::Refused);
}

#[test]
fn a_read_that_was_not_asked_for_marks_notes_none_and_writes_out_what_it_always_did() {
    let lines = [
        calls("call-1", "Bash", rm()),
        refused("call-1"),
        said("Done."),
    ];
    // The setup: the same file, read with marks, has one.
    assert_eq!(marks_of("asked-for", &lines).marked.len(), 1);
    let (dir, file) = file_of("not-asked-for", &lines);
    let seen = read(&file, Path::new(APP), rules());
    std::fs::remove_dir_all(&dir).ok();
    assert!(!seen.marks_read);
    assert!(seen.marked.is_empty());
    assert_eq!(
        (
            seen.marks_not_known,
            seen.marks_elsewhere,
            seen.marks_not_kept
        ),
        (0, 0, 0)
    );
    let written = serde_json::to_value(&seen).unwrap();
    for key in [
        "marks_read",
        "marked",
        "marks_not_known",
        "marks_elsewhere",
        "marks_not_kept",
    ] {
        assert!(written.get(key).is_none(), "{key} is in {written}");
    }
}

#[test]
fn an_answer_with_no_mark_is_nothing_whatever_its_words_say() {
    // Claude Code's own sentence, and that the answer is an error, are not what is matched.
    let seen = marks_of(
        "no-mark",
        &[
            calls("call-1", "Bash", rm()),
            answers("call-1", Value::Null, Value::Null),
            said("Done."),
        ],
    );
    assert!(seen.marked.is_empty());
    assert_eq!(
        (
            seen.marks_not_known,
            seen.marks_elsewhere,
            seen.marks_not_kept
        ),
        (0, 0, 0)
    );
}

#[test]
fn only_the_exact_values_seen_count_and_any_other_is_counted_and_read_as_nothing() {
    for (ended, kind) in [
        (json!("refused"), json!("hook-denied")),
        (json!("refused"), Value::Null),
        (json!("refused"), json!(true)),
        (json!("Refused"), json!("user-rejected")),
        (json!("refused "), json!("user-rejected")),
        (json!("completed"), json!("user-rejected")),
        (json!("stopped"), json!("user-rejected")),
        (json!("stopped_during_run"), json!("classifier")),
        (json!(true), json!("user-rejected")),
        (json!(["refused"]), json!("user-rejected")),
        (Value::Null, json!("user-rejected")),
    ] {
        let seen = marks_of(
            "exact",
            &[
                calls("call-1", "Bash", rm()),
                answers("call-1", ended.clone(), kind.clone()),
            ],
        );
        assert!(seen.marked.is_empty(), "{ended} {kind}: {:?}", seen.marked);
        assert_eq!(seen.marks_not_known, 1, "{ended} {kind}");
    }
}

#[test]
fn a_marked_line_that_does_not_hold_exactly_one_answer_is_not_known() {
    let two = {
        let mut line = refused("call-1");
        line["message"]["content"] = json!([
            { "type": "tool_result", "tool_use_id": "call-1", "content": ANSWER },
            { "type": "tool_result", "tool_use_id": "call-2", "content": ANSWER },
        ]);
        line
    };
    let with_words = {
        let mut line = refused("call-1");
        line["message"]["content"] = json!([
            { "type": "tool_result", "tool_use_id": "call-1", "content": ANSWER },
            { "type": "text", "text": "and more" },
        ]);
        line
    };
    let words_only = {
        let mut line = refused("call-1");
        line["message"]["content"] = json!("call-1");
        line
    };
    let no_name = {
        let mut line = refused("call-1");
        line["message"]["content"] = json!([{ "type": "tool_result", "content": ANSWER }]);
        line
    };
    let not_an_answer = {
        let mut line = refused("call-1");
        line["message"]["content"] = json!([{ "type": "text", "tool_use_id": "call-1" }]);
        line
    };
    for (what, line) in [
        ("two answers", two),
        ("an answer and words", with_words),
        ("words alone", words_only),
        ("no call named", no_name),
        ("not an answer", not_an_answer),
    ] {
        let seen = marks_of(
            "one-answer",
            &[
                calls("call-1", "Bash", rm()),
                calls("call-2", "Bash", slow()),
                line,
            ],
        );
        assert!(seen.marked.is_empty(), "{what}: {:?}", seen.marked);
        assert_eq!(seen.marks_not_known, 1, "{what}");
    }
}

#[test]
fn a_mark_on_an_answer_to_a_call_with_no_fingerprint_is_counted_apart() {
    let other_session = {
        let mut line = refused("call-1");
        line["sessionId"] = json!("session-two");
        line
    };
    for (what, lines) in [
        (
            "another tool",
            vec![
                calls("call-1", "mcp__files__delete", json!({ "id": 1 })),
                refused("call-1"),
            ],
        ),
        (
            "a call the file does not show",
            vec![calls("call-1", "Bash", rm()), refused("call-9")],
        ),
        (
            "an answer before its call",
            vec![refused("call-1"), calls("call-1", "Bash", rm())],
        ),
        (
            "another session's call",
            vec![calls("call-1", "Bash", rm()), other_session],
        ),
    ] {
        let seen = marks_of("elsewhere", &lines);
        assert!(seen.marked.is_empty(), "{what}: {:?}", seen.marked);
        assert_eq!(
            (seen.marks_elsewhere, seen.marks_not_known),
            (1, 0),
            "{what}"
        );
    }
}

#[test]
fn a_helper_s_line_and_a_line_about_another_folder_are_passed_over_whole() {
    let helper = {
        let mut line = refused("call-1");
        line["isSidechain"] = json!(true);
        line
    };
    let elsewhere = {
        let mut line = refused("call-1");
        line["cwd"] = json!("/work/other");
        line
    };
    let nowhere = {
        let mut line = refused("call-1");
        line.as_object_mut().unwrap().remove("cwd");
        line
    };
    for line in [helper, elsewhere, nowhere] {
        let seen = marks_of("passed-over", &[calls("call-1", "Bash", rm()), line]);
        assert!(seen.marked.is_empty(), "{:?}", seen.marked);
        assert_eq!(
            (
                seen.marks_not_known,
                seen.marks_elsewhere,
                seen.marks_not_kept
            ),
            (0, 0, 0)
        );
    }
}

#[test]
fn one_call_is_marked_once_and_a_name_met_twice_ties_nothing() {
    let twice = marks_of(
        "twice",
        &[
            calls("call-1", "Bash", rm()),
            refused("call-1"),
            stopped("call-1"),
        ],
    );
    assert_eq!(twice.marked.len(), 1);
    assert_eq!(twice.marked[0].how, Ended::Refused);
    assert_eq!(twice.marks_not_known, 1);

    // Two calls under one name: the file cannot say which the answer is for.
    let same_name = marks_of(
        "same-name",
        &[
            calls("call-1", "Bash", rm()),
            calls("call-1", "Bash", slow()),
            refused("call-1"),
        ],
    );
    assert!(same_name.marked.is_empty(), "{:?}", same_name.marked);
    assert_eq!(same_name.marks_not_known, 1);
}

#[test]
fn nothing_of_an_answer_or_of_what_a_call_was_given_is_kept() {
    let seen = marks_of(
        "kept",
        &[
            calls("call-1", "Bash", rm()),
            refused("call-1"),
            said("Done."),
        ],
    );
    assert_eq!(seen.marked.len(), 1, "the setup");
    let all = format!(
        "{:?} {:?} {}",
        seen.marked,
        seen.steps,
        serde_json::to_string(&seen).unwrap()
    );
    for never in [
        "ANSWER-WORDS-NEVER-KEPT",
        "doesn't want",
        "scrap.txt",
        "call-1",
    ] {
        assert!(!all.contains(never), "{never} is in {all}");
    }
    // What is written out of a mark: where, when, what kind of call, and how it ended. Not the fingerprint.
    assert_eq!(
        serde_json::to_value(&seen.marked[0]).unwrap(),
        json!({ "line": 2, "at": "2026-12-10T20:00:05.000Z", "command": true, "how": "refused" })
    );
    assert_eq!(
        serde_json::to_value(Ended::StoppedDuringRun).unwrap(),
        json!("stopped-during-run")
    );
}

#[test]
fn marks_past_the_most_kept_are_counted() {
    let mut lines = Vec::new();
    for n in 0..MAX_MARKED + 3 {
        let id = format!("call-{n}");
        lines.push(calls(&id, "Bash", json!({ "command": format!("rm {n}") })));
        lines.push(refused(&id));
    }
    let seen = marks_of("most", &lines);
    assert_eq!(seen.marked.len(), MAX_MARKED);
    assert_eq!(seen.marks_not_kept, 3);
}
