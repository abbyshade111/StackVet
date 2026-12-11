//! `av report --hook-record`, run as a person runs it, on a record that holds the lines the hook keeps before a call
//! (backlog 0799; ADR-122, Later, 10 December 2026): a command nobody was asked about, with no end recorded, is
//! listed with every reading the record cannot rule out and never said to have been stopped; one the person was
//! asked about is listed once, with the askings; and a record from an older hook is said to hold no such line.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-before-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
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
fn record(state: &Path, app: &Path, inputs: &[serde_json::Value]) {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T05:00:{:02}Z", n + 1);
        let line = av_record::hook_record::line_of(input, app, &at, rules).expect("a line");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

fn handed(event: &str, command: &str) -> serde_json::Value {
    serde_json::json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": command } })
}

fn the_turn_ends() -> serde_json::Value {
    serde_json::json!({ "hook_event_name": "Stop", "session_id": "s", "last_assistant_message": "Done." })
}

const SLOW: &str = "python3 -m unittest test_slow.py";

#[test]
fn a_command_nobody_was_asked_about_with_no_end_is_listed_and_never_said_to_have_been_stopped() {
    let (app, state) = (folder("no-end"), folder("no-end-state"));
    record(
        &state,
        &app,
        &[
            handed("PreToolUse", "ls"),
            handed("PostToolUse", "ls"),
            // Allowed without asking, and stopped partway: no hook runs after it.
            handed("PreToolUse", SLOW),
            the_turn_ends(),
            // Asked about, and not run: listed with the askings, and only there.
            handed("PreToolUse", "rm -r build"),
            handed("PermissionRequest", "rm -r build"),
            the_turn_ends(),
        ],
    );
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    for said in [
        "It saw 1 command, 0 file writes, and 2 turns ended",
        "The hook also wrote a line 3 times when the tool went to run a command or write a file, the first at \
         2026-12-11T05:00:01Z: each before you were asked about the call, so it does not show that the call \
         started. For 2 of them no end is recorded.",
        "The record cannot tell which of these happened: the call was stopped partway, after which no hook runs; it \
         was refused before it ran, by you, by a setting, or by another hook; the session ended first; what the \
         tool was given was changed before it ran; or it was still running when the record was read.",
        "You were asked about 1 of them; nobody was asked about the other 1: at 2026-12-11T05:00:03Z.",
        "  went to run a command, with no asking and no end recorded: python3 -m unittest test_slow.py \
         (2026-12-11T05:00:03Z)",
        "  asked, and did not run: Bash, to be given rm -r build (2026-12-11T05:00:06Z)",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    assert_eq!(
        out.matches("rm -r build").count(),
        1,
        "the asked call is listed once:\n{out}"
    );
    for never in [
        "went to run a command, with no asking and no end recorded: rm -r build",
        "went to run a command, with no asking and no end recorded: ls",
        "was stopped partway.",
        "you stopped it",
        "it may still have been running, and if the tool ran",
        "No line in this record was written before a call",
    ] {
        assert!(!out.contains(never), "{never:?} is in:\n{out}");
    }
    let (_, out, _) = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    let report: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    let hook = &report["hook_record"];
    assert_eq!(hook["record"]["before"], 3, "{report}");
    assert_eq!(hook["record"]["no_end_asked"], 1, "{report}");
    assert_eq!(
        hook["no_end"],
        serde_json::json!([{ "at": "2026-12-11T05:00:03Z", "tool": "Bash", "what": SLOW,
            "last_of_session": false }]),
        "{report}"
    );
}

#[test]
fn the_last_thing_in_a_session_may_be_the_very_command_that_ran_the_report() {
    let (app, state) = (folder("last"), folder("last-state"));
    record(
        &state,
        &app,
        &[
            handed("PreToolUse", "ls"),
            handed("PostToolUse", "ls"),
            handed("PreToolUse", "av report . --hook-record"),
        ],
    );
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    for said in [
        "Nobody was asked about it: at 2026-12-11T05:00:03Z.",
        "Nothing follows one of those in its session, so it may still have been running when the record was read.",
        "  went to run a command, with no asking and no end recorded: av report . --hook-record \
         (2026-12-11T05:00:03Z). Nothing follows it in its session: it may still have been running, and if the \
         tool ran this report, it may be this very command",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
}

#[test]
fn a_file_write_with_no_end_is_named_by_its_path_and_each_call_with_an_end_is_not_listed() {
    let (app, state) = (folder("write"), folder("write-state"));
    let write = |event: &str| {
        serde_json::json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Write",
            "tool_input": { "file_path": app.join("src/notes.py"), "content": "CONTENT-WORDS" } })
    };
    record(&state, &app, &[write("PreToolUse"), the_turn_ends()]);
    let (_, out, _) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(
        out.contains(
            "  went to write a file, with no asking and no end recorded: src/notes.py (2026-12-11T05:00:01Z)"
        ),
        "{out}"
    );
    assert!(!out.contains("CONTENT-WORDS"), "{out}");
    // Every call ended: the sentence says so, and nothing is listed.
    let (app, state) = (folder("ended"), folder("ended-state"));
    record(
        &state,
        &app,
        &[handed("PreToolUse", "ls"), handed("PostToolUse", "ls")],
    );
    let (_, out, _) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(out.contains("An end is recorded after it."), "{out}");
    assert!(!out.contains("no end recorded"), "{out}");
}

#[test]
fn a_record_from_an_older_hook_is_said_to_hold_no_such_line() {
    let (app, state) = (folder("older"), folder("older-state"));
    record(
        &state,
        &app,
        &[handed("PostToolUse", "ls"), the_turn_ends()],
    );
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            "No line in this record was written before a call: the hook that wrote it does not keep one. So a \
             command that was stopped partway, with no asking, left nothing here. `sv connect claude --hook` prints \
             the hook that does."
        ),
        "{out}"
    );
    assert!(!out.contains("The hook also wrote a line"), "{out}");
    let (_, out, _) = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    let report: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert!(
        report["hook_record"]["record"].get("before").is_none(),
        "{report}"
    );
    assert_eq!(
        report["hook_record"]["no_end"],
        serde_json::json!([]),
        "{report}"
    );
}
