//! `sv hook-record`, run as Claude Code's hook runs it, after a `git push` written so that its command ends without
//! an error whatever the push did (backlog 0861; ADR-122, Later, 26 December 2026), on a real checkout with a remote
//! kept beside it: the line holds the commit the folder stands at and whether one of the folder's notes of a
//! remote's branch holds it; any other command's line is as it always was; and a program the app's repository names
//! is not run (ADR-032).

use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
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
    scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    home: PathBuf,
}

impl Place {
    /// An app that is a checkout on `main` with one commit, an empty repository beside it that it calls `origin`,
    /// and a home for the record.
    fn checkout(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hook-push-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&scratch).ok();
        let (app, home, remote) = (
            scratch.join("app"),
            scratch.join("home"),
            scratch.join("remote.git"),
        );
        for dir in [&app, &home, &remote] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let app = app.canonical().unwrap();
        git(&remote, &["init", "-q", "--bare", "-b", "main"]);
        git(&app, &["init", "-q", "-b", "main"]);
        std::fs::write(app.join("app.py"), "one\n").unwrap();
        git(&app, &["add", "app.py"]);
        git(&app, &["commit", "-qm", "one"]);
        git(&app, &["remote", "add", "origin", remote.to_str().unwrap()]);
        Place { scratch, app, home }
    }

    /// Hands the hook a command at `event`, as Claude Code does, and returns how `sv hook-record` ended.
    fn handed(&self, event: &str, command: &str) -> Output {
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
        out
    }

    fn record(&self) -> PathBuf {
        let kept: Vec<_> = std::fs::read_dir(self.home.join("state/stackvet/hook-records"))
            .expect("the record is outside the app")
            .flatten()
            .collect();
        assert_eq!(kept.len(), 1, "one record for the one app");
        kept[0].path()
    }

    /// The record's lines, oldest first.
    fn lines(&self) -> Vec<Value> {
        std::fs::read_to_string(self.record())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }
}

const PIPED: &str = "git push origin main 2>&1 | tail -3";

#[test]
fn after_a_push_that_hides_its_result_the_line_says_whether_a_remotes_note_holds_the_commit() {
    if no_git() {
        return;
    }
    let place = Place::checkout("noted");
    let head = git(&place.app, &["rev-parse", "HEAD"]);
    // Handed the command with nothing pushed, as after a push that was refused.
    place.handed("PostToolUse", PIPED);
    // The push lands, and the hook is handed the same command again.
    git(&place.app, &["push", "-q", "origin", "main"]);
    place.handed("PostToolUse", PIPED);
    // A push whose ending is its own, the line before a hidden one, one that failed, and another command.
    place.handed("PostToolUse", "git push origin main");
    place.handed("PreToolUse", PIPED);
    place.handed("PostToolUseFailure", PIPED);
    place.handed("PostToolUse", "ls | tail -3");

    let lines = place.lines();
    assert_eq!(lines.len(), 6);
    let noted: Vec<(&Value, &Value, &Value)> = lines
        .iter()
        .map(|l| (&l["hides_push"], &l["head"], &l["remote_holds_head"]))
        .collect();
    let (piped, none) = (json!("piped"), Value::Null);
    let head = json!(head);
    assert_eq!(
        noted,
        [
            (&piped, &head, &json!(false)),
            (&piped, &head, &json!(true)),
            (&none, &none, &none),
            (&none, &none, &none),
            (&piped, &none, &none),
            (&none, &none, &none),
        ]
    );
    // Only those were added: the noted line holds what any command's does, and the three things more.
    let names =
        |line: &Value| -> Vec<String> { line.as_object().unwrap().keys().cloned().collect() };
    let mut with = names(&lines[1]);
    with.retain(|name| !["hides_push", "head", "remote_holds_head"].contains(&name.as_str()));
    assert_eq!(with, names(&lines[2]));
    // The record still checks out, the notes under its chain: six lines, five of them commands that ran.
    let seen = sv_cli::hook_record::read(&place.record(), None);
    assert_eq!((seen.commands, seen.chained, seen.broken_at), (5, 6, None));
}

#[cfg(unix)]
#[test]
fn a_program_the_app_s_repository_names_is_not_run_when_the_hook_asks_about_the_remote() {
    if no_git() {
        return;
    }
    let place = Place::checkout("planted");
    let head = git(&place.app, &["rev-parse", "HEAD"]);
    git(&place.app, &["push", "-q", "origin", "main"]);
    let mark = place.scratch.join("ran");
    // Set last, so the setup itself never runs it. The app's folder is one the AI coding tool can write, so its
    // repository's settings are the tool's to set.
    let program = format!("touch '{}'; false", mark.display());
    git(&place.app, &["config", "core.fsmonitor", &program]);
    place.handed("PostToolUse", PIPED);
    let line = &place.lines()[0];
    // The setup: git was asked, and answered.
    assert_eq!(
        (&line["head"], &line["remote_holds_head"]),
        (&json!(head), &json!(true)),
        "{line}"
    );
    assert!(
        !mark.exists(),
        "the hook's git ran the program the repository named"
    );
    // The control: plain git does run it, so the setup is the attack.
    let status = Command::new("git")
        .arg("-C")
        .arg(&place.app)
        .arg("status")
        .output()
        .unwrap();
    assert!(status.status.success());
    assert!(
        mark.exists(),
        "plain git did not run the planted program, so this proves nothing"
    );
}

#[test]
fn the_person_is_told_that_the_hook_asks_git_about_the_remotes_note_before_they_add_it() {
    let place = Place::checkout_or_plain("told");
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
            "After a `git push` written so that the command ends without an error whatever the push did (piped \
             into another command, say), it also asks git whether one of this folder's notes of a remote's branch \
             holds that commit, and keeps a yes or a no; it asks no remote."
        ),
        "{told}"
    );
}

impl Place {
    /// A plain folder and a home: enough to ask `sv connect` what it would add, with or without git here.
    fn checkout_or_plain(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hook-push-{name}-{}",
            std::process::id()
        ));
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
}
