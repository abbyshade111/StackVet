//! `sv hook-record`, run as Claude Code's hook runs it, for a tool with no line of its own (backlog 0801; ADR-122,
//! Later, 10 December 2026): while an asking for that tool is unanswered in a session, each run of it there is
//! kept, so the run of the very call that was asked about is on the record whatever ran before it; once that call
//! has run, nothing more is kept; and another session's runs never are.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use sv_frameworks::paths::Canonical;

const TOOL: &str = "mcp__notes__delete";

struct Place {
    /// Held for the folder: dropped, it removes the folder (backlog 0813).
    _scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    home: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hook-answered-{name}-{}",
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

    /// Hands the hook what Claude Code hands it for `event`, in `session`, for `TOOL` given `{"id": id}`.
    fn handed(&self, event: &str, session: &str, id: u32) {
        let handed = json!({
            "hook_event_name": event, "session_id": session, "tool_name": TOOL,
            "tool_input": { "id": id, "note": "NOTE-WORDS" },
            "tool_response": { "content": "ANSWER-WORDS" },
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
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success() && out.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn asked(&self, id: u32) {
        self.handed("PermissionRequest", "s", id);
    }

    fn ran(&self, id: u32) {
        self.handed("PostToolUse", "s", id);
    }

    /// The record's lines; none when no record was started.
    fn lines(&self) -> Vec<Value> {
        let Ok(found) = std::fs::read_dir(self.home.join("state/stackvet/hook-records")) else {
            return Vec::new();
        };
        let kept: Vec<_> = found.flatten().collect();
        assert_eq!(kept.len(), 1, "one record for the one app");
        std::fs::read_to_string(kept[0].path())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }

    fn events(&self) -> Vec<String> {
        self.lines()
            .iter()
            .map(|line| line["event"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[test]
fn the_run_of_the_call_that_was_asked_about_is_kept_though_another_ran_first() {
    let place = Place::new("found");
    // Never asked: nothing is kept, so the record is not a list of every tool used.
    place.ran(7);
    assert!(place.lines().is_empty(), "the setup");
    // What backlog 0801 found: asked about 1, ran 2, then ran 1.
    place.asked(1);
    place.ran(2);
    place.ran(1);
    // The asking is answered now: a further run is not kept.
    place.ran(3);
    place.ran(1);
    let lines = place.lines();
    assert_eq!(place.events(), ["Asked", "Ran", "Ran"], "{lines:?}");
    assert_ne!(
        lines[0]["print"], lines[1]["print"],
        "the first run was of something else"
    );
    assert_eq!(
        lines[0]["print"], lines[2]["print"],
        "the second was the call asked about"
    );
    // Nothing of what a run was given, or of the answer, is kept on its line.
    for run in &lines[1..] {
        let mut names: Vec<&str> = run
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["at", "chain", "event", "print", "session", "tool"]);
    }
    let all = format!("{lines:?}");
    assert!(!all.contains("ANSWER-WORDS"), "{all}");
    assert_eq!(
        all.matches("NOTE-WORDS").count(),
        1,
        "only the asking's summary: {all}"
    );
}

#[test]
fn an_asking_nobody_answers_keeps_that_tool_s_runs_in_its_session_and_no_other() {
    let place = Place::new("unanswered");
    place.asked(1);
    place.ran(2);
    place.ran(3);
    // Another session's runs of the same tool, even of the same call, are not kept for it.
    place.handed("PostToolUse", "another-session", 4);
    place.handed("PostToolUse", "another-session", 1);
    place.ran(5);
    let lines = place.lines();
    assert_eq!(place.events(), ["Asked", "Ran", "Ran", "Ran"], "{lines:?}");
    assert!(lines.iter().all(|line| line["session"] == "s"), "{lines:?}");
}
