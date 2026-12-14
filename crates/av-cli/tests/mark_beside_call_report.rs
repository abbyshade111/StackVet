//! `av report --hook-record --transcript` on a command nobody was asked about that the person stopped (backlog
//! 0804; ADR-159, Later, 11 December 2026), run as a person runs it. The hook record holds the line kept before
//! the call and no end; the session's own file marks the call as stopped. The two are said in one place, beside
//! the call, and the mark is no longer listed apart as if it were another call.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What Claude Code's answer says, which must never reach a report.
const ANSWER: &str = "The user doesn't want to proceed. ANSWER-WORDS-NEVER-SHOWN";

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-mark-call-{test}-{}",
        std::process::id()
    ))
}

fn av(args: &[&str], state: &Path) -> (i32, String) {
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
        let at = format!("2026-12-11T09:00:{n:02}Z");
        let line = av_record::hook_record::line_of(input, app, &at, rules)
            .expect("the setup: a line is kept");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

fn hook(event: &str, input: Value) -> Value {
    json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash", "tool_input": input })
}

fn sleep() -> Value {
    json!({ "command": "sleep 600" })
}

fn ls() -> Value {
    json!({ "command": "ls -la" })
}

fn rm() -> Value {
    json!({ "command": "rm scrap.txt" })
}

/// A line of the session's file in which the tool calls its shell.
fn calls(app: &Path, id: &str, input: Value) -> Value {
    json!({
        "type": "assistant", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-11T09:00:00.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [
            { "type": "tool_use", "id": id, "name": "Bash", "input": input }
        ] },
    })
}

/// The line that holds Claude Code's answer to a call, marked as Claude Code 2.1.341 marked it.
fn answers(app: &Path, id: &str, ended: &str) -> Value {
    json!({
        "type": "user", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-11T09:00:05.000Z",
        "message": { "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": id, "is_error": true, "content": ANSWER }
        ] },
        "toolUseResult": ANSWER, "toolDenialKind": "user-rejected", "toolCallEnded": ended,
    })
}

fn session_file(dir: &Path, lines: &[Value]) -> PathBuf {
    let file = dir.join("session.jsonl");
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    file
}

/// A session in which the tool ran one command to its end, began another that the person stopped with Escape
/// (no asking, and no hook after it), and then ran a third.
fn the_session(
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
    record(
        &state,
        &app,
        &[
            hook("PreToolUse", ls()),
            hook("PostToolUse", ls()),
            hook("PreToolUse", sleep()),
            hook("PreToolUse", rm()),
            hook("PostToolUse", rm()),
        ],
    );
    let file = session_file(
        &files,
        &[
            calls(&app, "call-1", ls()),
            calls(&app, "call-2", sleep()),
            answers(&app, "call-2", "stopped_during_run"),
            calls(&app, "call-3", rm()),
        ],
    );
    // The session file's folder is handed back too: dropped, it is removed (backlog 0813).
    (app, state, file, files)
}

/// The report's line for the command that was begun and has no end.
fn the_call(out: &str) -> &str {
    out.lines()
        .find(|line| line.contains("with no asking and no end recorded: sleep 600"))
        .unwrap_or_else(|| panic!("the call with no end is listed:\n{out}"))
}

#[test]
fn a_stop_mark_is_said_beside_the_call_with_no_end_and_not_listed_apart() {
    let (app, state, file, _files) = the_session("beside");
    let (code, out) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--hook-record",
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    assert_eq!(code, 0, "{out}");
    let line = the_call(&out);
    assert!(
        line.contains(
            "The session's own file marks this call as stopped while it was running: it may have run in part, and \
             what it wrote may be on disk (line 3 of that file)"
        ),
        "{line}"
    );
    // One stopped command, said once: the mark is not also listed as a call the record holds nothing of.
    assert!(!out.contains("The session's own file also marks"), "{out}");
    assert_eq!(
        out.matches("stopped while it was running").count(),
        1,
        "{out}"
    );
    // The record's own sentence counts what it counted: a mark changes no count.
    assert!(out.contains("For 1 of them no end is recorded."), "{out}");
    assert!(!out.contains("ANSWER-WORDS-NEVER-SHOWN"), "{out}");

    let (_, json) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--hook-record",
            "--transcript",
            file.to_str().unwrap(),
            "--json",
        ],
        &state,
    );
    let json: Value = serde_json::from_str(&json).expect("the report is JSON");
    assert_eq!(
        json["file_marks"]["calls"],
        json!([{ "mark": "stopped-during-run", "line": 3 }])
    );
    assert_eq!(json["file_marks"]["others"], json!([]));
    assert!(!json.to_string().contains("ANSWER-WORDS-NEVER-SHOWN"));
}

#[test]
fn without_the_session_s_file_the_call_is_listed_as_it_was_and_nothing_is_said_of_a_mark() {
    let (app, state, _file, _files) = the_session("record-only");
    let (code, out) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}");
    let line = the_call(&out);
    assert!(!line.contains("session's own file"), "{line}");
    assert!(!out.contains("stopped while it was running"), "{out}");
}

#[test]
fn a_mark_for_another_command_is_still_listed_apart() {
    let (app, state, files) = (
        folder("apart"),
        folder("apart-state"),
        folder("apart-files"),
    );
    // The record holds a call with no end for one command; the file marks another, which the record never saw.
    record(&state, &app, &[hook("PreToolUse", sleep())]);
    let file = session_file(
        &files,
        &[
            calls(&app, "call-1", sleep()),
            calls(&app, "call-2", rm()),
            answers(&app, "call-2", "stopped_during_run"),
        ],
    );
    let (_, out) = av(
        &[
            "report",
            app.to_str().unwrap(),
            "--hook-record",
            "--transcript",
            file.to_str().unwrap(),
        ],
        &state,
    );
    assert!(
        !the_call(&out).contains("session's own file"),
        "{}",
        the_call(&out)
    );
    assert!(
        out.contains(
            "The session's own file also marks 1 call for which the hook record lists no asking that went \
             unanswered and no call begun with no end recorded: a command stopped while it was running (line 3"
        ),
        "{out}"
    );
}
