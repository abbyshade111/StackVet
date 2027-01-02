//! Which commits the hook's record shows the tool made (backlog 0906): the lines are made as the hook makes them, in
//! a real checkout, and git is asked as a report asks it.

use super::{noted_in, only_commit_moves, was_cut};
use crate::hook_line::{HookLine, changed};
use crate::hook_record::{self, line_of, note_head};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use sv_check::git::changes::{BY_RECORD, Commit, since_with};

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

/// A checkout on `main` with one commit, a person's.
fn checkout(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-whose-commit-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    change(&dir, "app.py", "one\n");
    git(&dir, &["commit", "-qm", "a person's first commit"]);
    dir
}

fn change(app: &Path, file: &str, text: &str) {
    std::fs::write(app.join(file), text).unwrap();
    git(app, &["add", file]);
}

fn head(app: &Path) -> String {
    git(app, &["rev-parse", "HEAD"])
}

/// The line the hook writes for `command`, before it (`PreToolUse`) or after it, with its note.
fn line(app: &Path, event: &str, command: &str) -> Value {
    let handed = json!({
        "hook_event_name": event,
        "session_id": "session-one",
        "tool_name": "Bash",
        "tool_input": { "command": command },
    });
    let mut line = line_of(&handed, app, "2026-12-24T10:00:00Z", rules()).expect("a line");
    changed(&mut line, |line| note_head(line, app));
    line
}

/// The tool runs `command`: the line before it, what it does to the checkout (`does`), and the line after it.
fn runs(app: &Path, command: &str, does: impl FnOnce()) -> Vec<Value> {
    let before = line(app, "PreToolUse", command);
    does();
    vec![before, line(app, "PostToolUse", command)]
}

fn bytes(lines: &[Value]) -> Vec<u8> {
    lines
        .iter()
        .map(|l| format!("{l}\n"))
        .collect::<String>()
        .into_bytes()
}

/// The commits of `app` as a report reads them with this record, newest first.
fn read(app: &Path, lines: &[Value]) -> Vec<Commit> {
    since_with(app, None, 30, &noted_in(&bytes(lines)))
        .expect("git answers")
        .0
}

#[test]
fn a_commit_the_tool_s_command_made_counts_as_the_tool_s_though_its_message_names_none() {
    if no_git() {
        return;
    }
    let app = checkout("made");
    let persons = head(&app);
    let lines = runs(&app, "git add -A && git commit -qm 'Fix the login'", || {
        change(&app, "app.py", "two\n");
        git(&app, &["commit", "-qm", "Fix the login"]);
    });
    let tools = head(&app);
    assert_ne!(tools, persons, "the setup: the command made a commit");
    // The setup: the hook noted both, on the line before and the line after.
    assert_eq!(lines[0]["head"], json!(persons), "{}", lines[0]);
    assert_eq!(lines[1]["head"], json!(tools), "{}", lines[1]);

    let commits = read(&app, &lines);
    assert_eq!(commits.len(), 2, "{commits:?}");
    assert_eq!(commits[0].hash, tools);
    assert_eq!(commits[0].tool.as_deref(), Some(BY_RECORD));
    // Read as a tool's commit is: its files and lines.
    assert_eq!(commits[0].files, [('M', "app.py".to_owned())]);
    assert!(
        commits[0]
            .added
            .contains(&("app.py".to_owned(), "two".to_owned()))
    );
    // The person's commit is still nobody's tool's.
    assert_eq!(commits[1].hash, persons);
    assert_eq!(commits[1].tool, None);

    // Without the record, the tool's commit reads as it did before: by its message, which names none.
    let without = read(&app, &[]);
    assert!(without.iter().all(|c| c.tool.is_none()), "{without:?}");
    // And what the timeline says of it names the record, not a tool the message does not name.
    let said = crate::timeline::of_commit(&commits[0]).expect("a tool's commit");
    assert!(
        said.contains("naming no tool: the hook's record shows"),
        "{said}"
    );
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn a_person_s_commit_is_never_put_down_as_the_tool_s() {
    if no_git() {
        return;
    }
    let app = checkout("persons");
    // The setup for every case below: this very shape, with a plain commit, is counted.
    let mut counted = runs(&app, "git commit -qam ok", || {
        change(&app, "app.py", "ok\n");
        git(&app, &["commit", "-qm", "ok"]);
    });
    assert_eq!(
        read(&app, &counted)[0].tool.as_deref(),
        Some(BY_RECORD),
        "the setup"
    );
    counted.clear();

    let a_persons_commit = |text: &str| {
        change(&app, "notes.txt", text);
        git(&app, &["commit", "-qm", "a person's"]);
    };

    // The command made no commit: the two notes are the same, and name a commit that was already there.
    let nothing = runs(&app, "git commit -m 'nothing to commit'", || {});
    assert_eq!(nothing[0]["head"], nothing[1]["head"], "the setup");
    assert!(noted_in(&bytes(&nothing)).is_empty());

    // The command also asks git for something that can bring a commit in: the person's commit came by the pull.
    let pulled = runs(&app, "git pull && git commit -m fix", || {
        a_persons_commit("pulled\n")
    });
    assert_ne!(
        pulled[0]["head"], pulled[1]["head"],
        "the setup: the branch moved"
    );
    assert!(noted_in(&bytes(&pulled)).is_empty());
    assert_eq!(read(&app, &pulled)[0].tool, None);

    // The command is only a commit, and two commits came while it ran: git does not agree that the last was made
    // on top of the one before the command, so it is not counted.
    let two = runs(&app, "git commit -m fix", || {
        a_persons_commit("first\n");
        a_persons_commit("second\n");
    });
    assert_eq!(
        noted_in(&bytes(&two)).len(),
        1,
        "the setup: the record alone would count it"
    );
    assert_eq!(read(&app, &two)[0].tool, None);

    // No line before the command (a record written before the hook kept one), or one with no note.
    let mut only_after = runs(&app, "git commit -m fix", || a_persons_commit("third\n"));
    only_after.remove(0);
    assert!(noted_in(&bytes(&only_after)).is_empty());
    let mut no_note = runs(&app, "git commit -m fix", || a_persons_commit("fourth\n"));
    no_note[0].as_object_mut().unwrap().remove("head");
    assert!(noted_in(&bytes(&no_note)).is_empty());

    // The same command twice: the first was stopped with its note written, and before the second git could not
    // say. The first call's note is not the second's.
    let stopped = line(&app, "PreToolUse", "git commit -m again");
    let mut second = runs(&app, "git commit -m again", || a_persons_commit("again\n"));
    assert!(
        stopped["head"].is_string() && stopped["head"] != second[1]["head"],
        "the setup"
    );
    second[0].as_object_mut().unwrap().remove("head");
    second.insert(0, stopped);
    assert!(noted_in(&bytes(&second)).is_empty());

    // A line before another call is not this call's: another session's, and another command's.
    let mut another_session = runs(&app, "git commit -m fix", || a_persons_commit("fifth\n"));
    another_session[0]["session"] = json!("session-two");
    assert!(noted_in(&bytes(&another_session)).is_empty());
    let mut another_command = runs(&app, "git commit -m fix", || a_persons_commit("sixth\n"));
    another_command[0] = line(&app, "PreToolUse", "git commit -m other");
    another_command[0]["head"] = two[0]["head"].clone();
    assert!(noted_in(&bytes(&another_command)).is_empty());

    // A commit left running: its line has no note, and one written onto it is not taken.
    let mut left = runs(&app, "git commit -m fix", || a_persons_commit("seventh\n"));
    left[1]["left_running"] = json!(true);
    assert!(noted_in(&bytes(&left)).is_empty());
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn a_commit_made_in_place_of_another_counts_and_a_named_tool_keeps_its_name() {
    if no_git() {
        return;
    }
    let app = checkout("amend");
    change(&app, "app.py", "two\n");
    git(&app, &["commit", "-qm", "second"]);
    let replaced = head(&app);
    let amended = runs(&app, "git commit --amend -qm 'second, reworded'", || {
        git(&app, &["commit", "--amend", "-qm", "second, reworded"]);
    });
    assert_ne!(head(&app), replaced, "the setup: the commit was replaced");
    let commits = read(&app, &amended);
    assert_eq!(commits[0].tool.as_deref(), Some(BY_RECORD), "{commits:?}");

    // A commit whose message names its tool keeps that name, record or no record.
    let named = runs(&app, "git commit -qm named", || {
        change(&app, "app.py", "three\n");
        git(
            &app,
            &[
                "commit",
                "-qm",
                "named\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
            ],
        );
    });
    assert_eq!(
        noted_in(&bytes(&named)).len(),
        1,
        "the setup: the record shows it too"
    );
    let tool = read(&app, &named)[0].tool.clone().expect("a tool's commit");
    assert_ne!(tool, BY_RECORD);
    assert_eq!(read(&app, &[])[0].tool.as_deref(), Some(tool.as_str()));
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn only_a_command_whose_one_way_to_move_the_branch_is_the_commit_is_taken() {
    for command in [
        "git commit -m fix",
        "git add -A && git commit -qm 'ran git pull by hand earlier' && git push",
        "cd web && npm run build && git commit -am build",
        "GIT_AUTHOR_NAME=x git commit --amend --no-edit",
        "git status; git diff --stat; git commit -m \"x\"",
        "/usr/bin/git -c user.name=t commit -m fix",
    ] {
        assert!(only_commit_moves(command), "{command}");
    }
    for command in [
        "git pull && git commit -m fix",
        "git commit -m fix; git pull --rebase",
        "git merge feature && git commit -m merged",
        "git checkout main && git commit -m fix",
        "git switch -c topic; git commit -m fix",
        "git reset --hard origin/main; git commit --allow-empty -m x",
        "git rebase main && git commit -m fix",
        "git cherry-pick abc1234; git commit -m fix",
        "git revert HEAD --no-edit && git commit -m fix",
        // An alias, or a verb this reader does not know.
        "git sync && git commit -m fix",
        // Git somewhere other than as the command: read as git being run.
        "if git pull; then git commit -m fix; fi",
        "git commit -m \"$(git pull)\"",
        // A program that runs commands the line does not show.
        "bash -c 'git pull' && git commit -m fix",
        "sh ./release.sh && git commit -m fix",
        "eval \"$SYNC\"; git commit -m fix",
        // No verb at all.
        "git && git commit -m fix",
    ] {
        assert!(!only_commit_moves(command), "{command}");
    }
    // Cut short by the hook: what was cut could hold anything.
    let long = format!("git commit -m '{}' && git pull", "x".repeat(400));
    let kept = sv_check::text::cut_with_count(&long, 300);
    assert!(was_cut(&kept), "the setup: {kept}");
    assert!(
        only_commit_moves(&kept.replace("… (", " (")),
        "the setup: the kept part alone is taken"
    );
    assert!(!only_commit_moves(&kept));
}

#[test]
fn the_note_before_a_command_is_read_only_from_the_line_before_a_command_that_commits() {
    use crate::hook_record::{head_before_of, head_of};
    let full = "0123456789abcdef0123456789abcdef01234567";
    let before = |command: &str, head: &str| json!({ "event": hook_record::BEFORE, "tool": "Bash", "command": command, "head": head });
    assert_eq!(
        head_before_of(&HookLine::of(&before("git commit -m fix", full))),
        Some(full.to_owned())
    );
    // The reader of the note after a command does not take the one before it, and the other way about.
    assert_eq!(
        head_of(&HookLine::of(&before("git commit -m fix", full))),
        None
    );
    let after = json!({ "event": "PostToolUse", "tool": "Bash", "command": "git commit -m fix", "head": full });
    assert_eq!(
        head_of(&HookLine::of(&after)),
        Some(full.to_owned()),
        "the setup"
    );
    assert_eq!(head_before_of(&HookLine::of(&after)), None);
    // Not a command that commits, not a commit's full name, and not a command at all.
    assert_eq!(
        head_before_of(&HookLine::of(&before("git push", full))),
        None
    );
    assert_eq!(
        head_before_of(&HookLine::of(&before("git commit --dry-run", full))),
        None
    );
    assert_eq!(
        head_before_of(&HookLine::of(&before("git commit -m fix", "0123456"))),
        None
    );
    assert_eq!(
        head_before_of(&HookLine::of(&before(
            "git commit -m fix",
            "main; rm -rf /"
        ))),
        None
    );
    let wrote = json!({ "event": hook_record::BEFORE, "tool": "Write", "file": "git commit", "head": full });
    assert_eq!(head_before_of(&HookLine::of(&wrote)), None);
}

#[test]
fn a_command_of_several_lines_is_refused_when_any_line_of_it_can_move_the_branch() {
    // Backlog 0942: the line keeps a command of several lines on one, each line break a space, so the lines
    // reach the reader as one command. Every `git` in it is read, not only the first.
    let kept = |command: &str| {
        let handed = json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
                             "tool_input": { "command": command } });
        let line = line_of(&handed, Path::new("/home/someone/app"), "T1", rules()).expect("a line");
        line["command"].as_str().unwrap().to_owned()
    };
    for command in [
        "git add -A\ngit pull\ngit commit -m fix",
        "git status\ngit commit -m fix\ngit reset --hard origin/main",
        "git add -A\ngit commit -m fix\ngit checkout main",
    ] {
        let copy = kept(command);
        assert!(!copy.contains('\n'), "the setup: on one line: {copy}");
        assert!(!only_commit_moves(&copy), "{copy}");
    }
    // The control: the same with nothing that moves the branch but the commit is still taken.
    let copy = kept("git add -A\ngit commit -m fix\ngit push origin main");
    assert_eq!(copy, "git add -A git commit -m fix git push origin main");
    assert!(only_commit_moves(&copy));
}
