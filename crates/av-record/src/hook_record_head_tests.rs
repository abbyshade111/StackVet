//! After a command that commits, the hook notes the commit the app's folder stands at (backlog 0777; ADR-122, Later,
//! 10 December 2026): which lines get the note, what it is, what happens when git cannot say, and what a reader
//! takes for a note.

use crate::hook_line::{HookLine, changed};
use crate::hook_record::{self, commits, head_of, line_of, note_head};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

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

fn fresh(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-hook-head-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A checkout on `main` with one commit. Returns it and the commit's full name.
fn checkout(name: &str) -> (sv_frameworks::scratch::Scratch, String) {
    let dir = fresh(name);
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("app.py"), "one\n").unwrap();
    git(&dir, &["add", "app.py"]);
    git(&dir, &["commit", "-qm", "one"]);
    let head = git(&dir, &["rev-parse", "HEAD"]);
    (dir, head)
}

/// The line the hook makes for a call, as `sv hook-record` makes it before the note.
fn line(app: &Path, event: &str, tool: &str, input: Value) -> Value {
    let handed = json!({
        "hook_event_name": event,
        "session_id": "session-one",
        "tool_name": tool,
        "tool_input": input,
    });
    line_of(&handed, app, "2026-12-10T10:00:00Z", rules()).expect("the hook writes a line for this")
}

fn ran(app: &Path, command: &str) -> Value {
    line(app, "PostToolUse", "Bash", json!({ "command": command }))
}

#[test]
fn a_command_that_commits_is_one_the_claim_reader_s_rule_reads_as_git_commit() {
    let app = Path::new("/work/app");
    for command in [
        "git commit -m fix",
        "git add -A && git commit -qm fix && git push",
        "git -C /work/app commit -m fix",
        "GIT_AUTHOR_NAME=x git commit --amend --no-edit",
    ] {
        assert!(commits(&HookLine::of(&ran(app, command))), "{command}");
        // As the reader reads it: the two never part.
        assert!(crate::claims::runs_git(command, "commit"), "{command}");
    }
    // Failed, and in PowerShell: still a command that commits.
    for (event, tool) in [
        ("PostToolUseFailure", "Bash"),
        ("PostToolUse", "PowerShell"),
    ] {
        assert!(commits(&HookLine::of(&line(
            app,
            event,
            tool,
            json!({ "command": "git commit -m fix" })
        ))));
    }
    for command in [
        "git push origin main",
        "git status",
        "echo git commit",
        "git commit --dry-run",
        "pytest -q",
        "git log --grep commit",
    ] {
        assert!(!commits(&HookLine::of(&ran(app, command))), "{command}");
    }
    // A file the tool's editor wrote, though its name says commit.
    let wrote = line(
        app,
        "PostToolUse",
        "Write",
        json!({ "file_path": "/work/app/git commit" }),
    );
    assert!(!commits(&HookLine::of(&wrote)), "{wrote}");
    // A line that only looks like one: an asking, and a line with no tool.
    let asked =
        json!({ "event": hook_record::ASKED, "tool": "Bash", "command": "git commit -m fix" });
    assert!(!commits(&HookLine::of(&asked)));
    let no_tool = json!({ "event": "PostToolUse", "command": "git commit -m fix" });
    assert!(!commits(&HookLine::of(&no_tool)));
}

#[test]
fn the_line_of_a_command_that_commits_gains_the_commit_s_full_name_and_nothing_else() {
    if no_git() {
        return;
    }
    let (app, head) = checkout("noted");
    assert_eq!(head.len(), 40, "the setup: {head}");
    let before = ran(&app, "git commit -m fix");
    let mut after = before.clone();
    changed(&mut after, |line| note_head(line, &app));
    assert_eq!(after["head"], json!(head));
    // Nothing else on the line changed, and nothing else was added.
    let mut without = after.clone();
    without.as_object_mut().unwrap().remove("head");
    assert_eq!(without, before);
    assert_eq!(head_of(&HookLine::of(&after)), Some(head.clone()));

    // One that failed is noted too: where the branch stood is worth as much.
    let mut failed = line(
        &app,
        "PostToolUseFailure",
        "Bash",
        json!({ "command": "git commit -m fix" }),
    );
    changed(&mut failed, |line| note_head(line, &app));
    assert_eq!(failed["head"], json!(head));

    // The branch moves, and the next note is the new commit.
    std::fs::write(app.join("app.py"), "two\n").unwrap();
    git(&app, &["commit", "-qam", "two"]);
    let moved = git(&app, &["rev-parse", "HEAD"]);
    assert_ne!(moved, head);
    let mut next = ran(&app, "git commit -qam two");
    changed(&mut next, |line| note_head(line, &app));
    assert_eq!(next["head"], json!(moved));
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn a_commit_left_running_in_the_background_gains_no_note_though_git_could_answer() {
    // Backlog 0797: the hook runs when such a command is started, so the commit may not be made yet, and a note
    // of where the branch stood would be read as the commit it made.
    if no_git() {
        return;
    }
    let (app, head) = checkout("left-running");
    let mut ended = ran(&app, "git commit -m fix");
    changed(&mut ended, |line| note_head(line, &app));
    assert_eq!(ended["head"], json!(head), "the setup: git can answer here");

    let handed = json!({
        "hook_event_name": "PostToolUse",
        "session_id": "session-one",
        "tool_name": "Bash",
        "tool_input": { "command": "git commit -m fix", "run_in_background": true },
        "tool_response": { "backgroundTaskId": "b1" },
    });
    let mut left = line_of(&handed, &app, "2026-12-10T10:00:00Z", rules()).expect("a line");
    assert_eq!(left["left_running"], json!(true), "the setup");
    let before = left.clone();
    changed(&mut left, |line| note_head(line, &app));
    assert_eq!(left, before, "nothing was added");
    assert_eq!(head_of(&HookLine::of(&left)), None);
    // A note someone wrote onto such a line is still only text: a reader takes it as the line gives it.
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn no_other_line_gains_a_note_though_git_could_answer() {
    if no_git() {
        return;
    }
    let (app, head) = checkout("others");
    // The setup: for a command that commits, in this very folder, git answers.
    let mut commit = ran(&app, "git commit -m fix");
    changed(&mut commit, |line| note_head(line, &app));
    assert_eq!(commit["head"], json!(head));

    let handed_stop = json!({
        "hook_event_name": "Stop",
        "session_id": "session-one",
        "last_assistant_message": "All tests pass.",
    });
    let others = [
        ran(&app, "git push origin main"),
        ran(&app, "pytest -q"),
        ran(&app, "git commit --dry-run"),
        line(
            &app,
            "PostToolUse",
            "Edit",
            json!({ "file_path": app.join("app.py") }),
        ),
        line_of(&handed_stop, &app, "2026-12-10T10:00:00Z", rules()).expect("a line"),
    ];
    for before in others {
        let mut after = before.clone();
        changed(&mut after, |line| note_head(line, &app));
        assert_eq!(after, before);
    }
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn when_git_cannot_say_the_line_is_left_exactly_as_it_was() {
    if no_git() {
        return;
    }
    // No commit yet.
    let unborn = fresh("unborn");
    git(&unborn, &["init", "-q", "-b", "main"]);
    // Not a checkout.
    let plain = fresh("plain");
    std::fs::write(plain.join("app.py"), "one\n").unwrap();
    // Not there at all.
    let nowhere = sv_frameworks::scratch::Scratch::unmade("av-hook-head-no-such-folder");
    // Git looks in the folders above too, so the last two hold only where none of them is a checkout.
    let above = Command::new("git")
        .arg("-C")
        .arg(&plain)
        .args(["rev-parse", "--git-dir"])
        .output()
        .is_ok_and(|o| o.status.success());
    let apps = if above {
        println!(
            "the temporary folder is inside a git checkout; only the checkout with no commit is tried"
        );
        vec![&unborn]
    } else {
        vec![&unborn, &plain, &nowhere]
    };
    for app in apps {
        let before = ran(app, "git commit -m fix");
        let mut after = before.clone();
        changed(&mut after, |line| note_head(line, app));
        assert_eq!(after, before, "{}", app.display());
        assert_eq!(head_of(&HookLine::of(&after)), None);
    }
    std::fs::remove_dir_all(&unborn).ok();
    std::fs::remove_dir_all(&plain).ok();
}

#[test]
fn a_reader_takes_a_note_only_from_a_command_that_commits_and_only_a_commit_s_full_name() {
    let app = Path::new("/work/app");
    let forty = "8c697975dc320819e662fe3315af49f3dc189a72";
    let sixty_four = "8c697975dc320819e662fe3315af49f3dc189a728c697975dc320819e662fe33";
    let noted = |command: &str, head: Value| {
        let mut line = ran(app, command);
        line["head"] = head;
        head_of(&HookLine::of(&line))
    };
    assert_eq!(
        noted("git commit -m fix", json!(forty)),
        Some(forty.to_owned())
    );
    assert_eq!(
        noted("git commit -m fix", json!(sixty_four)),
        Some(sixty_four.to_owned())
    );
    for not_a_name in [
        json!(&forty[..39]),
        json!(format!("{forty}0")),
        json!(forty.to_uppercase()),
        json!(format!("{}g", &forty[..39])),
        json!(format!("{} ", &forty[..39])),
        json!("HEAD"),
        json!(""),
        json!(null),
        json!(7),
        json!([forty]),
    ] {
        assert_eq!(
            noted("git commit -m fix", not_a_name.clone()),
            None,
            "{not_a_name}"
        );
    }
    // A full name on a line that is not a command that commits is not a note.
    for command in ["pytest -q", "git push origin main", "echo git commit"] {
        assert_eq!(noted(command, json!(forty)), None, "{command}");
    }
}

#[test]
fn a_line_with_a_note_is_chained_like_any_other_and_the_record_still_checks_out() {
    if no_git() {
        return;
    }
    let (app, head) = checkout("chained");
    let records = fresh("chained-record");
    let record = records.join("hook.jsonl");
    let mut commit = ran(&app, "git commit -m fix");
    changed(&mut commit, |line| note_head(line, &app));
    for line in [ran(&app, "pytest -q"), commit, ran(&app, "git status")] {
        hook_record::append(&record, line).expect("the line is written");
    }
    let seen = hook_record::read(&record, None);
    assert_eq!(seen.not_read, None);
    assert_eq!((seen.commands, seen.chained, seen.broken_at), (3, 3, None));
    let text = std::fs::read_to_string(&record).unwrap();
    assert_eq!(text.matches(&head).count(), 1, "{text}");

    // The note is under the chain: changed afterwards, the record no longer checks out at that line.
    let other = "0".repeat(40);
    std::fs::write(&record, text.replace(&head, &other)).unwrap();
    let seen = hook_record::read(&record, None);
    assert_eq!(seen.broken_at, Some(2), "{seen:?}");
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(record.parent().unwrap()).ok();
}
