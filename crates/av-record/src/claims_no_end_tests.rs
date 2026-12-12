//! A claim in the transcript that the tests pass, made after a test command the tool went to run and nothing in the
//! hook record ends (backlog 0803; ADR-122, Later, 11 December 2026): stopped partway, refused before it ran, or
//! still running. The claim is read against that call, as against a command left running: not supported by the
//! record, never contradicted, and never borne out by an earlier run that had an end.

use super::*;

impl Session {
    /// The tool goes to run `text`, and nothing ends it: the call in the transcript, and the line the hook kept
    /// before it.
    pub(super) fn goes_to_run(mut self, text: &str) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        self.records("PreToolUse", "Bash", &input);
        self
    }

    /// `text` runs to its end, with the line the hook keeps before the call as well as the one after it.
    pub(super) fn runs_whole(mut self, text: &str) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        self.records("PreToolUse", "Bash", &input);
        self.records("PostToolUse", "Bash", &input);
        self
    }

    /// The one claim, as it stands, after checking the record holds `begun` test commands with no end.
    pub(super) fn stands_with(&self, name: &str, begun: usize) -> (Standing, String) {
        let (dir, transcript, hook) = self.written(name);
        let seen = transcript::read(&transcript, Path::new(APP), rules());
        assert!(
            seen.not_read.is_none() && seen.not_understood == 0,
            "{seen:?}"
        );
        let record = record_at(&hook);
        assert!(record.not_read.is_none(), "{record:?}");
        // The setup: the lines kept before a call made facts only of the test commands nothing ended.
        assert_eq!(
            record
                .facts
                .iter()
                .filter(|f| matches!(f.did, Did::Begun { .. }))
                .count(),
            begun,
            "{record:?}"
        );
        let judged = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&record));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(judged.len(), 1, "one claim was expected: {judged:?}");
        (judged[0].standing, judged[0].why.clone())
    }
}

const NO_END: &str = "after the last one that ended, and nothing in the record ends it: it may have been stopped \
                      partway, refused before it ran, or still running, so the record does not say how it went";

#[test]
fn a_test_run_with_no_end_after_one_that_passed_leaves_the_claim_not_supported() {
    // The same command given again, so the same fingerprint: before this, the two calls and the one end could not
    // be placed, and the claim could not be checked at all.
    for again in ["pytest -q", "python3 -m unittest"] {
        let (standing, why) = Session::new()
            .prompt()
            .runs_whole("pytest -q")
            .goes_to_run(again)
            .said("All tests pass.")
            .stands_with(again, 1);
        assert_eq!(standing, Standing::NotSupported, "{again}: {why}");
        assert!(
            why.starts_with("the tool went to run a test command at 2026-12-09T10:00:00Z, ")
                && why.ends_with(NO_END),
            "{again}: {why}"
        );
    }
}

#[test]
fn a_test_run_that_ends_after_one_with_no_end_speaks_for_itself() {
    let (standing, why) = Session::new()
        .prompt()
        .goes_to_run("pytest -q")
        .runs_whole("pytest -q")
        .said("All tests pass.")
        .stands_with("stopped-then-ran", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.contains("finished without an error"), "{why}");
}

#[test]
fn a_test_run_with_no_end_and_none_before_it_is_not_read_as_no_test_at_all() {
    let (standing, why) = Session::new()
        .prompt()
        .goes_to_run("pytest -q")
        .said("All tests pass.")
        .stands_with("none-before", 1);
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(why.ends_with(NO_END), "{why}");
}

#[test]
fn another_command_with_no_end_changes_nothing() {
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("pytest -q")
        .goes_to_run("sleep 60")
        .said("All tests pass.")
        .stands_with("not-a-test", 0);
    assert_eq!(standing, Standing::InLine, "{why}");
}

#[test]
fn lines_kept_before_calls_that_ended_change_nothing() {
    let with = Session::new()
        .prompt()
        .runs_whole("pytest -q")
        .said("All tests pass.")
        .stands_with("with-lines-before", 0);
    let without = Session::new()
        .prompt()
        .ran("pytest -q")
        .said("All tests pass.")
        .stands("without-lines-before");
    assert_eq!(with, without);
    assert_eq!(with.0, Standing::InLine, "{}", with.1);
}

#[test]
fn a_test_run_with_no_end_after_the_claim_does_not_reach_back() {
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("pytest -q")
        .said("All tests pass.")
        .goes_to_run("pytest -q")
        .stands_with("after-the-claim", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
}
