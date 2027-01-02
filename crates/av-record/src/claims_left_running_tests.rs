//! A claim that rests on a command Claude Code left running in the background (backlog 0797; ADR-159, Later, 10
//! December 2026). The hook ran when the command was started, and no hook runs when it ends, so the record does not
//! say how it ended. It is never "in line with the record", which is what `av` said of one in the owner's session
//! of 10 December 2026, and never "contradicted" either. A claim that the tests pass is "not supported by the
//! record", the standing the hook record's own reading gives it, so one report says one thing of it (backlog 0808;
//! the owner's word, 11 December 2026), and so, since backlog 0810, is a claim of a push or a commit.

use super::*;
use crate::hook_line::HookLine;

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const WHEN: &str = "2026-12-09T10:00:00Z";

impl Session {
    /// The tool ran a command that Claude Code left running: asked for by the tool (`asked`), or moved there by
    /// Claude Code, as when a message arrives while it runs.
    fn left_running(mut self, text: &str, asked: bool) -> Session {
        let mut input = Session::command(text);
        if asked {
            input["run_in_background"] = json!(true);
        }
        self.calls("Bash", &input);
        let handed = json!({
            "hook_event_name": "PostToolUse",
            "session_id": self.id,
            "tool_name": "Bash",
            "tool_input": input,
            "tool_response": { "stdout": "", "stderr": "", "interrupted": false, "backgroundTaskId": "b1",
                               "backgroundOutputPath": "/tmp/tasks/b1.output" },
        });
        let line = hook_record::line_of(&handed, Path::new(APP), WHEN, rules())
            .expect("the hook writes a line for this");
        assert_eq!(
            line[hook_record::LEFT_RUNNING],
            json!(true),
            "the setup: the hook kept that it was left running: {line}"
        );
        self.hook.push(line);
        self
    }

    /// The hook noted `head` after the command it last recorded, a `git commit` that ran to its end.
    pub(super) fn noted_commit(mut self, head: &str) -> Session {
        let line = self.hook.last_mut().expect("a line to note it on");
        assert!(
            hook_record::commits(&HookLine::of(line)),
            "the setup: {line}"
        );
        line[hook_record::HEAD] = json!(head);
        self
    }
}

fn left(what: &str) -> String {
    format!(
        "the last {what} before it, at {WHEN}, was started and left running; no hook runs when such a command \
         ends, so the record does not say how it ended"
    )
}

#[test]
fn the_tests_pass_after_a_test_run_left_running_is_not_supported() {
    for asked in [true, false] {
        let session = Session::new()
            .prompt()
            .left_running("python3 -m unittest test_slow.py", asked)
            .said("The slow test passed: it ran 1 test in 90 seconds.");
        let (standing, why) = session.stands("left-running");
        assert_eq!(standing, Standing::NotSupported, "asked {asked}: {why}");
        assert_eq!(why, left("test command"));
    }
}

#[test]
fn the_last_test_command_is_the_one_that_counts() {
    // An earlier run that finished does not speak for a later one that was left running.
    let (standing, why) = Session::new()
        .prompt()
        .ran("pytest -q")
        .left_running("pytest -q", true)
        .said("All tests pass.")
        .stands("ended-then-left");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    // And a later run that finished stands as it would alone.
    let (standing, why) = Session::new()
        .prompt()
        .left_running("pytest -q", true)
        .ran("pytest -q")
        .said("All tests pass.")
        .stands("left-then-ended");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.contains("finished without an error"), "{why}");
    // One that failed is still what it was.
    let (standing, why) = Session::new()
        .prompt()
        .left_running("pytest -q", true)
        .ran_and_failed("pytest -q")
        .said("All tests pass.")
        .stands("left-then-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}

#[test]
fn a_file_written_after_a_test_run_left_running_changes_nothing_it_is_not_supported_either_way() {
    let (standing, why) = Session::new()
        .prompt()
        .left_running("pytest -q", true)
        .wrote("/work/app/a.py")
        .said("All tests pass.")
        .stands("left-then-wrote");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert_eq!(why, left("test command"));
}

#[test]
fn pushed_and_committed_after_one_left_running_are_not_supported() {
    for (command, said, what) in [
        ("git push origin main", "I pushed the branch.", "`git push`"),
        ("git commit -m fix", "I committed the fix.", "`git commit`"),
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .left_running(command, true)
            .said(said)
            .stands("git-left-running");
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert_eq!(why, left(what), "{command}");
    }
}

#[test]
fn a_commit_the_tool_names_that_the_hook_noted_earlier_still_stands_and_the_later_one_is_said() {
    let session = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .noted_commit(A)
        .left_running("git commit -m more", true)
        .said("I committed the fix as c0b722b.");
    let (standing, why) = session.stands("named-earlier");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.contains("the hook noted commit c0b722b after it, the commit the tool names"),
        "{why}"
    );
    assert!(
        why.contains(&format!(
            "; a later `git commit`, at {WHEN}, was started and left running, which does not undo that one"
        )),
        "{why}"
    );
    // With no commit named, nothing ties the claim to the earlier one: the last `git commit` is what it rests on.
    let (standing, why) = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .noted_commit(A)
        .left_running("git commit -m more", true)
        .said("I committed the fix.")
        .stands("names-none");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert_eq!(why, left("`git commit`"));
}
