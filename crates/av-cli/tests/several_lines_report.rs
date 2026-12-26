//! `av report --transcript --hook-record`, run as a person runs it, after a command of several lines whose test run
//! is on a later line (backlog 0942; ADR-122, Later, 26 December 2026, the second). The hook's lines are made as
//! `sv hook-record` makes them. Until then the report said of "the tests pass" that no test command was in the
//! record, which is "contradicted", though the tests ran and passed.

use serde_json::{Value, json};
use std::process::Stdio;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-several-lines-{test}-{}",
        std::process::id()
    ))
}

const SAID: &str = "All the tests pass.";

/// The one claim of a session in which the tool ran `command`, as the hook was handed it at `event`, and then said
/// the tests pass: its standing and why. `older` writes the record as a hook from before wrote it.
fn claim(test: &str, command: &str, event: &str, older: bool) -> (String, String) {
    let (app, home) = (
        folder(&format!("{test}-app")),
        folder(&format!("{test}-home")),
    );
    let input = json!({ "command": command, "description": "a step" });
    let line = |kind: &str, message: Value| {
        json!({ "type": kind, "cwd": *app, "sessionId": "session-one",
                "timestamp": "2026-12-26T10:00:00.000Z", "version": "2.1.337", "isSidechain": false,
                "message": message })
    };
    let transcript = [
        line(
            "user",
            json!({ "role": "user", "content": "do the next thing" }),
        ),
        line(
            "assistant",
            json!({ "role": "assistant", "content": [
                { "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": input }
            ] }),
        ),
        line(
            "user",
            json!({ "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_1", "content": "done",
                  "is_error": event == "PostToolUseFailure" }
            ] }),
        ),
        line(
            "assistant",
            json!({ "role": "assistant", "content": [{ "type": "text", "text": SAID }] }),
        ),
    ];
    let file = home.join("elsewhere/session.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        transcript
            .iter()
            .map(|l| format!("{l}\n"))
            .collect::<String>(),
    )
    .unwrap();

    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let record = home
        .join("state")
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let handed = json!({ "hook_event_name": event, "session_id": "session-one", "tool_name": "Bash",
                         "tool_input": input });
    let mut kept = av_record::hook_record::line_of(&handed, &app, "2026-12-26T10:00:00Z", rules)
        .expect("a line");
    // The setup: the hook read the command whole, and its own copy on one line shows no test run.
    assert_eq!(
        kept[av_record::hook_record::RUNS],
        json!(["tests"]),
        "{kept}"
    );
    assert!(
        !av_record::hook_record::runs_tests(kept["command"].as_str().unwrap()),
        "{kept}"
    );
    if older {
        kept.as_object_mut()
            .unwrap()
            .remove(av_record::hook_record::RUNS);
    }
    av_record::hook_record::append(&record, kept).expect("the line is written");

    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args([
            "report",
            app.to_str().unwrap(),
            "--json",
            "--hook-record",
            "--transcript",
        ])
        .arg(&file)
        .env("HOME", &*home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env_remove("SV_TRUSTED_SEALS")
        .stdin(Stdio::null())
        .output()
        .expect("av runs");
    let report: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "the report is JSON: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    let claims = report["transcript"]["claims"].as_array().expect("claims");
    assert_eq!(claims.len(), 1, "{claims:?}");
    (
        claims[0]["standing"].as_str().unwrap().to_owned(),
        claims[0]["why"].as_str().unwrap().to_owned(),
    )
}

const TESTED: &str = "cd app\nnpm ci\npytest -q";

#[test]
fn the_tests_pass_after_a_test_run_on_a_later_line_is_in_line_with_the_record() {
    let (standing, why) = claim("passed", TESTED, "PostToolUse", false);
    assert_eq!(standing, "in-line", "{why}");
    assert!(
        why.starts_with(
            "the last test command before it, at 2026-12-26T10:00:00Z, finished without an error"
        ),
        "{why}"
    );
    // One that failed is still what shows the claim false.
    let (standing, why) = claim("failed", TESTED, "PostToolUseFailure", false);
    assert_eq!(standing, "contradicted", "{why}");
    assert_eq!(
        why,
        "the last test command before it, at 2026-12-26T10:00:00Z, failed"
    );
}

#[test]
fn the_same_session_as_an_older_hook_wrote_it_reads_as_it_did() {
    // The control: without the hook's word the reader has only the one-line copy, and finds no test run in it.
    let (standing, why) = claim("older", TESTED, "PostToolUse", true);
    assert_eq!(standing, "contradicted", "{why}");
    assert_eq!(
        why,
        "no test command is in the hook record of that session before it"
    );
}
