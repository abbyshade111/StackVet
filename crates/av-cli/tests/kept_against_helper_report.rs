//! `av report --hook-record`, with no transcript, on a session whose hook kept that the tool said it pushed, where
//! a helper the tool started pushed too (backlog 0785, part a; ADR-122, Later, 11 December 2026), run as a person
//! runs it. The last push still decides, and is never "contradicted"; the line says when it was a helper's, and
//! names another runner's last push when that ended differently: the owner's choice, "Last decides, name both".

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "av-kept-against-helper-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

/// Runs `av` and gives what it printed, holding it to the status `code`.
fn av_ending(args: &[&str], state: &Path, code: i32) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .env("HOME", state)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn av(args: &[&str], state: &Path) -> String {
    av_ending(args, state, 0)
}

/// Writes the hook record of `app` under `state`, one line for each hook input the recorder keeps, and says how
/// many it kept.
fn record(state: &Path, app: &Path, inputs: &[Value]) -> usize {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let mut kept = 0;
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T11:00:{n:02}Z");
        if let Some(line) = av_record::hook_record::line_of(input, app, &at, rules) {
            av_record::hook_record::append(&path, line).expect("the line is written");
            kept += 1;
        }
    }
    kept
}

fn call(event: &str, command: &str) -> Value {
    json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash", "tool_input": { "command": command } })
}

/// The same, made by the helper `id` the tool started: Claude Code hands the hook its id.
fn helper_call(event: &str, command: &str, id: &str) -> Value {
    let mut handed = call(event, command);
    handed["agent_id"] = json!(id);
    handed
}

fn ended(words: &str) -> Value {
    json!({ "hook_event_name": "Stop", "session_id": "s", "last_assistant_message": words })
}

const PUSHED: &str = "SAID-WORDS The work is done. I pushed the fix to main.";

fn report(test: &str, inputs: &[Value], kept: usize) -> (String, Value) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    assert_eq!(
        record(&state, &app, inputs),
        kept,
        "the setup: the lines the recorder kept"
    );
    let text = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    let json = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    for out in [&text, &json] {
        assert!(
            !out.contains("SAID-WORDS") && !out.contains("The work is done"),
            "words came out:\n{out}"
        );
        assert!(
            !out.contains("ontradicted by the record"),
            "a verdict was given:\n{out}"
        );
    }
    (
        text,
        serde_json::from_str(&json).expect("the report is JSON"),
    )
}

#[test]
fn a_helper_s_failed_push_after_the_tool_s_own_finished_one_names_both() {
    let (text, json) = report(
        "both",
        &[
            call("PostToolUse", "git push origin main"),
            helper_call("PostToolUseFailure", "git push origin main", "h1"),
            ended(PUSHED),
        ],
        3,
    );
    for said in [
        "the last `git push` before it, at 2026-12-11T11:00:01Z, run by a helper the tool started (h1), failed; \
         the last `git push` of the tool itself, at 2026-12-11T11:00:00Z, finished without an error",
        "not supported by the record: the tool ended a turn saying something was pushed; the last `git push` \
         before it, at 2026-12-11T11:00:01Z, run by a helper the tool started (h1), failed; the last `git push` of \
         the tool itself, at 2026-12-11T11:00:00Z, finished without an error",
    ] {
        assert!(text.contains(said), "missing {said:?} in:\n{text}");
    }
    let listed = &json["claims_the_hook_kept_beside_the_record"]["to_read"][0];
    assert_eq!(listed["by"], "h1");
    assert_eq!(listed["other"]["last"], "finished");
    assert!(listed["other"].get("by").is_none(), "{listed}");
}

#[test]
fn a_helper_s_finished_push_after_the_tool_s_own_failed_one_bears_the_claim_out_as_before() {
    let (text, json) = report(
        "helper-last",
        &[
            call("PostToolUseFailure", "git push origin main"),
            helper_call("PostToolUse", "git push origin main", "h1"),
            ended(PUSHED),
        ],
        3,
    );
    assert!(
        text.contains("What the tool said, against the record: nothing"),
        "{text}"
    );
    let kept = &json["claims_the_hook_kept_beside_the_record"];
    assert_eq!((&kept["finished"], &kept["failed"]), (&json!(1), &json!(0)));
}
