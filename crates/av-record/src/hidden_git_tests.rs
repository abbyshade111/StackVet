//! A `git push` or a `git commit` whose command hides how it went (backlog 0861): what the hook writes on the line,
//! what it notes in a real checkout with a real remote beside it, and what a reader takes from the two.

use super::{Hidden, Shown};
use crate::hook_line::{HookLine, changed};
use crate::hook_record::{
    Hides, hides_git_result, line_of, note_head, note_remote, remote_note_of,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// Commands whose push ends as the command does.
const SHOWN: &[&str] = &[
    "git push",
    "git push origin main",
    "cd app && git push -u origin work",
    "git add -A && git commit -m fix && git push",
    "git push > push.log 2>&1",
    // The second push's ending is the command's, whatever became of the first.
    "git push origin a | tail -3; git push origin b",
    // Still fails when the push does.
    "git push || exit 1",
    "git push || false",
    // What the shell was told first is kept to.
    "set -e; git push; echo done",
    "set -o pipefail; git push 2>&1 | tail -3",
    // The tests' result is hidden here, and the push's is not.
    "npm test | tail -3; git push",
];

/// Commands that push and end without an error whatever the push did, with a word of the reason.
const HIDDEN: &[(&str, &str)] = &[
    ("git push 2>&1 | tail -3", "`|`"),
    ("git push -u origin work 2>&1 | tail -5", "`|`"),
    ("cd app && git push |& tee push.log", "`|`"),
    ("git push || true", "`||`"),
    ("git push || echo 'push failed'", "`||`"),
    ("git push; echo done", "another command ran after it"),
    (
        "git push origin main\ngit log --oneline -1",
        "another command ran after it",
    ),
    ("git push &", "background"),
    ("echo \"$(git push 2>&1)\"", "`$( )`"),
    ("git commit -m fix && git push | tail -2", "`|`"),
];

#[test]
fn a_push_whose_own_ending_is_the_commands_hides_nothing() {
    for command in SHOWN {
        assert!(
            crate::claims::runs_git(command, "push"),
            "the setup: {command} pushes"
        );
        assert_eq!(hides_git_result(command, "push"), None, "{command}");
    }
}

#[test]
fn a_push_piped_on_or_followed_whatever_it_did_hides_how_it_went() {
    for (command, word) in HIDDEN {
        assert!(
            crate::claims::runs_git(command, "push"),
            "the setup: {command} pushes"
        );
        let why = hides_git_result(command, "push").map(Hides::why_git);
        assert!(
            why.is_some_and(|why| why.contains(word)),
            "{command}: {why:?}"
        );
    }
}

#[test]
fn each_of_a_commands_three_is_read_by_itself() {
    // The commit is followed whatever it did; the push is the command's own ending; no tests run.
    let command = "git commit -m fix; git push";
    assert_eq!(hides_git_result(command, "commit"), Some(Hides::Followed));
    assert_eq!(hides_git_result(command, "push"), None);
    // A command that runs neither hides neither, whatever else it pipes.
    for command in [
        "ls | tail -3",
        "echo 'git push | tail'",
        "git commit -m 'note: git push | tail -3 hides it'",
        "git push --dry-run | tail -3",
    ] {
        assert_eq!(hides_git_result(command, "push"), None, "{command}");
    }
    // The words for `||` do not speak of tests.
    assert!(!Hides::OrElse.why_git().contains("tests"));
    assert!(Hides::OrElse.why().contains("tests"));
}

fn handed(event: &str, command: &str) -> Value {
    json!({ "hook_event_name": event, "session_id": "s1", "tool_name": "Bash",
            "tool_input": { "command": command },
            "tool_response": { "stdout": "", "stderr": "", "interrupted": false } })
}

#[test]
fn the_hook_writes_one_word_in_a_field_for_each_and_nothing_for_a_command_that_hides_nothing() {
    let app = Path::new("/home/someone/app");
    let line = |command: &str| {
        line_of(&handed("PostToolUse", command), app, "T1", rules()).expect("a line")
    };
    let piped = line("git commit -m fix; git push 2>&1 | tail -3");
    assert_eq!(piped["hides_push"], json!("piped"), "{piped}");
    assert_eq!(piped["hides_commit"], json!("followed"), "{piped}");
    assert!(piped["hides_result"].is_null(), "{piped}");
    // Past an `&&` the `|` is the push's own: a commit that fails still fails the command.
    let chained = line("git add -A && git commit -m fix && git push 2>&1 | tail -3");
    assert_eq!(chained["hides_push"], json!("piped"), "{chained}");
    assert!(chained["hides_commit"].is_null(), "{chained}");
    let plain = line("git add -A && git commit -m fix && git push");
    for field in ["hides_push", "hides_commit", "hides_result"] {
        assert!(plain[field].is_null(), "{field}: {plain}");
    }
    // The command is read whole: on the line it is cut to 300 characters, where the `|` is gone.
    let long = format!("git push origin {} 2>&1 | tail -3", "b".repeat(400));
    let cut = line(&long);
    assert!(
        !cut["command"].as_str().unwrap().contains('|'),
        "the setup: the line's copy of the command lost its pipe: {cut}"
    );
    assert_eq!(cut["hides_push"], json!("piped"));
    // A reader takes the hook's word first, and only one of the six words.
    assert_eq!(
        Hides::of_git(&HookLine::of(&cut), "push"),
        Some(Hides::Piped)
    );
    let mut odd = cut.clone();
    odd["hides_push"] = json!("it went fine, trust me");
    assert_eq!(Hides::of_git(&HookLine::of(&odd), "push"), None);
    // A record from before the field is read by the command its line keeps.
    let old = json!({ "event": "PostToolUse", "tool": "Bash", "command": "git push || true" });
    assert_eq!(
        Hides::of_git(&HookLine::of(&old), "push"),
        Some(Hides::OrElse)
    );
    assert_eq!(Hides::of_git(&HookLine::of(&old), "commit"), None);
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
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A checkout on `main` with one commit, and beside it an empty repository it calls `origin`. Nothing is pushed.
fn checkout(name: &str) -> (sv_frameworks::scratch::Scratch, PathBuf) {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-hidden-git-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    let (app, remote) = (dir.join("app"), dir.join("remote.git"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(&app, &["init", "-q", "-b", "main"]);
    commit(&app, "one\n");
    git(&app, &["remote", "add", "origin", remote.to_str().unwrap()]);
    (dir, app)
}

fn commit(app: &Path, text: &str) -> String {
    std::fs::write(app.join("app.py"), text).unwrap();
    git(app, &["add", "app.py"]);
    git(app, &["commit", "-qm", "a change"]);
    git(app, &["rev-parse", "HEAD"])
}

/// The line the hook writes for `command` at `event`, with its notes, as `sv hook-record` makes it.
fn line(app: &Path, event: &str, command: &str) -> Value {
    let mut line = line_of(
        &handed(event, command),
        app,
        "2026-12-26T10:00:00Z",
        rules(),
    )
    .expect("a line");
    changed(&mut line, |line| note_head(line, app));
    changed(&mut line, |line| note_remote(line, app));
    line
}

const PIPED: &str = "git push origin main 2>&1 | tail -3";

#[test]
fn after_a_hidden_push_the_hook_notes_whether_a_remotes_note_holds_the_folders_commit() {
    if no_git() {
        return;
    }
    let (_dir, app) = checkout("noted");
    let first = git(&app, &["rev-parse", "HEAD"]);
    // The hook is handed the command, and nothing was pushed: what a push that was refused leaves.
    let refused = line(&app, "PostToolUse", PIPED);
    assert_eq!(
        refused["hides_push"],
        json!("piped"),
        "the setup: {refused}"
    );
    assert_eq!(
        remote_note_of(&HookLine::of(&refused)),
        Some((first.clone(), false))
    );
    // The push lands: git itself writes the folder's note of the remote's branch.
    git(&app, &["push", "-q", "origin", "main"]);
    let landed = line(&app, "PostToolUse", PIPED);
    assert_eq!(
        remote_note_of(&HookLine::of(&landed)),
        Some((first.clone(), true))
    );
    // A commit made since is not on the remote, whatever the earlier push did.
    let second = commit(&app, "two\n");
    assert_ne!(first, second, "the setup: the branch moved");
    let behind = line(&app, "PostToolUse", PIPED);
    assert_eq!(
        remote_note_of(&HookLine::of(&behind)),
        Some((second, false))
    );

    // What a reader takes from each.
    let shown = |line: &Value| {
        Hidden::of_push(&HookLine::of(line))
            .expect("a hidden push")
            .shown
    };
    assert!(matches!(shown(&refused), Shown::RemoteLacks { .. }));
    assert!(matches!(shown(&landed), Shown::RemoteHolds { .. }));
    assert!(Hidden::of_push(&HookLine::of(&landed)).unwrap().borne_out());
    assert!(
        !Hidden::of_push(&HookLine::of(&refused))
            .unwrap()
            .borne_out()
    );
    assert!(!Hidden::of_push(&HookLine::of(&behind)).unwrap().borne_out());
}

#[test]
fn git_is_asked_only_after_a_hidden_push_that_was_not_left_running_and_did_not_fail() {
    if no_git() {
        return;
    }
    let (_dir, app) = checkout("only-then");
    git(&app, &["push", "-q", "origin", "main"]);
    // The control: this is a folder where the note would be a yes.
    assert!(
        remote_note_of(&HookLine::of(&line(&app, "PostToolUse", PIPED)))
            .is_some_and(|(_, held)| held)
    );
    let unnoted = |line: &Value| line["remote_holds_head"].is_null() && line["head"].is_null();
    // Its ending is its own: nothing more is needed, and nothing is asked.
    assert!(unnoted(&line(&app, "PostToolUse", "git push origin main")));
    // Before the command, and after one that failed.
    assert!(unnoted(&line(&app, "PreToolUse", PIPED)));
    assert!(unnoted(&line(&app, "PostToolUseFailure", PIPED)));
    // Left running: it may not have pushed yet when the hook looked.
    let mut running = line_of(&handed("PostToolUse", PIPED), &app, "T1", rules()).unwrap();
    running["left_running"] = json!(true);
    changed(&mut running, |line| note_remote(line, &app));
    assert!(unnoted(&running), "{running}");
    // Not a command at all.
    let mut other =
        json!({ "event": "PostToolUse", "tool": "Edit", "file": "app.py", "hides_push": "piped" });
    changed(&mut other, |line| note_remote(line, &app));
    assert!(unnoted(&other), "{other}");
}

#[test]
fn where_git_cannot_say_the_line_is_left_as_it_was() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-hidden-git-plain-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let before = line_of(&handed("PostToolUse", PIPED), &dir, "T1", rules()).unwrap();
    assert_eq!(before["hides_push"], json!("piped"), "the setup: {before}");
    let mut after = before.clone();
    changed(&mut after, |line| note_remote(line, &dir));
    assert_eq!(after, before);
    // With no note there is nothing to go by.
    let hidden = Hidden::of_push(&HookLine::of(&after)).expect("a hidden push");
    assert_eq!(hidden.shown, Shown::NoNote);
    assert!(!hidden.borne_out());
}

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const B: &str = "6892fbf0e662fe3315af49f3dc189a72c0ffee11";

fn after(command: &str, head: Option<&str>) -> Value {
    let mut line = json!({ "event": "PostToolUse", "tool": "Bash", "command": command });
    if let Some(head) = head {
        line["head"] = json!(head);
    }
    line
}

#[test]
fn a_hidden_commit_is_read_from_the_commit_noted_before_and_after_it() {
    let piped = "git add -A && git commit -m fix 2>&1 | tail -2";
    let shown = |command: &str, before: Option<&str>, head: Option<&str>| {
        Hidden::of_commit(&HookLine::of(&after(command, head)), before).map(|hidden| hidden.shown)
    };
    assert_eq!(
        shown(piped, Some(A), Some(B)),
        Some(Shown::Moved {
            before: A.into(),
            after: B.into()
        })
    );
    assert_eq!(
        shown(piped, Some(A), Some(A)),
        Some(Shown::Stayed { at: A.into() })
    );
    // A note is missing: the first commit of a repository has none before it, and an older record has neither.
    assert_eq!(shown(piped, None, Some(B)), Some(Shown::NoNote));
    assert_eq!(shown(piped, Some(A), None), Some(Shown::NoNote));
    // The branch moved, and the command also asks git for something else that can move it.
    for command in [
        "git pull; git commit -m fix || true",
        "git checkout other && git commit -m fix | tail -1",
        "bash -c 'git commit -m fix' | tail -1; git commit -m fix | tail -1",
    ] {
        assert_eq!(
            shown(command, Some(A), Some(B)),
            Some(Shown::MovedAnotherWay {
                before: A.into(),
                after: B.into()
            }),
            "{command}"
        );
    }
    // A commit whose ending is the command's own is not one of these.
    assert_eq!(shown("git commit -m fix", Some(A), Some(B)), None);
    // Only a commit's full name is taken from a line.
    assert_eq!(
        shown(piped, Some(A), Some("not-a-commit")),
        Some(Shown::NoNote)
    );
    // Only a move the commit alone explains bears the claim out.
    let borne = |before, head| {
        Hidden::of_commit(&HookLine::of(&after(piped, head)), before)
            .unwrap()
            .borne_out()
    };
    assert!(borne(Some(A), Some(B)));
    assert!(!borne(Some(A), Some(A)));
    assert!(!borne(None, Some(B)));
}

#[test]
fn what_is_said_names_the_reason_and_what_the_hook_noted() {
    let mut push = after("git push | tail -3", Some(A));
    push["remote_holds_head"] = json!(true);
    assert_eq!(
        Hidden::of_push(&HookLine::of(&push)).unwrap().words("push"),
        "was written so that the command ends without an error whatever the push did (its output was sent on to \
         another command with `|`, and the ending the hook was told is that command's); when the hook looked \
         after it, one of this folder's notes of a remote's branch held the commit the folder stood at (c0b722b), \
         as the last push or fetch left it. The hook asked no remote"
    );
    push["remote_holds_head"] = json!(false);
    assert!(
        Hidden::of_push(&HookLine::of(&push)).unwrap().words("push").ends_with(
            "; when the hook looked after it, none of this folder's notes of a remote's branch held the commit \
             the folder stood at (c0b722b)"
        )
    );
    // A yes or a no, and nothing else, is taken from the line.
    push["remote_holds_head"] = json!("yes");
    assert_eq!(
        Hidden::of_push(&HookLine::of(&push)).unwrap().shown,
        Shown::NoNote
    );
    let commit = Hidden::of_commit(
        &HookLine::of(&after("git commit -m fix || true", Some(A))),
        Some(A),
    )
    .unwrap();
    assert_eq!(
        commit.words("commit"),
        "was written so that the command ends without an error whatever the commit did (it is followed by `||`, \
         so the command can end without an error when it fails); the hook noted the same commit (c0b722b) before \
         and after it, so this folder's branch did not move"
    );
}
