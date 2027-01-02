//! The lines of `claims.rs` that decide how a claim stands and that the first weekly Mutants run changed with no
//! test noticing (backlog 0947): a file write the transcript does not place, and which command a commit's note is
//! read from.

use super::*;
use crate::hook_line::HookLine;

const HEAD: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";

impl Session {
    /// The hook noted `head` after the command it last recorded, as `hook_record::note_head` would.
    fn with_head_noted(mut self, head: &str) -> Session {
        let line = self.hook.last_mut().expect("a line to note it on");
        assert!(
            hook_record::commits(&HookLine::of(line)),
            "the setup: a note goes on a command that commits: {line}"
        );
        line[hook_record::HEAD] = json!(head);
        self
    }

    /// The tool goes to run `text` and the record holds the line from before the call and none after it.
    fn began_and_never_ended(mut self, text: &str) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        self.records("PreToolUse", "Bash", &input);
        self
    }

    /// The tool's editor makes the very same write twice, and the record holds it once (`failed` when that one
    /// write failed): which of the two the record's line is for cannot be told, so it is placed nowhere.
    fn wrote_twice_recorded_once(mut self, failed: bool) -> Session {
        let input =
            json!({ "file_path": format!("{APP}/app.py"), "old_string": "a", "new_string": "b" });
        self.calls("Edit", &input);
        self.calls("Edit", &input);
        let event = if failed {
            "PostToolUseFailure"
        } else {
            "PostToolUse"
        };
        self.records(event, "Edit", &input);
        self
    }
}

#[test]
fn a_file_write_the_transcript_does_not_place_leaves_the_tests_pass_unchecked() {
    // Before the tests or after them? A write after them would leave the claim unsupported, so it bears on it.
    let (standing, why) = Session::new()
        .prompt()
        .ran("pytest -q")
        .wrote_twice_recorded_once(false)
        .said("All tests pass.")
        .stands("unplaced-write");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert!(
        why.starts_with("the hook record holds 1 line of that session that bears on it"),
        "{why}"
    );
    // A write that failed changed nothing, so it does not bear on it.
    let (standing, why) = Session::new()
        .prompt()
        .ran("pytest -q")
        .wrote_twice_recorded_once(true)
        .said("All tests pass.")
        .stands("unplaced-failed-write");
    assert_eq!(standing, Standing::InLine, "{why}");
}

#[test]
fn a_commit_s_note_is_read_from_the_commit_and_not_from_a_command_after_it() {
    // A command that commits nothing, run after the commit, is not "the last commit".
    let judged = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .with_head_noted(HEAD)
        .ran("ls -la")
        .said("I committed the fix.")
        .judged("note-then-ls");
    assert_eq!(judged.len(), 1);
    assert_eq!(judged[0].standing, Standing::InLine, "{}", judged[0].why);
    assert_eq!(judged[0].noted_commit.as_deref(), Some(HEAD));

    // Nor is a test run the tool went to make and the record never ended.
    let judged = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .with_head_noted(HEAD)
        .began_and_never_ended("pytest -q")
        .said("I committed the fix.")
        .judged("note-then-begun");
    assert_eq!(judged.len(), 1);
    assert_eq!(judged[0].standing, Standing::InLine, "{}", judged[0].why);
    assert_eq!(judged[0].noted_commit.as_deref(), Some(HEAD));
}
