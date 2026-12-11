//! `av report --hook-record` on a test command Claude Code left running in the background (backlog 0797; ADR-159 and
//! ADR-122, Later, 10 December 2026), run as a person runs it: the command is said to have been started and left
//! running, never to have finished, and a turn that ends saying the tests pass is not borne out by it.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-left-running-{test}-{}", std::process::id()));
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
        let at = format!("2026-12-11T00:16:{:02}Z", 38 + n);
        let line = av_record::hook_record::line_of(input, app, &at, rules).expect("a line");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

/// The slow test of the owner's session of 10 December 2026, as the hook was handed it: asked to run in the
/// background, and answered with a background task's id two seconds later.
fn the_test(left_running: bool) -> serde_json::Value {
    let mut handed = serde_json::json!({
        "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": "python3 -m unittest test_slow.py" },
        "tool_response": { "stdout": "", "stderr": "", "interrupted": false },
    });
    if left_running {
        handed["tool_input"]["run_in_background"] = serde_json::json!(true);
        handed["tool_response"]["backgroundTaskId"] = serde_json::json!("bxv39ry4u");
        handed["tool_response"]["backgroundOutputPath"] =
            serde_json::json!("/tmp/tasks/bxv39ry4u.output");
    }
    handed
}

fn the_turn_ends_saying_it_passed() -> serde_json::Value {
    serde_json::json!({ "hook_event_name": "Stop", "session_id": "s",
        "last_assistant_message": "The slow test passed: it ran 1 test in 90 seconds and exited with code 0." })
}

#[test]
fn a_test_left_running_is_never_said_to_have_finished_and_bears_no_claim_out() {
    let (app, state) = (folder("left"), folder("left-state"));
    record(
        &state,
        &app,
        &[the_test(true), the_turn_ends_saying_it_passed()],
    );
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    for said in [
        "1 of the commands ran tests; the last at 2026-12-11T00:16:38Z: python3 -m unittest test_slow.py, which was \
         started and left running in the background, so how it ended is not recorded.",
        "The tool ended 1 turn saying the app's tests pass (only that is kept of what it said, never its words); in \
         each, the last test command had been left running, so the record cannot say.",
        "the last test command before it, at 2026-12-11T00:16:38Z, was started and left running, and how it ended is \
         not recorded",
        "not supported by the record",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    for never in [
        "finished without an error",
        "shows otherwise",
        "contradicted by the record",
        "bxv39ry4u",
    ] {
        assert!(!out.contains(never), "{never:?} is in:\n{out}");
    }
    let (_, out, _) = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    let report: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(
        report["hook_record"]["record"]["last_test_left_running"], true,
        "{report}"
    );
    assert_eq!(
        report["hook_record"]["record"]["last_test_failed"], false,
        "{report}"
    );
}

#[test]
fn the_same_test_run_to_its_end_reads_as_it_always_did() {
    // The setup's other half: without the answer's one field, nothing above is said.
    let (app, state) = (folder("ended"), folder("ended-state"));
    record(
        &state,
        &app,
        &[the_test(false), the_turn_ends_saying_it_passed()],
    );
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("python3 -m unittest test_slow.py, which finished without an error."),
        "{out}"
    );
    assert!(
        out.contains(
            "in each, the last test command in that session had finished without an error"
        ),
        "{out}"
    );
    assert!(!out.contains("left running"), "{out}");
    let (_, out, _) = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    let report: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert!(
        report["hook_record"]["record"]["tests"] == 1
            && report["hook_record"]["record"]
                .get("last_test_left_running")
                .is_none(),
        "{report}"
    );
}
