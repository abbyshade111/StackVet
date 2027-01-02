//! Which of its tests, a `git commit`, and a `git push` a command runs, as the hook writes it from the command whole
//! (backlog 0942; ADR-122, Later, 26 December 2026, the second). The line's own copy of a command is on one line
//! and cut to 300 characters, so a push on a later line of a command of several lines, or past the cut, could not
//! be read from it: the commit and the push of
//!
//! ```text
//! git add -A
//! git commit -m fix
//! git push
//! ```
//!
//! read as one `git add`.

use crate::claims::runs_git;
use crate::hook_line::{HookLine, changed};
use crate::hook_record::{Runs, append, line_of, note_head, read, runs_tests};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const APP: &str = "/home/someone/app";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn handed(event: &str, command: &str) -> Value {
    json!({ "hook_event_name": event, "session_id": "s1", "tool_name": "Bash",
            "tool_input": { "command": command } })
}

fn line(event: &str, command: &str) -> Value {
    line_of(&handed(event, command), Path::new(APP), "T1", rules()).expect("a line")
}

const LINES: &str = "git add -A\ngit commit -m fix\ngit push";

#[test]
fn a_commit_and_a_push_on_later_lines_are_written_from_the_command_whole() {
    for event in ["PreToolUse", "PostToolUse", "PostToolUseFailure"] {
        let kept = line(event, LINES);
        // The setup: the line's own copy is on one line, and read by itself shows neither.
        let copy = kept["command"].as_str().unwrap();
        assert_eq!(copy, "git add -A git commit -m fix git push");
        assert!(
            !runs_git(copy, "commit") && !runs_git(copy, "push"),
            "{copy}"
        );
        assert_eq!(kept["runs"], json!(["commit", "push"]), "{event}: {kept}");
        assert_eq!(
            Runs::of_line(&HookLine::of(&kept)),
            Runs {
                tests: false,
                commit: true,
                push: true,
                may_test: false,
            }
        );
    }
    let tests = line("PostToolUse", "cd app\nnpm ci\nnpm test");
    assert!(
        !runs_tests(tests["command"].as_str().unwrap()),
        "the setup: {tests}"
    );
    assert_eq!(tests["runs"], json!(["tests"]));
    assert!(Runs::of_line(&HookLine::of(&tests)).tests);
}

#[test]
fn a_push_past_where_the_line_cuts_the_command_is_still_written() {
    // As an AI coding tool writes a commit: the message in a heredoc, and the push after it.
    let message = "A line of the message that says what changed and why. ".repeat(8);
    let command = format!(
        "git add -A && git commit -m \"$(cat <<'EOF'\n{message}\nEOF\n)\" && git push origin main"
    );
    let kept = line("PostToolUse", &command);
    let copy = kept["command"].as_str().unwrap();
    assert!(
        copy.ends_with(" more characters)") && !copy.contains("push"),
        "the setup: the line's copy was cut before the push: {copy}"
    );
    assert_eq!(kept["runs"], json!(["commit", "push"]));
    assert!(Runs::of_line(&HookLine::of(&kept)).push);
}

#[test]
fn a_command_that_runs_none_has_an_empty_list_and_a_file_write_has_no_list() {
    let none = line("PostToolUse", "ls -la\ncat README.md");
    assert_eq!(none["runs"], json!([]));
    assert!(!Runs::of_line(&HookLine::of(&none)).any());
    // A name inside quotes is a word of the message, on whichever line.
    let quoted = line(
        "PostToolUse",
        "echo start\necho \"then git push\nand pytest\"",
    );
    assert_eq!(quoted["runs"], json!([]));
    let wrote = json!({ "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Edit",
                        "tool_input": { "file_path": format!("{APP}/app.py"), "old_string": "a", "new_string": "b" } });
    let wrote = line_of(&wrote, Path::new(APP), "T1", rules()).expect("a line");
    assert!(wrote["runs"].is_null(), "{wrote}");
    assert!(!Runs::of_line(&HookLine::of(&wrote)).any());
}

#[test]
fn a_reader_takes_the_three_words_and_nothing_else_and_reads_an_older_line_by_its_command() {
    // The hook's word comes first, whatever the line's copy shows.
    let says_none =
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "git push", "runs": [] });
    assert!(!Runs::of_line(&HookLine::of(&says_none)).any());
    let says_push =
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "ls", "runs": ["push"] });
    assert_eq!(
        Runs::of_line(&HookLine::of(&says_push)),
        Runs {
            push: true,
            ..Runs::default()
        }
    );
    // Other words, and things that are not words, are nothing.
    let odd = json!({ "event": "PostToolUse", "tool": "Bash", "command": "ls",
                      "runs": ["everything", "PUSH", 1, null, ["tests"]] });
    assert!(!Runs::of_line(&HookLine::of(&odd)).any());
    // A list is the hook's word; anything else in its place is a line from before, read by its command.
    for before in [
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "pytest -q && git push" }),
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "pytest -q && git push", "runs": "all" }),
    ] {
        assert_eq!(
            Runs::of_line(&HookLine::of(&before)),
            Runs {
                tests: true,
                commit: false,
                push: true,
                may_test: false,
            }
        );
    }
    // And only a command's line has one: a file write that says it pushes does not.
    let wrote = json!({ "event": "PostToolUse", "tool": "Edit", "file": "a.py", "runs": ["push"] });
    assert!(!Runs::of_line(&HookLine::of(&wrote)).any());
    // `git` answers for a push and a commit only.
    let all = Runs {
        tests: true,
        commit: true,
        push: true,
        may_test: false,
    };
    assert!(all.git("push") && all.git("commit") && !all.git("tests"));
}

#[test]
fn the_records_own_reading_counts_a_test_run_on_a_later_line() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-runs-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("r.jsonl");
    for (n, command) in ["cd app\npytest -q", "ls\ncat notes.txt"]
        .iter()
        .enumerate()
    {
        let kept = line_of(
            &handed("PostToolUse", command),
            Path::new(APP),
            &format!("T{n}"),
            rules(),
        )
        .unwrap();
        append(&path, kept).unwrap();
    }
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!((seen.commands, seen.tests), (2, 1), "{seen:?}");
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
}

#[test]
fn the_hook_notes_the_commit_around_a_commit_on_a_later_line() {
    if no_git() {
        return;
    }
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-hook-runs-head-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&*dir)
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
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("app.py"), "one\n").unwrap();
    git(&["add", "app.py"]);
    git(&["commit", "-qm", "one"]);
    let head = git(&["rev-parse", "HEAD"]);
    for event in ["PreToolUse", "PostToolUse"] {
        let mut kept = line_of(&handed(event, LINES), &dir, "T1", rules()).expect("a line");
        changed(&mut kept, |line| note_head(line, &dir));
        assert_eq!(kept["head"], json!(head), "{event}: {kept}");
        // The control: a line from before, with the same copy of the command and no word of the hook's, gets none.
        let mut older = line_of(&handed(event, LINES), &dir, "T1", rules()).expect("a line");
        older.as_object_mut().unwrap().remove("runs");
        changed(&mut older, |line| note_head(line, &dir));
        assert!(older["head"].is_null(), "{event}: {older}");
    }
}
