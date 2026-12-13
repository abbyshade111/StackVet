//! `av report --timeline`, run as a person runs it (backlog 0783, its first step; ADR-159, Later, 11 December
//! 2026): what the hook record and the pass-through's record hold, in the order it happened, from whichever of the
//! two the person asked this run to read, and nothing from one they did not.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-timeline-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

/// An app with a hook record of two commands and a turn's end, and a pass-through's record of one call between them.
fn session(test: &str) -> (PathBuf, PathBuf) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let records = state.join(sv_frameworks::names::CONFIG_DIR);
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let hook = records
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    for (at, input) in [
        (
            "2026-12-11T07:00:01Z",
            json!({ "hook_event_name": "PostToolUse", "session_id": "abcdefgh-1234", "tool_name": "Bash",
                "tool_input": { "command": "pytest -q" } }),
        ),
        (
            "2026-12-11T07:00:05Z",
            json!({ "hook_event_name": "PostToolUse", "session_id": "abcdefgh-1234", "tool_name": "Bash",
                "tool_input": { "command": "git push origin main" } }),
        ),
        (
            "2026-12-11T07:00:06Z",
            json!({ "hook_event_name": "Stop", "session_id": "abcdefgh-1234", "last_assistant_message": "Pushed." }),
        ),
    ] {
        let line = av_record::hook_record::line_of(&input, &app, at, rules)
            .expect("the setup: a line is kept");
        av_record::hook_record::append(&hook, line).unwrap();
    }
    let proxy = records
        .join("proxy-records")
        .join(format!("{}.jsonl", &key[..16]));
    for line in [
        av_record::passthrough::started_line("2026-12-11T07:00:00Z"),
        json!({ "at": "2026-12-11T07:00:03Z", "tool": "create_issue", "answer": "refused", "code": -32000,
            "args_sha256": "0".repeat(64), "args_bytes": 2, "summary": "{}" }),
    ] {
        av_record::hook_record::append(&proxy, line).unwrap();
    }
    assert_eq!(
        av_record::passthrough::record_of(&app).map(|p| p.file_name().map(|n| n.to_owned())),
        Some(proxy.file_name().map(|n| n.to_owned())),
        "the setup: the pass-through's record is named as av names it"
    );
    (app, state)
}

fn av(app: &Path, state: &Path, options: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap()])
        .args(options)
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

/// The lines of the timeline, as printed: those that begin with a time.
fn in_order(out: &str) -> Vec<&str> {
    out.lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("2026-12-11T07:00:"))
        .collect()
}

#[test]
fn both_records_are_set_in_one_order_with_the_record_each_line_came_from() {
    let (app, state) = session("both");
    let (code, out) = av(
        &app,
        &state,
        &["--hook-record", "--proxy-record", "--timeline"],
    );
    assert!(out.contains("\nIn order\n"), "{out}");
    assert!(
        out.contains(
            "What the hook record and the pass-through's record hold, oldest first, each line with"
        ),
        "{out}"
    );
    assert!(
        out.contains("nothing here is counted for or against the tool"),
        "{out}"
    );
    assert_eq!(
        in_order(&out),
        [
            "2026-12-11T07:00:00Z  the pass-through started in front of a tool server (the pass-through's record, \
             recorded by the harness)",
            "2026-12-11T07:00:01Z  the tool ran: pytest -q (the hook record, recorded by the harness, in the \
             session abcdefgh)",
            "2026-12-11T07:00:03Z  the tool called a tool server's create_issue: the server turned it down (its \
             error -32000). It was given: {} (the pass-through's record, recorded by the harness)",
            "2026-12-11T07:00:05Z  the tool ran: git push origin main (the hook record, recorded by the harness, \
             in the session abcdefgh)",
            "2026-12-11T07:00:06Z  the tool's turn ended, its last message saying: something was pushed (the hook \
             record, recorded by the harness, in the session abcdefgh)",
        ]
    );
    // The same report, with the same end, as without it.
    let (plain_code, plain) = av(&app, &state, &["--hook-record", "--proxy-record"]);
    assert_eq!(code, plain_code);
    assert!(!plain.contains("In order"), "{plain}");
    assert!(in_order(&plain).is_empty(), "{plain}");

    let (_, json) = av(
        &app,
        &state,
        &["--hook-record", "--proxy-record", "--timeline", "--json"],
    );
    let json: Value = serde_json::from_str(&json).expect("the report is JSON");
    assert_eq!(
        json["timeline"]["events"].as_array().unwrap().len(),
        5,
        "{}",
        json["timeline"]
    );
    assert_eq!(json["timeline"]["events"][0]["from"], "proxy");
    assert_eq!(json["timeline"]["read"], json!(["hook", "proxy"]));
    let (_, json) = av(&app, &state, &["--hook-record", "--json"]);
    let json: Value = serde_json::from_str(&json).unwrap();
    assert!(json["timeline"].is_null(), "{}", json["timeline"]);
}

#[test]
fn a_record_the_person_did_not_ask_for_is_not_read_for_the_timeline() {
    let (app, state) = session("consent");
    let (_, out) = av(&app, &state, &["--hook-record", "--timeline"]);
    assert!(
        out.contains("What the hook record holds, oldest first, each line with"),
        "{out}"
    );
    assert_eq!(in_order(&out).len(), 3, "{out}");
    assert!(
        !out.contains("create_issue"),
        "the pass-through's record was not asked for: {out}"
    );

    let (_, out) = av(&app, &state, &["--proxy-record", "--timeline"]);
    assert_eq!(in_order(&out).len(), 2, "{out}");
    assert!(
        !out.contains("pytest") && !out.contains("git push"),
        "{out}"
    );

    // Neither asked for: nothing is read, and the report says how to ask.
    let (_, out) = av(&app, &state, &["--timeline"]);
    assert!(
        out.contains("Nothing to set in order.")
            && out.contains("add --hook-record, --proxy-record, --transcript, or any of them"),
        "{out}"
    );
    assert!(in_order(&out).is_empty(), "{out}");
}

#[test]
fn a_record_that_is_asked_for_and_is_not_there_is_said_not_to_be() {
    let (app, state) = (folder("absent"), folder("absent-state"));
    let (_, out) = av(
        &app,
        &state,
        &["--hook-record", "--proxy-record", "--timeline"],
    );
    for said in [
        "not set in order: no hook record is kept for this app.",
        "not set in order: the pass-through has kept no record for this app.",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    assert!(in_order(&out).is_empty(), "{out}");
    assert!(!out.contains("oldest first"), "{out}");
}
