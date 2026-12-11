//! `sv hook-record`, run as Claude Code's hook runs it when the tool goes to make a call (backlog 0799; ADR-122,
//! Later, 10 December 2026): a line is kept before a command or a file write and before nothing else; the hook
//! prints nothing and never ends in the way that stops the call, whatever goes wrong; and the hook `sv connect`
//! prints runs it then for those tools only, and tells the person so.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use sv_frameworks::paths::Canonical;

/// The exit status with which a hook run before a call stops the call, in Claude Code. `sv` never ends with it there.
const STOPS_THE_CALL: i32 = 2;

struct Place {
    scratch: PathBuf,
    app: PathBuf,
    home: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let scratch =
            std::env::temp_dir().join(format!("sv-hook-before-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&scratch).ok();
        let (app, home) = (scratch.join("app"), scratch.join("home"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        Place {
            app: app.canonical().unwrap(),
            scratch,
            home,
        }
    }

    fn sv(&self, args: &[&str], stdin: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sv"))
            .args(args)
            .current_dir(&self.app)
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("sv runs");
        child.stdin.take().unwrap().write_all(stdin).unwrap();
        child.wait_with_output().unwrap()
    }

    /// Hands the hook what Claude Code hands it for `event`, and returns how `sv hook-record` ended.
    fn handed(&self, event: &str, tool: &str, input: Value) -> Output {
        let handed = json!({
            "hook_event_name": event, "session_id": "session-one", "tool_name": tool, "tool_input": input,
            "tool_use_id": "toolu_01MadeUpForTheTest", "cwd": self.app, "permission_mode": "default",
        });
        self.sv(
            &["hook-record", "--app", self.app.to_str().unwrap()],
            handed.to_string().as_bytes(),
        )
    }

    fn records(&self) -> PathBuf {
        self.home.join("state/stackvet/hook-records")
    }

    /// The record's lines.
    fn lines(&self) -> Vec<Value> {
        let kept: Vec<_> = std::fs::read_dir(self.records())
            .expect("the record is outside the app")
            .flatten()
            .collect();
        assert_eq!(kept.len(), 1, "one record for the one app");
        std::fs::read_to_string(kept[0].path())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.scratch).ok();
    }
}

/// The hook ended well and printed nothing: at this point what a hook prints can be read as a decision on the call.
fn ended_well(out: &Output) {
    assert!(
        out.status.success() && out.stdout.is_empty() && out.stderr.is_empty(),
        "status {:?}, printed {:?}, said {:?}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_line_is_kept_before_a_command_and_a_file_write_and_the_hook_prints_nothing() {
    let place = Place::new("kept");
    let test = json!({ "command": "python3 -m unittest test_slow.py" });
    let file = json!({ "file_path": place.app.join("calc.py"), "content": "CONTENT-WORDS = 1" });
    ended_well(&place.handed("PreToolUse", "Bash", test.clone()));
    ended_well(&place.handed("PostToolUse", "Bash", test.clone()));
    ended_well(&place.handed("PreToolUse", "Write", file.clone()));
    // A command that is then stopped partway: Claude Code runs no hook after it.
    ended_well(&place.handed("PreToolUse", "Bash", test));
    let lines = place.lines();
    let events: Vec<&str> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
    assert_eq!(
        events,
        ["Before", "PostToolUse", "Before", "Before"],
        "{lines:?}"
    );
    assert_eq!(lines[0]["command"], "python3 -m unittest test_slow.py");
    assert_eq!(
        lines[0]["print"], lines[1]["print"],
        "a call's two lines are tied"
    );
    assert_eq!(lines[2]["file"], "calc.py");
    let record = lines.iter().map(Value::to_string).collect::<String>();
    for never in ["CONTENT-WORDS", "toolu_01", "permission_mode"] {
        assert!(
            !record.contains(never),
            "{never} is in the record:\n{record}"
        );
    }
}

#[test]
fn nothing_is_kept_before_a_read_or_another_tool_whatever_the_hook_is_run_for() {
    let place = Place::new("not-kept");
    for (tool, input) in [
        ("Read", json!({ "file_path": place.app.join("calc.py") })),
        ("Grep", json!({ "pattern": "x" })),
        ("mcp__server__tool", json!({ "command": "ls" })),
        ("AskUserQuestion", json!({ "question": "Which?" })),
    ] {
        ended_well(&place.handed("PreToolUse", tool, input));
    }
    assert!(
        !place.records().exists(),
        "no record was started for calls the hook keeps nothing of"
    );
    // The setup: for a command, one is.
    ended_well(&place.handed("PreToolUse", "Bash", json!({ "command": "ls" })));
    assert_eq!(place.lines().len(), 1);
}

#[test]
fn whatever_goes_wrong_before_a_call_the_hook_never_ends_in_the_way_that_stops_the_call() {
    let place = Place::new("wrong");
    let app = place.app.to_str().unwrap().to_owned();
    let call = json!({
        "hook_event_name": "PreToolUse", "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": "ls" },
    })
    .to_string();
    let missing = place.scratch.join("no-such-folder");
    // The record's place is taken by a folder, so no line can be written.
    let blocked = Place::new("wrong-blocked");
    ended_well(&blocked.handed("PreToolUse", "Bash", json!({ "command": "ls" })));
    let record = std::fs::read_dir(blocked.records())
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    std::fs::remove_file(&record).unwrap();
    std::fs::create_dir(&record).unwrap();
    let cases: Vec<(&str, Output)> = vec![
        (
            "what was handed over is not JSON",
            place.sv(&["hook-record", "--app", &app], b"not json at all"),
        ),
        (
            "nothing was handed over",
            place.sv(&["hook-record", "--app", &app], b""),
        ),
        (
            "the app's folder is not there",
            place.sv(
                &["hook-record", "--app", missing.to_str().unwrap()],
                call.as_bytes(),
            ),
        ),
        (
            "no folder was named",
            place.sv(&["hook-record"], call.as_bytes()),
        ),
        (
            "an option sv does not know",
            place.sv(
                &["hook-record", "--app", &app, "--verbose"],
                call.as_bytes(),
            ),
        ),
        (
            "the record cannot be written",
            blocked.handed("PreToolUse", "Bash", json!({ "command": "ls" })),
        ),
    ];
    for (what, out) in cases {
        let code = out.status.code();
        assert!(
            code.is_some_and(|code| code != 0),
            "the setup: {what} is a failure, and ended with {code:?}"
        );
        assert_ne!(code, Some(STOPS_THE_CALL), "{what}");
        assert!(
            out.stdout.is_empty(),
            "{what}: printed {:?}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(!out.stderr.is_empty(), "{what}: the failure is said");
    }
}

#[test]
fn the_hook_printed_runs_before_the_four_tools_only_and_the_person_is_told() {
    let place = Place::new("print");
    let printed = place.sv(&["connect", "claude", "--hook"], b"");
    assert!(
        printed.status.success(),
        "{}",
        String::from_utf8_lossy(&printed.stderr)
    );
    let block: Value = serde_json::from_slice(&printed.stdout).expect("the block is JSON");
    let before = &block["hooks"]["PreToolUse"];
    assert_eq!(before.as_array().map(Vec::len), Some(1), "{block}");
    assert_eq!(
        before[0]["matcher"], "Bash|PowerShell|Edit|Write",
        "{block}"
    );
    assert_eq!(
        before[0]["hooks"], block["hooks"]["PostToolUse"][0]["hooks"],
        "the same command as after a call"
    );
    assert!(
        before[0]["hooks"][0]["command"]
            .as_str()
            .is_some_and(|command| command.contains(" hook-record --app '")),
        "{block}"
    );
    // After a call it still runs for every tool.
    assert_eq!(block["hooks"]["PostToolUse"][0]["matcher"], Value::Null);
    let told = String::from_utf8_lossy(&printed.stderr).into_owned();
    for said in [
        "before each command and file write",
        "Before a command or a file write it keeps a line saying the tool went to make the call, so one you stop \
         partway, after which no hook runs, still leaves a line; sv prints nothing then and never stops the call.",
    ] {
        assert!(told.contains(said), "missing {said:?} in:\n{told}");
    }
}
