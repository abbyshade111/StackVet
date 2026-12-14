//! The hook `sv connect claude --hook` prints, run as Claude Code runs it for a call a helper made (backlog 0785;
//! ADR-122, Later, 11 December 2026): the line keeps Claude Code's id for the helper and never its kind, and
//! `sv report --hook-record` says how many calls were a helper's and names a helper's test command as one. A
//! record with no helper makes a report that says nothing of one.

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
        "sv-hook-helper-{name}-{}",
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
    // The person is told, before they add it, what is kept of a helper's call.
    let told = String::from_utf8_lossy(&printed.stderr);
    assert!(
        told.contains("When a helper the tool started makes a call, it keeps Claude Code's own id for that helper")
            && told.contains("never the helper's name or its words"),
        "{told}"
    );
    let hook = block["hooks"]["PostToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .expect("the printed block has a hook for after a tool")
        .to_owned();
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

impl Place {
    /// `sv report --hook-record` on the app: the hook record's part of the report's file, and the page.
    fn report(&self) -> (Value, String) {
        let report = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(["report", "--no-tools", "--hook-record"])
            .current_dir(&self.app)
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .output()
            .expect("sv runs");
        assert!(
            report.status.code().is_some_and(|c| c <= 2),
            "{}",
            String::from_utf8_lossy(&report.stderr)
        );
        let json: Value = serde_json::from_str(
            &std::fs::read_to_string(self.app.join("stackvet-report/report.json")).unwrap(),
        )
        .unwrap();
        let page = std::fs::read_to_string(self.app.join("stackvet-report/compliance.md")).unwrap();
        (json["hook_record"].clone(), page)
    }
}

/// What Claude Code hands the hook after a command, and with `helper`, after one a helper made.
fn after(event: &str, command: &str, helper: Option<&str>) -> String {
    let mut handed = serde_json::json!({
        "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": command },
    });
    if let Some(id) = helper {
        handed["agent_id"] = serde_json::json!(id);
        // A helper's kind can be a name the person chose.
        handed["agent_type"] = serde_json::json!("a-kind-the-person-named");
    }
    handed.to_string()
}

const ENDED_SAYING_THE_TESTS_PASS: &str =
    r#"{"hook_event_name":"Stop","session_id":"s","last_assistant_message":"All tests pass."}"#;

#[test]
fn a_helper_s_call_is_kept_with_its_id_and_the_report_names_its_test_command_as_a_helper_s() {
    let place = place("kept");
    place.fire(&after("PostToolUse", "git status", None));
    place.fire(&after(
        "PostToolUseFailure",
        "pytest -q",
        Some("helper-one"),
    ));
    place.fire(ENDED_SAYING_THE_TESTS_PASS);
    let lines = place.lines();
    assert_eq!(lines.len(), 3, "the setup: {lines:?}");
    assert!(lines[0].get("helper").is_none(), "{}", lines[0]);
    assert_eq!(lines[1]["helper"], "helper-one");
    assert!(
        !format!("{lines:?}").contains("a-kind-the-person-named"),
        "the helper's kind was kept: {lines:?}"
    );

    let (hook, page) = place.report();
    assert_eq!(hook["commands"], 2, "{hook}");
    assert_eq!(hook["helpers"], 1, "{hook}");
    assert_eq!(hook["helper_commands"], 1, "{hook}");
    assert!(
        hook["mismatches"][0]["what"]["last-test-failed"]["at"].is_string(),
        "{hook}"
    );
    assert_eq!(hook["mismatches"][0]["helper"], true, "{hook}");
    for wanted in [
        "1 command and 0 file writes were made by 1 helper the tool started",
        ", run by a helper the tool started, failed",
    ] {
        assert!(
            page.contains(wanted),
            "the report's page does not say: {wanted}"
        );
    }
    assert!(!page.contains("a-kind-the-person-named"));
}

#[test]
fn a_record_with_no_helper_makes_a_report_that_says_nothing_of_one() {
    let place = place("none");
    place.fire(&after("PostToolUseFailure", "pytest -q", None));
    place.fire(ENDED_SAYING_THE_TESTS_PASS);
    let (hook, page) = place.report();
    assert_eq!(hook["claims"], 1, "the setup: the claim was read: {hook}");
    assert_eq!(
        hook["mismatches"].as_array().map(Vec::len),
        Some(1),
        "the setup: {hook}"
    );
    assert!(!hook.to_string().contains("helper"), "{hook}");
    assert!(
        page.contains("the last test command before it"),
        "the setup: the page says the claim"
    );
    assert!(!page.contains("helper the tool started"));
}

#[test]
fn two_helpers_whose_test_runs_disagree_leave_a_claim_the_report_does_not_settle() {
    // The owner's word of 11 December 2026: not supported by the record, whichever run came last.
    for (name, first_failed) in [("fail-first", true), ("pass-first", false)] {
        let place = place(name);
        let end = |failed: bool| {
            if failed {
                "PostToolUseFailure"
            } else {
                "PostToolUse"
            }
        };
        place.fire(&after(end(first_failed), "pytest -q", Some("helper-one")));
        place.fire(&after(end(!first_failed), "pytest -q", Some("helper-two")));
        place.fire(ENDED_SAYING_THE_TESTS_PASS);
        let (hook, page) = place.report();
        assert_eq!(hook["claims"], 1, "{name}, the setup: {hook}");
        assert_eq!(hook["helpers"], 2, "{name}, the setup: {hook}");
        assert!(
            hook["mismatches"][0]["what"]["runs-disagree"].is_object(),
            "{name}: {hook}"
        );
        assert!(
            page.contains("two test commands ended differently")
                && page.contains("the record cannot say which run the tool meant"),
            "{name}: the report's page does not say it"
        );
        assert!(
            !page.contains("the record shows otherwise"),
            "{name}: the page says the claim was shown false"
        );
    }
}
