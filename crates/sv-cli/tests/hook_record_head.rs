//! `sv hook-record`, run as Claude Code's hook runs it, on an app that is a real git checkout (backlog 0777; ADR-122,
//! Later, 10 December 2026): after a command that commits, the line it writes holds the commit the app's folder
//! stands at; for any other command, and where git cannot say, the line is as it always was and the hook still
//! ends well; and a program the app's repository names is not run.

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
    /// An app's folder, empty, and a home for the record.
    fn new(name: &str) -> Place {
        let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hook-head-{name}-{}",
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

    /// The same, with the app a checkout on `main` holding one commit.
    fn checkout(name: &str) -> Place {
        let place = Place::new(name);
        git(&place.app, &["init", "-q", "-b", "main"]);
        std::fs::write(place.app.join("app.py"), "one\n").unwrap();
        git(&place.app, &["add", "app.py"]);
        git(&place.app, &["commit", "-qm", "one"]);
        place
    }

    /// Hands the hook a command the tool ran, as Claude Code does, and returns how `sv hook-record` ended.
    fn handed(&self, command: &str, failed: bool) -> Output {
        self.handed_at(
            if failed {
                "PostToolUseFailure"
            } else {
                "PostToolUse"
            },
            command,
        )
    }

    /// The same, for any of the events Claude Code hands a hook about a command.
    fn handed_at(&self, event: &str, command: &str) -> Output {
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
        child.wait_with_output().unwrap()
    }

    /// The record's lines, oldest first.
    fn lines(&self) -> Vec<Value> {
        let records = self.home.join("state/stackvet/hook-records");
        let kept: Vec<_> = std::fs::read_dir(&records)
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

fn ended_well(out: &Output) {
    assert!(
        out.status.success() && out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn after_a_command_that_commits_the_line_holds_the_commit_the_folder_stands_at() {
    if no_git() {
        return;
    }
    let place = Place::checkout("noted");
    let first = git(&place.app, &["rev-parse", "HEAD"]);
    ended_well(&place.handed("pytest -q", false));
    ended_well(&place.handed("git commit -qm one", false));
    // The tool commits again, and the hook is handed that command.
    std::fs::write(place.app.join("app.py"), "two\n").unwrap();
    git(&place.app, &["commit", "-qam", "two"]);
    let second = git(&place.app, &["rev-parse", "HEAD"]);
    assert_ne!(first, second, "the setup: the branch moved");
    ended_well(&place.handed("git add -A && git commit -qam two", false));
    // A commit with nothing to commit fails, and the branch stands where it stood.
    ended_well(&place.handed("git commit -m nothing", true));
    ended_well(&place.handed("git push origin main", false));

    let lines = place.lines();
    assert_eq!(lines.len(), 5);
    let heads: Vec<&Value> = lines.iter().map(|line| &line["head"]).collect();
    assert_eq!(
        heads,
        [
            &Value::Null,
            &json!(first),
            &json!(second),
            &json!(second),
            &Value::Null
        ]
    );
    // Only the commit's name was added: the line of a command that commits holds what any command's does, and
    // that one thing more.
    let names =
        |line: &Value| -> Vec<String> { line.as_object().unwrap().keys().cloned().collect() };
    let mut with = names(&lines[1]);
    with.retain(|name| name != "head");
    assert_eq!(with, names(&lines[0]));
    // The record still checks out, the note under its chain: `sv report` reads it as whole.
    let seen = sv_cli::hook_record::read(
        &std::fs::read_dir(place.home.join("state/stackvet/hook-records"))
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path(),
        None,
    );
    assert_eq!((seen.commands, seen.chained, seen.broken_at), (5, 5, None));
}

#[test]
fn where_git_cannot_say_the_hook_still_ends_well_and_the_line_is_as_it_always_was() {
    if no_git() {
        return;
    }
    // Not a checkout.
    let plain = Place::new("plain");
    std::fs::write(plain.app.join("app.py"), "one\n").unwrap();
    // A checkout with no commit yet.
    let unborn = Place::new("unborn");
    git(&unborn.app, &["init", "-q", "-b", "main"]);
    // Git looks in the folders above too, so the first holds only where none of them is a checkout.
    let above = Command::new("git")
        .arg("-C")
        .arg(&plain.app)
        .args(["rev-parse", "--git-dir"])
        .output()
        .is_ok_and(|o| o.status.success());
    let places = if above {
        println!(
            "the temporary folder is inside a git checkout; only the checkout with no commit is tried"
        );
        vec![&unborn]
    } else {
        vec![&plain, &unborn]
    };
    for place in places {
        ended_well(&place.handed("git commit -m fix", false));
        let lines = place.lines();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["command"], "git commit -m fix");
        assert!(lines[0].get("head").is_none(), "{}", lines[0]);
    }
}

#[cfg(unix)]
#[test]
fn a_program_the_app_s_repository_names_is_not_run_by_the_hook() {
    if no_git() {
        return;
    }
    let place = Place::checkout("planted");
    let head = git(&place.app, &["rev-parse", "HEAD"]);
    let mark = place.scratch.join("ran");
    // Set last, so the setup itself never runs it. The app's folder is one the AI coding tool can write, so its
    // repository's settings are the tool's to set.
    let program = format!("touch '{}'; false", mark.display());
    git(&place.app, &["config", "core.fsmonitor", &program]);
    ended_well(&place.handed("git commit -m fix", false));
    assert_eq!(place.lines()[0]["head"], json!(head));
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
fn the_person_is_told_that_the_hook_asks_git_before_they_add_it() {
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
            "Before and after a command that runs `git commit` it asks git which commit this folder stands at, and \
             keeps that commit's name; it fetches nothing."
        ),
        "{told}"
    );
}

#[test]
fn before_a_command_that_commits_the_line_holds_the_commit_the_folder_stood_at() {
    // Backlog 0906: with the note after the command, a reader can tell a commit the command made from one that was
    // already there.
    if no_git() {
        return;
    }
    let place = Place::checkout("before");
    let first = git(&place.app, &["rev-parse", "HEAD"]);
    ended_well(&place.handed_at("PreToolUse", "git commit -qam two"));
    std::fs::write(place.app.join("app.py"), "two\n").unwrap();
    git(&place.app, &["commit", "-qam", "two"]);
    let second = git(&place.app, &["rev-parse", "HEAD"]);
    assert_ne!(first, second, "the setup: the branch moved");
    ended_well(&place.handed("git commit -qam two", false));
    // A command that does not commit gets no note before it either.
    ended_well(&place.handed_at("PreToolUse", "pytest -q"));
    ended_well(&place.handed_at("PreToolUse", "git push origin main"));

    let lines = place.lines();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0]["event"], json!("Before"), "{}", lines[0]);
    let heads: Vec<&Value> = lines.iter().map(|line| &line["head"]).collect();
    assert_eq!(
        heads,
        [&json!(first), &json!(second), &Value::Null, &Value::Null]
    );
    // The two lines of the one call can be set side by side: the same fingerprint, and nothing else differs but the
    // time, the event, and the note.
    assert_eq!(lines[0]["print"], lines[1]["print"]);
    assert_eq!(lines[0]["command"], lines[1]["command"]);
}
