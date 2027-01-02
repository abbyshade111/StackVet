//! A claim the hook kept by its kind, set beside a push or a commit the line's own copy of the command does not show
//! (backlog 0942): the reader goes by the hook's word for what the command runs.

use super::*;
use crate::hook_record::RUNS;
use serde_json::{Value, json};

fn record(lines: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, line) in lines.iter().enumerate() {
        let mut line = line.clone();
        line["at"] = json!(format!("T{n}"));
        line["session"] = json!("s");
        text.push_str(&format!("{line}\n"));
    }
    text.into_bytes()
}

/// A command of several lines as the hook keeps it: on one line, where it reads as one `git add`.
const COPY: &str = "git add -A git commit -m fix git push";

fn ended(claims: &[&str]) -> Value {
    json!({ "event": "Stop", "claims": claims })
}

#[test]
fn a_push_and_a_commit_the_hook_says_the_command_runs_are_counted_though_the_copy_shows_neither() {
    assert!(
        !crate::claims::runs_git(COPY, "push") && !crate::claims::runs_git(COPY, "commit"),
        "the setup: the copy shows neither"
    );
    let ran = json!({ "event": "PostToolUse", "tool": "Bash", "command": COPY, "print": "p",
                      RUNS: ["commit", "push"] });
    let seen = of(&record(&[ran.clone(), ended(&[PUSHED, COMMITTED])]));
    assert_eq!((seen.kept, seen.finished, seen.none), (2, 2, 0), "{seen:?}");
    assert!(seen.to_read.is_empty());
    // One that failed is the last one for both.
    let mut failed = ran.clone();
    failed["event"] = json!("PostToolUseFailure");
    let seen = of(&record(&[failed, ended(&[PUSHED, COMMITTED])]));
    assert_eq!((seen.kept, seen.failed), (2, 2), "{seen:?}");
    // The control: a line from before, with no word of the hook's, is read by its copy, which shows neither.
    let mut older = ran;
    older.as_object_mut().unwrap().remove(RUNS);
    let seen = of(&record(&[older, ended(&[PUSHED, COMMITTED])]));
    assert_eq!((seen.kept, seen.none, seen.finished), (2, 2, 0), "{seen:?}");
}

#[test]
fn a_command_the_hook_says_runs_neither_is_not_counted_whatever_its_copy_shows() {
    let ran = json!({ "event": "PostToolUse", "tool": "Bash", "command": "git push", "print": "p", RUNS: [] });
    let seen = of(&record(&[ran, ended(&[PUSHED])]));
    assert_eq!((seen.kept, seen.none, seen.finished), (1, 1, 0), "{seen:?}");
}
