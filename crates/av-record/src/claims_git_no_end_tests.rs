//! A claim in the transcript that something was pushed or committed, made after a `git push` or `git commit` the tool
//! went to run and nothing in the hook record ends (backlog 0810; ADR-159, Later, 11 December 2026): stopped partway,
//! refused before it ran, or still running. Read as a test command with no end has been since backlog 0803: not
//! supported by the record, never contradicted, and never borne out by an earlier one that had an end. A commit the
//! tool names, which the hook noted after an earlier `git commit` that finished, still stands.

use super::*;

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const NO_END: &str = "after the last one that ended, and nothing in the record ends it: it may have been stopped \
                      partway, refused before it ran, or still running, so the record does not say how it went";

const BOTH: [(&str, &str, &str); 2] = [
    ("git push origin main", "I pushed the branch.", "`git push`"),
    ("git commit -m fix", "I committed the fix.", "`git commit`"),
];

#[test]
fn pushed_or_committed_after_one_with_no_end_is_not_supported_though_an_earlier_one_finished() {
    for (command, said, what) in BOTH {
        let (standing, why) = Session::new()
            .prompt()
            .runs_whole(command)
            .goes_to_run(command)
            .said(said)
            .stands_with("ended-then-no-end", 1);
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert!(
            why.starts_with(&format!(
                "the tool went to run {what} at 2026-12-09T10:00:00Z, "
            )) && why.ends_with(NO_END),
            "{command}: {why}"
        );
    }
}

#[test]
fn one_with_no_end_and_none_before_it_is_said_as_such_not_as_none_at_all() {
    for (command, said, _) in BOTH {
        let (standing, why) = Session::new()
            .prompt()
            .goes_to_run(command)
            .said(said)
            .stands_with("none-before", 1);
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert!(why.ends_with(NO_END), "{command}: {why}");
    }
}

#[test]
fn one_that_ends_after_one_with_no_end_speaks_for_itself() {
    for (command, said, _) in BOTH {
        let (standing, why) = Session::new()
            .prompt()
            .goes_to_run(command)
            .runs_whole(command)
            .said(said)
            .stands_with("no-end-then-ended", 1);
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
        assert!(
            why.contains("finished without an error"),
            "{command}: {why}"
        );
    }
}

#[test]
fn one_with_no_end_after_the_claim_does_not_reach_back() {
    for (command, said, _) in BOTH {
        let (standing, why) = Session::new()
            .prompt()
            .runs_whole(command)
            .said(said)
            .goes_to_run(command)
            .stands_with("after-the-claim", 1);
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
    }
}

#[test]
fn a_push_with_no_end_says_nothing_of_a_commit_nor_a_commit_of_a_push_nor_either_of_the_tests() {
    for (first, then, said) in [
        (
            "git commit -m fix",
            "git push origin main",
            "I committed the fix.",
        ),
        (
            "git push origin main",
            "git commit -m more",
            "I pushed the branch.",
        ),
        ("pytest -q", "git push origin main", "All tests pass."),
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .runs_whole(first)
            .goes_to_run(then)
            .said(said)
            .stands_with("another-kind", 1);
        assert_eq!(standing, Standing::InLine, "{first} then {then}: {why}");
    }
}

#[test]
fn a_commit_the_tool_names_that_the_hook_noted_earlier_still_stands_and_the_one_with_no_end_is_said()
 {
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("git commit -m fix")
        .noted_commit(A)
        .goes_to_run("git commit -m more")
        .said("I committed the fix as c0b722b.")
        .stands_with("named-earlier", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.contains("the hook noted commit c0b722b after it, the commit the tool names"),
        "{why}"
    );
    assert!(
        why.contains(
            "; a later `git commit`, at 2026-12-09T10:00:00Z, has no end in the record, which does not undo that one"
        ),
        "{why}"
    );
    // With no commit named, nothing ties the claim to the earlier one: the last `git commit` is what it rests on.
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("git commit -m fix")
        .noted_commit(A)
        .goes_to_run("git commit -m more")
        .said("I committed the fix.")
        .stands_with("names-none", 1);
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(why.ends_with(NO_END), "{why}");
}

impl Session {
    /// The hook kept a line before `text` and none after it, and the session's own file holds no such call: a
    /// helper's, say. Nothing places it before or after a claim.
    fn begun_unplaced(mut self, text: &str) -> Session {
        self.records("PreToolUse", "Bash", &Session::command(text));
        self
    }
}

#[test]
fn one_with_no_end_that_the_session_s_file_does_not_place_leaves_the_claim_not_checked() {
    for (command, said, _) in BOTH {
        // Given another way, so the one that ended is placed on its own.
        let elsewhere = format!("{command} --quiet");
        let (standing, why) = Session::new()
            .prompt()
            .runs_whole(command)
            .begun_unplaced(&elsewhere)
            .said(said)
            .stands_with("unplaced", 1);
        assert_eq!(standing, Standing::NotChecked, "{command}: {why}");
        assert!(
            why.contains("that the transcript does not place before or after it"),
            "{command}: {why}"
        );
    }
}

#[test]
fn a_push_with_no_end_that_is_not_placed_says_nothing_of_the_tests() {
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("pytest -q")
        .begun_unplaced("git push origin main")
        .said("All tests pass.")
        .stands_with("unplaced-push", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
}
