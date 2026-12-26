//! `sv hook-record`, run as Claude Code's hook runs it, handed a command of several lines (backlog 0942; ADR-122,
//! Later, 26 December 2026, the second), on a real checkout: the lines before and after the command say which of
//! its tests, a commit, and a push it runs, read from the command whole; the commit on a later line gets the note
//! of where the folder stands; and the record's own reading counts the test run.

use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sv_frameworks::paths::Canonical;

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup"
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

struct Place {
    _scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    home: PathBuf,
}

impl Place {
    /// An app that is a checkout on `main` with one commit, and a home for the record.
    fn checkout(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hook-runs-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&scratch).ok();
        let (app, home) = (scratch.join("app"), scratch.join("home"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let app = app.canonical().unwrap();
        git(&app, &["init", "-q", "-b", "main"]);
        std::fs::write(app.join("app.py"), "one\n").unwrap();
        git(&app, &["add", "app.py"]);
        git(&app, &["commit", "-qm", "one"]);
        Place {
            _scratch: scratch,
            app,
            home,
        }
    }

    /// Hands the hook a command at `event`, as Claude Code does.
    fn handed(&self, event: &str, command: &str) {
        let input = json!({
            "hook_event_name": event,
            "session_id": "session-one",
            "tool_name": "Bash",
            "tool_input": { "command": command },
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
            .write_all(input.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success() && out.stdout.is_empty(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn record(&self) -> PathBuf {
        let kept: Vec<_> = std::fs::read_dir(self.home.join("state/stackvet/hook-records"))
            .expect("the record is outside the app")
            .flatten()
            .collect();
        assert_eq!(kept.len(), 1, "one record for the one app");
        kept[0].path()
    }

    fn lines(&self) -> Vec<Value> {
        std::fs::read_to_string(self.record())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }
}

#[test]
fn a_command_of_several_lines_is_read_whole_for_what_it_runs() {
    if no_git() {
        return;
    }
    let place = Place::checkout("whole");
    let first = git(&place.app, &["rev-parse", "HEAD"]);
    let command = "cd .\npytest -q\ngit add -A\ngit commit -qm two";
    place.handed("PreToolUse", command);
    // The tool's command commits, and the hook is handed the same command after it.
    std::fs::write(place.app.join("app.py"), "two\n").unwrap();
    git(&place.app, &["commit", "-qam", "two"]);
    let second = git(&place.app, &["rev-parse", "HEAD"]);
    assert_ne!(first, second, "the setup: the branch moved");
    place.handed("PostToolUse", command);
    place.handed("PostToolUse", "ls\ncat app.py");

    let lines = place.lines();
    assert_eq!(lines.len(), 3);
    // The setup: the line's own copy of the command is on one line, where it reads as one `cd`.
    assert_eq!(
        lines[0]["command"],
        json!("cd . pytest -q git add -A git commit -qm two")
    );
    let runs: Vec<&Value> = lines.iter().map(|line| &line["runs"]).collect();
    assert_eq!(
        runs,
        [
            &json!(["tests", "commit"]),
            &json!(["tests", "commit"]),
            &json!([])
        ]
    );
    // The commit on a later line is noted before the command and after it, as one on the first line is.
    let heads: Vec<&Value> = lines.iter().map(|line| &line["head"]).collect();
    assert_eq!(heads, [&json!(first), &json!(second), &Value::Null]);
    // The record's own reading counts the test run, and the record still checks out.
    let seen = sv_cli::hook_record::read(&place.record(), None);
    assert_eq!(
        (seen.commands, seen.tests, seen.chained, seen.broken_at),
        (2, 1, 3, None)
    );
}
