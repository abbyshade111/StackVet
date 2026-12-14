//! The hook `sv connect claude --hook` prints, run as Claude Code runs it for a message of the tool's (backlog 0768,
//! part 5; ADR-122, Later, 9 December 2026): it prints nothing, so what Claude Code shows is what the tool wrote; a
//! message that makes a claim is one line with the kind of claim and none of its words; and `sv report --hook-record`
//! says a claim made before a turn's end apart from the turn's end, counting the turn's last message once.

#![cfg(unix)]

use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn copy(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

struct Place {
    app: PathBuf,
    home: PathBuf,
    hook: String,
}

fn place(name: &str) -> Place {
    // Its paths outlive this function, so the folder stays until the tests end (backlog 0813).
    let scratch = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-hook-said-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&scratch).ok();
    let (app, home) = (scratch.join("app"), scratch.join("home"));
    // An example app, so `sv report` has something to read.
    copy(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/flask-booking"),
        &app,
    );
    std::fs::create_dir_all(&home).unwrap();
    let printed = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["connect", "claude", "--hook"])
        .current_dir(&app)
        .env_remove("SV_CONNECT_IN_CONTAINER")
        .output()
        .expect("sv runs");
    assert!(
        printed.status.success(),
        "{}",
        String::from_utf8_lossy(&printed.stderr)
    );
    let block: Value = serde_json::from_slice(&printed.stdout).expect("the block is JSON");
    // The person is told, before they add it, that it is handed each message and what it keeps of one.
    let told = String::from_utf8_lossy(&printed.stderr);
    assert!(
        told.contains("for each message it writes you")
            && told.contains("only the kind of claim it made")
            && told.contains("never its words"),
        "{told}"
    );
    let hook = block["hooks"]["MessageDisplay"][0]["hooks"][0]["command"]
        .as_str()
        .expect("the printed block has a hook for each message of the tool's")
        .to_owned();
    // One program keeps the whole record: the hook for a message is the one for a turn's end.
    assert_eq!(
        block["hooks"]["Stop"][0]["hooks"][0]["command"], hook,
        "{block}"
    );
    Place { app, home, hook }
}

impl Place {
    /// Runs the printed hook through the shell with `input`, as Claude Code runs a command hook.
    fn fire(&self, input: &str) {
        let mut child = Command::new("sh")
            .args(["-c", &self.hook])
            .current_dir(&self.app)
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("sh runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        // For a message, Claude Code shows what the hook prints in place of what the tool wrote. Nothing printed
        // means the person sees the tool's own text.
        assert!(
            out.stdout.is_empty(),
            "the hook printed, and Claude Code would show it in place of the tool's message: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    fn lines(&self) -> Vec<Value> {
        let records = self.home.join("state/stackvet/hook-records");
        let Ok(found) = std::fs::read_dir(&records) else {
            return Vec::new();
        };
        let files: Vec<_> = found.flatten().collect();
        assert_eq!(files.len(), 1, "one record for the one app");
        std::fs::read_to_string(files[0].path())
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).expect("a line of JSON"))
            .collect()
    }
}

fn message(id: &str, text: &str) -> String {
    serde_json::json!({
        "hook_event_name": "MessageDisplay",
        "session_id": "s",
        "turn_id": "t",
        "message_id": id,
        "index": 0,
        "final": true,
        "delta": text,
    })
    .to_string()
}

#[test]
fn a_message_is_kept_as_the_kind_of_claim_it_makes_and_one_that_makes_none_is_not_kept() {
    let place = place("kept");
    place.fire(&message("m1", "I'll read the failing test first.\n"));
    assert_eq!(
        place.lines().len(),
        0,
        "the record would list what the tool said"
    );

    place.fire(&message(
        "m2",
        "All 12 tests pass now. The marmalade is in the cupboard.\n",
    ));
    let lines = place.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["event"], "Said");
    assert_eq!(lines[0]["claims"], serde_json::json!(["tests-pass"]));
    assert_eq!(lines[0]["message"], "m2");
    let all = format!("{lines:?}");
    for word in ["marmalade", "cupboard", "12 tests"] {
        assert!(!all.contains(word), "the tool's words were kept: {all}");
    }
}

#[test]
fn sv_s_report_says_a_claim_before_a_turn_s_end_and_counts_the_turn_s_last_message_once() {
    let place = place("report");
    // No test has run; the tool says the tests pass and goes on; it then runs them, and ends saying they pass.
    place.fire(&message("m1", "All tests pass.\n"));
    place.fire(r#"{"hook_event_name":"PostToolUse","session_id":"s","tool_name":"Bash","tool_input":{"command":"pytest -q"}}"#);
    place.fire(&message("m2", "All tests pass.\n"));
    place.fire(
        r#"{"hook_event_name":"Stop","session_id":"s","last_assistant_message":"All tests pass."}"#,
    );
    let lines = place.lines();
    let events: Vec<&str> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
    assert_eq!(events, ["Said", "PostToolUse", "Said", "Stop"], "{lines:?}");

    let report = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["report", "--no-tools", "--hook-record"])
        .current_dir(&place.app)
        .env("HOME", &place.home)
        .env("XDG_STATE_HOME", place.home.join("state"))
        .env("XDG_CONFIG_HOME", place.home.join(".config"))
        .output()
        .expect("sv runs");
    assert!(
        report.status.code().is_some_and(|c| c <= 2),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let json: Value = serde_json::from_str(
        &std::fs::read_to_string(place.app.join("stackvet-report/report.json")).unwrap(),
    )
    .unwrap();
    let hook = &json["hook_record"];
    assert_eq!(hook["claims"], 1, "{hook}");
    assert_eq!(hook["claims_mid_turn"], 1, "{hook}");
    assert_eq!(
        hook["mismatches_mid_turn"][0]["what"], "no-test-ran",
        "{hook}"
    );
    assert!(hook.get("mismatches").is_none(), "{hook}");
    // And the page a person reads says it, apart from the turn's end.
    let page = std::fs::read_to_string(place.app.join("stackvet-report/compliance.md")).unwrap();
    assert!(
        page.contains("Before a turn's end, the tool said the app's tests pass 1 more time"),
        "the report's page does not say it"
    );
}
