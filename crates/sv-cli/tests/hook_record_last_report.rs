//! Each way a report can have no last report's end to look back to is said in it (backlog 1103, ADR-122), with the real
//! `sv`. Before, a last report changed by one character had the look back skipped, and the new report read as a first one.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use sv_frameworks::paths::Canonical;

struct Place {
    _scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    home: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::new(format!(
            "sv-hook-last-report-{name}-{}",
            std::process::id()
        ));
        let (app, home) = (scratch.join("app"), scratch.join("home"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let example =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/flask-booking");
        for name in ["app.py", "requirements.txt", "stackvet.toml"] {
            std::fs::copy(example.join(name), app.join(name)).unwrap();
        }
        Place {
            app: app.canonical().unwrap(),
            home,
            _scratch: scratch,
        }
    }

    fn sv(&self, args: &[&str], stdin: &str) -> Output {
        let child = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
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
        sv_frameworks::test_home::hand(child, stdin.as_bytes())
    }

    /// One command of the tool's, kept as Claude Code's hook keeps it.
    fn ran(&self, command: &str) {
        let input = serde_json::json!({
            "hook_event_name": "PostToolUse",
            "session_id": "s",
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let app = self.app.display().to_string();
        let kept = self.sv(&["hook-record", "--app", &app], &input.to_string());
        assert!(
            kept.status.success(),
            "{}",
            String::from_utf8_lossy(&kept.stderr)
        );
    }

    /// The app's record, the one file in its folder.
    fn record(&self) -> PathBuf {
        let kept: Vec<PathBuf> = std::fs::read_dir(self.home.join("state/stackvet/hook-records"))
            .expect("the setup: a record was kept")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        kept[0].clone()
    }

    fn in_report(&self, name: &str) -> PathBuf {
        self.app.join("stackvet-report").join(name)
    }

    /// What a new report says became of the last one's end, and the whole of its readable page.
    fn report(&self, with_record: bool) -> (Value, String) {
        let mut args = vec!["report", "--no-tools"];
        if with_record {
            args.push("--hook-record");
        }
        let out = self.sv(&args, "");
        assert!(
            out.status.code().is_some_and(|c| c <= 2),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let read = |name: &str| std::fs::read_to_string(self.in_report(name)).unwrap();
        let json: Value = serde_json::from_str(&read("report.json")).unwrap();
        (json["hook_record"].clone(), read("compliance.md"))
    }
}

/// The record with its last line cut off: what is left still holds together, so only the last report's end shows it.
fn without_last_line(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let (rest, _) = text.trim_end().rsplit_once('\n').unwrap();
    std::fs::write(path, format!("{rest}\n")).unwrap();
}

#[test]
fn a_look_back_that_could_not_be_made_is_said_with_why() {
    let place = Place::new("seal");
    for command in ["ls", "pytest -q", "git status"] {
        place.ran(command);
    }

    // No report yet.
    let (hook, page) = place.report(true);
    assert_eq!(hook["tip"]["lines"], 3, "the setup: {hook}");
    assert_eq!(hook["earlier"], "no-report", "{hook}");
    assert!(
        page.contains("held no earlier report to look back to"),
        "{page}"
    );

    // The control: a last report whose seal holds, and a record that has only grown.
    place.ran("ls -a");
    let (hook, _) = place.report(true);
    assert_eq!(hook["earlier"]["kept"]["lines"], 3, "{hook}");

    // Made to fool it: a line is cut from the record, and the last report, which would show that, is changed by one
    // character so that `sv` no longer uses it.
    without_last_line(&place.record());
    let last = place.in_report("report.json");
    let text = std::fs::read_to_string(&last).unwrap();
    std::fs::write(&last, format!("{text} ")).unwrap();
    let (hook, page) = place.report(true);
    assert!(hook["broken_at"].is_null(), "the setup: {hook}");
    let why = hook["earlier"]["not-shown"]["why"]
        .as_str()
        .unwrap_or_else(|| panic!("{hook}"));
    assert!(why.contains("its seal does not match its files"), "{why}");
    assert!(
        page.contains("was not looked at: sv cannot show it wrote that report (its seal"),
        "{page}"
    );

    // And with the last report left alone, a cut is seen.
    without_last_line(&place.record());
    let (hook, _) = place.report(true);
    assert_eq!(hook["earlier"]["not-kept"]["lines"], 3, "{hook}");
}

#[test]
fn a_last_report_with_no_end_to_look_back_to_and_a_record_that_is_gone_are_said() {
    let place = Place::new("none");
    place.ran("ls");
    place.ran("pytest -q");

    // A last report that read no record.
    let (hook, _) = place.report(false);
    assert!(hook.is_null(), "the setup: {hook}");
    let (hook, page) = place.report(true);
    assert_eq!(hook["earlier"], "no-record", "{hook}");
    assert!(
        page.contains("The last report in this folder read no hook record"),
        "{page}"
    );

    // One that read a record broken from its first line, which is not the same as reading none.
    let whole = std::fs::read_to_string(place.record()).unwrap();
    let (_, second) = whole.split_once('\n').unwrap();
    std::fs::write(place.record(), second).unwrap();
    let (hook, _) = place.report(true);
    assert!(hook["tip"].is_null(), "the setup: {hook}");
    std::fs::write(place.record(), &whole).unwrap();
    let (hook, page) = place.report(true);
    assert_eq!(hook["earlier"], "no-end", "{hook}");
    assert!(page.contains("whose chain held over no line"), "{page}");

    // And a record that is gone altogether is said to be, which is more than that there is none.
    std::fs::remove_file(place.record()).unwrap();
    let (hook, page) = place.report(true);
    assert!(hook["not_read"].is_string(), "the setup: {hook}");
    assert_eq!(hook["earlier"]["gone"]["lines"], 2, "{hook}");
    assert!(
        page.contains(
            "The last report read a record that ended at line 2. It was removed or moved"
        ),
        "{page}"
    );
}
