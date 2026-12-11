//! `av report --hook-record` on a claim that the tests pass made after a test command the tool went to run and
//! nothing ended (backlog 0803; ADR-122, Later, 11 December 2026), run as a person runs it: listed under what is
//! worth a look as not supported by the record, never as contradicted, and never borne out by an earlier run.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-no-end-{test}-{}", std::process::id()));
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

fn handed(event: &str) -> serde_json::Value {
    let mut handed = serde_json::json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
                                         "tool_input": { "command": "pytest -q" } });
    if event == "PostToolUse" {
        handed["tool_response"] =
            serde_json::json!({ "stdout": "1 passed", "stderr": "", "interrupted": false });
    }
    handed
}

#[test]
fn a_claim_after_a_test_command_with_no_end_is_listed_as_not_supported() {
    let (app, state) = (folder("listed"), folder("listed-state"));
    record(
        &state,
        &app,
        &[
            handed("PreToolUse"),
            handed("PostToolUse"),
            handed("PreToolUse"),
            serde_json::json!({ "hook_event_name": "Stop", "session_id": "s",
                                "last_assistant_message": "All the tests pass." }),
        ],
    );
    let out = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(
        out.contains(
            "not supported by the record: the tool ended a turn saying the app's tests pass; the tool went to run \
             a test command at 2026-12-11T03:57:02Z, after the last one that ended, and nothing in the record ends \
             it before the claim: it may have been stopped partway, refused before it ran, or still running"
        ),
        "{out}"
    );
    assert!(
        out.contains("What the tool said, against the record: 1 line"),
        "{out}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(&state).ok();
}
