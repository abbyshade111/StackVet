//! `sv hook-record`, run as Claude Code's hook runs it, for a command left running in the background (backlog 0797;
//! ADR-122, Later, 10 December 2026): the line keeps that it was left running and nothing else of Claude Code's
//! answer, a command that ran to its end has no such field, and the person is told before they add the hook.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use sv_frameworks::paths::Canonical;

const TASK: &str = "bxv39ry4u";
const OUTPUT: &str = "/private/tmp/somewhere/tasks/bxv39ry4u.output";
const PRINTED: &str = "Ran 1 test in 90.004s";

struct Place {
    /// Held for the folder: dropped, it removes the folder (backlog 0813).
    _scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    home: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hook-left-running-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&scratch).ok();
        let (app, home) = (scratch.join("app"), scratch.join("home"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        Place {
            app: app.canonical().unwrap(),
            _scratch: scratch,
            home,
        }
    }

    /// Hands the hook what Claude Code hands it after a command, and returns how `sv hook-record` ended.
    fn handed(&self, input: Value, answer: Value) -> Output {
        let handed = json!({
            "hook_event_name": "PostToolUse",
            "session_id": "session-one",
            "tool_name": "Bash",
            "tool_input": input,
            "tool_response": answer,
        });
        let mut child = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(["hook-record", "--app"])
            .arg(&self.app)
            .current_dir(&self.app)
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("sv runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(handed.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    /// The record, whole, as text.
    fn record(&self) -> String {
        let records = self.home.join("state/stackvet/hook-records");
        let kept: Vec<_> = std::fs::read_dir(&records)
            .expect("the record is outside the app")
            .flatten()
            .collect();
        assert_eq!(kept.len(), 1, "one record for the one app");
        std::fs::read_to_string(kept[0].path()).unwrap()
    }
}

fn ended_well(out: &Output) {
    assert!(
        out.status.success() && out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_command_left_running_is_kept_as_that_and_nothing_else_of_the_answer_is_written() {
    let place = Place::new("kept");
    // Started in the background by the tool, moved there by Claude Code, and run to its end, in that order.
    ended_well(&place.handed(
        json!({ "command": "python3 -m unittest test_slow.py", "run_in_background": true }),
        json!({ "stdout": "", "stderr": "", "interrupted": false, "backgroundTaskId": TASK,
                "backgroundOutputPath": OUTPUT }),
    ));
    ended_well(&place.handed(
        json!({ "command": "python3 -m unittest test_slow.py" }),
        json!({ "stdout": "", "stderr": "", "interrupted": false, "backgroundTaskId": TASK,
                "backgroundOutputPath": OUTPUT }),
    ));
    ended_well(&place.handed(
        json!({ "command": "python3 -m unittest test_slow.py" }),
        json!({ "stdout": PRINTED, "stderr": "", "interrupted": false }),
    ));
    let record = place.record();
    let lines: Vec<Value> = record
        .lines()
        .map(|line| serde_json::from_str(line).expect("each line is JSON"))
        .collect();
    assert_eq!(lines.len(), 3, "{record}");
    assert_eq!(lines[0]["left_running"], json!(true), "{record}");
    assert_eq!(lines[1]["left_running"], json!(true), "{record}");
    assert!(lines[2].get("left_running").is_none(), "{record}");
    for line in &lines {
        assert_eq!(line["command"], "python3 -m unittest test_slow.py");
    }
    for never in [TASK, OUTPUT, PRINTED, "backgroundTaskId", "stdout"] {
        assert!(
            !record.contains(never),
            "{never} is in the record:\n{record}"
        );
    }
}

#[test]
fn the_person_is_told_what_is_kept_of_a_command_left_running_before_they_add_the_hook() {
    let place = Place::new("told");
    let printed = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["connect", "claude", "--hook"])
        .current_dir(&place.app)
        .env("HOME", &place.home)
        .output()
        .expect("sv runs");
    assert!(printed.status.success());
    let told = String::from_utf8_lossy(&printed.stderr);
    assert!(
        told.contains(
            "Of a command left running in the background it keeps that it was left running, since the hook runs \
             when such a command starts and not when it ends."
        ),
        "{told}"
    );
}
