//! `av report --hook-record --transcript` on a command a helper the tool started began and the person stopped
//! (backlog 0785, part c), run as a person runs it. The hook record holds the helper's line before the call and no
//! end; the helper's own file marks the call as stopped. The mark is said beside that helper's call, as the
//! helper's file's, and never beside the same command of the tool's own.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

const HELPER: &str = "made-up-helper-1";

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-helper-marks-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

fn av(args: &[&str], state: &Path) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    assert_eq!(out.status.code(), Some(0), "av ran");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Writes the hook record of `app` under `state`, as `sv hook-record` makes it.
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

/// What Claude Code hands the hook: for a helper's call, with the session's id and the helper's.
fn hook(event: &str, by: Option<&str>) -> Value {
    let mut handed = json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
                             "tool_input": { "command": "sleep 600" } });
    if let Some(id) = by {
        handed["agent_id"] = json!(id);
    }
    handed
}

fn base(app: &Path, kind: &str, helper: bool) -> Value {
    let mut line = json!({
        "type": kind, "cwd": app, "sessionId": "s", "isSidechain": helper,
        "timestamp": "2026-12-11T09:00:00.000Z", "version": "2.1.345",
    });
    if helper {
        line["agentId"] = json!(HELPER);
    }
    line
}

fn write(file: &Path, lines: &[Value]) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(file, text).unwrap();
}

/// A session that starts the helper, and the helper's file, in which `sleep 600` is called and stopped. Returns
/// the session's file.
fn files(app: &Path, dir: &Path) -> PathBuf {
    let mut start = base(app, "assistant", false);
    start["message"] = json!({ "role": "assistant", "content": [
        { "type": "tool_use", "id": "toolu_1", "name": "Agent", "input": { "prompt": "run it" } }
    ] });
    let mut started = base(app, "user", false);
    started["message"] = json!({ "role": "user", "content": [
        { "type": "tool_result", "tool_use_id": "toolu_1", "content": "the helper's report" }
    ] });
    started["toolUseResult"] = json!({ "status": "completed", "agentId": HELPER });
    let file = dir.join("session.jsonl");
    write(&file, &[start, started]);

    let mut call = base(app, "assistant", true);
    call["message"] = json!({ "role": "assistant", "content": [
        { "type": "tool_use", "id": "toolu_2", "name": "Bash", "input": { "command": "sleep 600" } }
    ] });
    let mut stopped = base(app, "user", true);
    stopped["message"] = json!({ "role": "user", "content": [
        { "type": "tool_result", "tool_use_id": "toolu_2", "is_error": true, "content": "stopped" }
    ] });
    stopped["toolCallEnded"] = json!("stopped_during_run");
    stopped["toolDenialKind"] = json!("user-rejected");
    write(
        &dir.join(format!("session/subagents/agent-{HELPER}.jsonl")),
        &[call, stopped],
    );
    file
}

fn report(app: &Path, state: &Path, file: &Path, json: bool) -> String {
    let mut args = vec![
        "report",
        app.to_str().unwrap(),
        "--hook-record",
        "--transcript",
        file.to_str().unwrap(),
    ];
    if json {
        args.push("--json");
    }
    av(&args, state)
}

#[test]
fn a_helper_s_stop_mark_is_said_beside_that_helper_s_call_with_no_end() {
    let (app, state, dir) = (
        folder("beside"),
        folder("beside-state"),
        folder("beside-files"),
    );
    // The tool's own `sleep 600` ended; the helper's has no end.
    record(
        &state,
        &app,
        &[
            hook("PreToolUse", None),
            hook("PostToolUse", None),
            hook("PreToolUse", Some(HELPER)),
        ],
    );
    let file = files(&app, &dir);
    let out = report(&app, &state, &file, false);
    let line = out
        .lines()
        .find(|line| line.contains("with no asking and no end recorded: sleep 600"))
        .unwrap_or_else(|| panic!("the call with no end is listed:\n{out}"));
    assert!(
        line.contains(&format!(
            "The file of the helper the tool started ({HELPER}) marks this call as stopped while it was running"
        )),
        "{line}"
    );
    assert!(!out.contains("also marks"), "{out}");

    let json: Value = serde_json::from_str(&report(&app, &state, &file, true)).expect("JSON");
    assert_eq!(
        json["file_marks"]["calls"],
        json!([{ "mark": "stopped-during-run", "line": 2, "helper": HELPER }])
    );
}

#[test]
fn a_helper_s_mark_is_never_said_beside_the_tool_s_own_call() {
    let (app, state, dir) = (
        folder("apart"),
        folder("apart-state"),
        folder("apart-files"),
    );
    // Now the tool's own `sleep 600` has no end, and the helper's ended.
    record(
        &state,
        &app,
        &[
            hook("PreToolUse", Some(HELPER)),
            hook("PostToolUse", Some(HELPER)),
            hook("PreToolUse", None),
        ],
    );
    let file = files(&app, &dir);
    let out = report(&app, &state, &file, false);
    let line = out
        .lines()
        .find(|line| line.contains("with no asking and no end recorded: sleep 600"))
        .unwrap_or_else(|| panic!("the call with no end is listed:\n{out}"));
    assert!(!line.contains("marks this call"), "{line}");
    // The mark is beside nothing the record lists, so it is listed apart, as the helper's file's.
    assert!(
        out.contains(&format!(
            "The session's own file, or a helper's, also marks 1 call for which the hook record lists no asking \
             that went unanswered and no call begun with no end recorded: a command stopped while it was running \
             (line 2 of the file of the helper the tool started ({HELPER})"
        )),
        "{out}"
    );
}
