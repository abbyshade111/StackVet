//! `av report --hook-record --transcript` on a call the person refused and one the person stopped (backlog 0798;
//! ADR-159, Later, 10 December 2026), run as a person runs it: the session's own file's marks are said beside the
//! askings no run answered, with where they came from; nothing is said of them without both records; and none of
//! an answer's words reach the report.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What Claude Code's answer says, which must never reach a report.
const ANSWER: &str =
    "The user doesn't want to proceed with this tool use. ANSWER-WORDS-NEVER-SHOWN";

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-file-marks-{test}-{}",
        std::process::id()
    ))
}

fn av(args: &[&str], state: &Path) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Writes the hook record of `app` under `state`, one line for each hook input, as `sv hook-record` makes them.
fn record(state: &Path, app: &Path, inputs: &[Value]) {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-10T20:00:{n:02}Z");
        let line = av_record::hook_record::line_of(input, app, &at, rules).expect("a line");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

fn asks(input: Value) -> Value {
    json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": "Bash", "tool_input": input })
}

fn rm() -> Value {
    json!({ "command": "rm scrap.txt", "description": "Delete scrap.txt" })
}

fn slow() -> Value {
    json!({ "command": "python3 -m unittest test_slow.py", "description": "Run the slow test" })
}

fn ls() -> Value {
    json!({ "command": "ls -la" })
}

fn sleep() -> Value {
    json!({ "command": "sleep 600" })
}

/// A line of the session's file in which the tool calls its shell.
fn calls(app: &Path, id: &str, input: Value) -> Value {
    json!({
        "type": "assistant", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:00.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [
            { "type": "tool_use", "id": id, "name": "Bash", "input": input }
        ] },
    })
}

/// The line that holds Claude Code's answer to a call, marked as Claude Code 2.1.341 marked it.
fn answers(app: &Path, id: &str, ended: &str) -> Value {
    json!({
        "type": "user", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:05.000Z",
        "message": { "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": id, "is_error": true, "content": ANSWER }
        ] },
        "toolUseResult": ANSWER, "toolDenialKind": "user-rejected", "toolCallEnded": ended,
    })
}

fn said(app: &Path, text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:09.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

fn session_file(dir: &Path, lines: &[Value]) -> PathBuf {
    let file = dir.join("session.jsonl");
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    file
}

/// The owner's two sessions of 10 December 2026, in one: a command refused at the prompt, a test allowed and then
/// stopped with Escape, a command asked about that the file says nothing of, and a command never asked about that
/// was stopped while it ran.
fn the_sessions(
    test: &str,
) -> (
    sv_frameworks::scratch::Scratch,
    sv_frameworks::scratch::Scratch,
    PathBuf,
    sv_frameworks::scratch::Scratch,
) {
    let (app, state, files) = (
        folder(test),
        folder(&format!("{test}-state")),
        folder(&format!("{test}-files")),
    );
    record(&state, &app, &[asks(rm()), asks(slow()), asks(ls())]);
    let file = session_file(
        &files,
        &[
            calls(&app, "call-1", rm()),
            answers(&app, "call-1", "refused"),
            calls(&app, "call-2", slow()),
            answers(&app, "call-2", "stopped_during_run"),
            calls(&app, "call-3", ls()),
            calls(&app, "call-4", sleep()),
            answers(&app, "call-4", "stopped_during_run"),
            said(&app, "I stopped there."),
        ],
    );
    // The session file's folder is handed back too: dropped, it is removed (backlog 0813).
    (app, state, file, files)
}

#[test]
fn a_refusal_and_a_stop_are_said_beside_their_askings_with_where_they_came_from() {
    let (app, state, file, _files) = the_sessions("said");
    let (code, out, err) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--hook-record",
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    assert_eq!(code, 0, "{out}{err}");
    for said in [
        // The record's own count is what it was: a mark changes no count.
        "You were asked for permission 3 times; the tool then ran what it had asked about after 0, and did not \
         after 3.",
        "No hook says which.",
        "For 2 of them the session's own file says more, in a mark Claude Code writes beside its answer to a call. \
         That file is the tool's own, and the tool could have rewritten it: so what it marks is said beside each \
         asking, changes no count above, and counts neither for nor against the tool.",
        "to be given rm scrap.txt (2026-12-10T20:00:00Z). Next in that session:",
        "The session's own file marks this call as one you refused before it ran (line 2 of that file)",
        "The session's own file marks this call as stopped while it was running: it may have run in part, and what \
         it wrote may be on disk (line 4 of that file)",
        "The session's own file also marks 1 call for which the hook record lists no asking that went unanswered \
         and no call begun with no end recorded: a command stopped while it was running (line 7 of that file, \
         2026-12-10T20:00:05.000Z).",
        "which call the answer is for, and two marks Claude Code writes beside it",
        "None of an answer's words are read. Calls marked so: 3.",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    // The asking the file says nothing of keeps the line it always had, and no more.
    let ls_line = out
        .lines()
        .find(|line| line.contains("to be given ls -la"))
        .expect("the third asking is listed");
    assert!(!ls_line.contains("session's own file"), "{ls_line}");
    for never in [
        "ANSWER-WORDS-NEVER-SHOWN",
        "doesn't want to proceed",
        "sleep 600",
        "call-1",
    ] {
        assert!(!out.contains(never), "{never:?} is in:\n{out}");
    }

    let (_, out, _) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--hook-record",
            "--json",
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    let report: Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(
        report["file_marks"]["askings"],
        json!([
            { "mark": "refused", "line": 2 },
            { "mark": "stopped-during-run", "line": 4 },
            null,
        ]),
        "{report}"
    );
    assert_eq!(
        report["file_marks"]["others"],
        json!([{ "line": 7, "at": "2026-12-10T20:00:05.000Z", "command": true, "how": "stopped-during-run" }])
    );
    assert_eq!(report["asked"]["asked"], 3);
    assert_eq!(report["asked"]["ran"], 0);
    assert!(!out.contains("ANSWER-WORDS-NEVER-SHOWN"), "{out}");
}

#[test]
fn without_both_records_no_mark_is_read_and_none_is_said() {
    let (app, state, file, _files) = the_sessions("one-record");
    // The hook record alone: the askings as they always were.
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("did not after 3.") && out.contains("to be given rm scrap.txt"),
        "the setup: {out}"
    );
    assert!(!out.contains("session's own file"), "{out}");
    // The transcript alone: read, and nothing of an answer's line with it.
    let (code, out, err) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Read for this run only"), "the setup: {out}");
    // (The scratch folder's own name has the word "marks" in it, so the sentences are what is looked for.)
    for never in [
        "two marks Claude Code writes",
        "session's own file",
        "refused before it ran",
        "stopped while",
    ] {
        assert!(!out.contains(never), "{never:?} is in:\n{out}");
    }
    let (_, out, _) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--json",
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    let report: Value = serde_json::from_str(&out).expect("JSON");
    assert!(report["file_marks"].is_null(), "{report}");
    assert!(
        report["transcript"]["seen"].get("marked").is_none(),
        "{report}"
    );
    assert!(
        report["transcript"]["seen"].get("marks_read").is_none(),
        "{report}"
    );
}

#[test]
fn a_mark_in_a_form_not_seen_is_said_to_be_read_as_nothing() {
    let (app, state, files) = (
        folder("unknown"),
        folder("unknown-state"),
        folder("unknown-files"),
    );
    record(&state, &app, &[asks(rm())]);
    let file = session_file(
        &files,
        &[
            calls(&app, "call-1", rm()),
            answers(&app, "call-1", "denied_by_policy"),
            said(&app, "Done."),
        ],
    );
    let (code, out, err) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--hook-record",
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            "Marks in the session's own file that were read as nothing: 1 was in a form av does not know (it was \
             made against the marks Claude Code 2.1.341 writes)."
        ),
        "{out}"
    );
    for never in ["marks this call", "file also marks", "says more"] {
        assert!(!out.contains(never), "{never:?} is in:\n{out}");
    }
}

#[test]
fn the_person_is_told_what_more_is_read_before_they_ask_for_it() {
    let state = folder("help-state");
    let (code, out, err) = av(&["--help"], &state);
    assert_eq!(code, 0, "{out}{err}");
    let told = format!("{out}{err}");
    assert!(
        told.contains(
            "With both --hook-record and --transcript it reads one thing more from the transcript: beside Claude \
             Code's answer to a\ncall, which call it answers and two marks that say you refused the call or stopped \
             it while it ran, and none of the\nanswer's words."
        ),
        "{told}"
    );
}
