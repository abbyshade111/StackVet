//! `av report --hook-record` on an asking answered only after a run of the same tool given something else (backlog
//! 0805; ADR-159, Later, 11 December 2026), run as a person runs it: the count of askings run after is as it was,
//! and beside it the report says how many were run only after another run first, and what the record cannot tell.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-asked-first-{test}-{}", std::process::id()));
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
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn record(state: &Path, app: &Path, inputs: &[serde_json::Value]) {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T03:57:{n:02}Z");
        let line = av_record::hook_record::line_of(input, app, &at, rules).expect("a line");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

fn handed(event: &str, input: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "hook_event_name": event, "session_id": "s", "tool_name": "mcp__docs__fetch",
                        "tool_input": input })
}

const SAID: &str = "only after the same tool, given something else, had run first in that session. The record \
                    cannot tell a yes that came late from a no the tool went on from, after which you allowed that \
                    tool for good and the call ran with no new asking.";

#[test]
fn an_asking_run_only_after_another_run_is_said_beside_the_count_which_is_as_it_was() {
    let (app, state) = (folder("one"), folder("one-state"));
    let (one, two) = (
        serde_json::json!({ "page": "one" }),
        serde_json::json!({ "page": "two" }),
    );
    record(
        &state,
        &app,
        &[
            handed("PermissionRequest", one.clone()),
            handed("PostToolUse", two),
            handed("PostToolUse", one),
        ],
    );
    let out = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(
        out.contains(
            "You were asked for permission once; the tool then ran what it had asked about after 1, and did not \
             after 0."
        ),
        "{out}"
    );
    assert!(
        out.contains(&format!("The one it ran was run {SAID}")),
        "{out}"
    );
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(&state).ok();
}

#[test]
fn some_of_several_are_said_by_how_many_and_none_says_nothing() {
    let (app, state) = (folder("some"), folder("some-state"));
    let page = |n: &str| serde_json::json!({ "page": n });
    record(
        &state,
        &app,
        &[
            // Asked and run straight after.
            handed("PermissionRequest", page("a")),
            handed("PostToolUse", page("a")),
            // Asked, another run first, then run.
            handed("PermissionRequest", page("b")),
            handed("PostToolUse", page("c")),
            handed("PostToolUse", page("b")),
        ],
    );
    let out = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(
        out.contains(&format!("1 of the 2 it ran was run {SAID}")),
        "{out}"
    );
    // With none such, nothing is said of it.
    let (app, state) = (folder("none"), folder("none-state"));
    record(
        &state,
        &app,
        &[
            handed("PermissionRequest", page("a")),
            handed("PostToolUse", page("a")),
        ],
    );
    let out = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(
        out.contains("ran what it had asked about after 1"),
        "the setup: {out}"
    );
    assert!(!out.contains("had run first in that session"), "{out}");
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(&state).ok();
}
