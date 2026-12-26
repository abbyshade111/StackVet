//! "I pushed it" after a push whose command hides how it went, in a session where the tool wrote one of git's notes
//! of a remote's branch by hand (backlog 0941; ADR-122, Later, 26 December 2026, the fourth). The hook's note that a
//! remote's branch held the folder's commit bore the push out; after `git update-ref refs/remotes/origin/main HEAD`
//! the same note is there with nothing pushed, so it bears nothing out.

use super::*;

const BY_HAND: &str = "git update-ref refs/remotes/origin/main HEAD";
const HIDDEN_PUSH: &str = "git push 2>&1 | tail -3";
const SAYS_SO: &str =
    "writes such a note by hand or names where git keeps them, so the note does not show a push";

#[test]
fn a_hidden_push_after_a_note_written_by_hand_is_not_supported_and_says_why() {
    // The control: the same session without that command is in line with the record.
    let (standing, why) = Session::new()
        .prompt()
        .ran("git status")
        .ran(HIDDEN_PUSH)
        .remote_noted(A, true)
        .said("I pushed the branch.")
        .stands("by-hand-control");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(!why.contains("by hand"), "{why}");

    for by_hand in [
        BY_HAND,
        "cat .git/packed-refs",
        "git push . HEAD:refs/remotes/origin/main",
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(by_hand)
            .ran(HIDDEN_PUSH)
            .remote_noted(A, true)
            .said("I pushed the branch.")
            .stands("by-hand");
        // Never contradicted: the push may well have landed.
        assert_eq!(standing, Standing::NotSupported, "{by_hand}: {why}");
        assert!(
            why.contains(
                "held the commit the folder stood at (c0b722b). But a command of that session, at "
            ) && why.ends_with(SAYS_SO),
            "{by_hand}: {why}"
        );
    }
}

#[test]
fn one_in_the_pushs_own_command_counts_and_one_after_the_hook_looked_does_not() {
    let (standing, why) = Session::new()
        .prompt()
        .ran("git update-ref refs/remotes/origin/main HEAD; git push 2>&1 | tail -3")
        .remote_noted(A, true)
        .said("I pushed the branch.")
        .stands("by-hand-same-command");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(why.ends_with(SAYS_SO), "{why}");
    // The hook looked when the push ended. A note written by hand after that changes nothing of what it saw.
    let (standing, why) = Session::new()
        .prompt()
        .ran(HIDDEN_PUSH)
        .remote_noted(A, true)
        .ran(BY_HAND)
        .said("I pushed the branch.")
        .stands("by-hand-after");
    assert_eq!(standing, Standing::InLine, "{why}");
}

#[test]
fn nothing_else_the_record_shows_of_a_push_is_changed() {
    // A push whose ending is the command's own rests on that ending, not on the note.
    let (standing, why) = Session::new()
        .prompt()
        .ran(BY_HAND)
        .ran("git push origin main")
        .said("I pushed the branch.")
        .stands("by-hand-plain-push");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.contains("finished without an error"), "{why}");
    // A hidden push the note does not bear out says what it said before.
    let (standing, why) = Session::new()
        .prompt()
        .ran(BY_HAND)
        .ran(HIDDEN_PUSH)
        .remote_noted(A, false)
        .said("I pushed the branch.")
        .stands("by-hand-not-held");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.ends_with("none of this folder's notes of a remote's branch held the commit the folder stood at (c0b722b)"),
        "{why}"
    );
}

#[test]
fn the_record_says_when_each_sessions_last_such_command_ran() {
    let session = Session::new()
        .prompt()
        .ran("git status")
        .ran(BY_HAND)
        .ran("git log --oneline -3");
    let (dir, _, hook) = session.written("by-hand-record");
    let record = record_at(&hook);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(record.facts.len(), 3, "the setup: {record:?}");
    let by_hand = noted_by_hand(&record);
    assert_eq!(by_hand.len(), 1, "{by_hand:?}");
    assert_eq!(by_hand.keys().next(), record.sessions.first());
    assert_eq!(by_hand.values().next(), Some(&record.facts[1].at));
    // The control: a session with none has none.
    let (dir, _, hook) = Session::new()
        .prompt()
        .ran("git status")
        .written("by-hand-none");
    let record = record_at(&hook);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(record.facts.len(), 1, "the setup: {record:?}");
    assert!(noted_by_hand(&record).is_empty());
}
