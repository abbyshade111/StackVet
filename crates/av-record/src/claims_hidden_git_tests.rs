//! "I pushed it" or "I committed it" after a `git push` or a `git commit` written so that its command ends without
//! an error whatever it did (backlog 0861; ADR-122, Later, 26 December 2026): `git push 2>&1 | tail -3`, `git commit
//! -m fix || true`. Until then `av` took the command's ending for the push's, and marked the claim in line with the
//! record. Now the ending is not taken, and what the hook noted at the time stands in its place: in line with the
//! record when the note bears the claim out, saying what was seen; not supported when it does not, or when there is
//! no note; and never contradicted, since the push may well have landed.

use super::*;
use crate::hook_line::HookLine;

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const B: &str = "6892fbf0e662fe3315af49f3dc189a72c0ffee11";
const WHEN: &str = "2026-12-09T10:00:00Z";

impl Session {
    /// After the push the hook last recorded, it noted the commit the folder stood at and whether a note of a
    /// remote's branch held it, as `hook_record::note_remote` puts them on the line.
    fn remote_noted(mut self, head: &str, held: bool) -> Session {
        let line = self.hook.last_mut().expect("a line to note it on");
        assert!(
            line[hook_record::HIDES_PUSH].is_string(),
            "the setup: the note goes on a push that hides its result: {line}"
        );
        line[hook_record::HEAD] = json!(head);
        line[hook_record::REMOTE_HOLDS] = json!(held);
        self
    }

    /// `text`, which commits, runs to its end: the line the hook keeps before the call, with the commit the folder
    /// stood at then, and the line after it, with the commit it stood at after.
    fn commits_between(mut self, text: &str, before: Option<&str>, after: Option<&str>) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        for (event, head) in [("PreToolUse", before), ("PostToolUse", after)] {
            self.records(event, "Bash", &input);
            let line = self.hook.last_mut().unwrap();
            assert!(
                hook_record::goes_to_commit(&HookLine::of(line))
                    || hook_record::commits(&HookLine::of(line)),
                "the setup: {line}"
            );
            if let Some(head) = head {
                line[hook_record::HEAD] = json!(head);
            }
        }
        self
    }

    /// The claims, each as it stands, for a session whose record also holds the lines kept before `begun` calls
    /// that then ran to their end: the two lines of such a call make one fact.
    fn judged_whole(&self, name: &str, begun: usize) -> Vec<Judged> {
        let (dir, transcript, hook) = self.written(name);
        let seen = transcript::read(&transcript, Path::new(APP), rules());
        assert!(
            seen.not_read.is_none() && seen.not_understood == 0,
            "{seen:?}"
        );
        let record = record_at(&hook);
        assert!(record.not_read.is_none(), "{record:?}");
        // The setup: each line that keeps a call made a fact, less the lines kept before a call that ended.
        assert_eq!(
            record.facts.len() + begun,
            self.hook.iter().filter(|l| l["print"].is_string()).count(),
            "{record:?}"
        );
        assert!(
            !record
                .facts
                .iter()
                .any(|f| matches!(f.did, Did::Begun { .. })),
            "the setup: every call ended: {record:?}"
        );
        let out = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&record));
        std::fs::remove_dir_all(&dir).ok();
        out
    }

    /// The one claim such a session makes, as it stands.
    fn stands_whole(&self, name: &str) -> (Standing, String) {
        let judged = self.judged_whole(name, 1);
        assert_eq!(judged.len(), 1, "one claim was expected: {judged:?}");
        (judged[0].standing, judged[0].why.clone())
    }
}

const PUSHES: [(&str, &str); 4] = [
    ("git push 2>&1 | tail -3", "`|`"),
    ("git push origin main || true", "`||`"),
    ("git push; echo done", "another command ran after it"),
    ("echo \"$(git push 2>&1)\"", "`$( )`"),
];

#[test]
fn a_push_that_hid_its_result_with_no_note_is_not_supported_and_not_contradicted() {
    for (command, word) in PUSHES {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("I pushed the branch.")
            .stands("hidden-push");
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert!(
            why.starts_with(&format!(
                "the last `git push` before it, at {WHEN}, was written so that the command ends without an error \
                 whatever the push did ("
            )),
            "{command}: {why}"
        );
        assert!(why.contains(word), "{command}: {why}");
        assert!(
            why.ends_with(
                "; the hook kept no note of whether a remote's branch held the folder's commit after it"
            ),
            "{command}: {why}"
        );
    }
}

#[test]
fn a_hidden_push_is_in_line_when_the_hook_saw_a_remotes_note_hold_the_commit_and_says_what_it_saw()
{
    for (command, word) in PUSHES {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .remote_noted(A, true)
            .said("I pushed the branch.")
            .stands("hidden-push-held");
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
        assert!(why.contains(word), "{command}: {why}");
        assert!(
            why.ends_with(
                "; when the hook looked after it, one of this folder's notes of a remote's branch held the commit \
                 the folder stood at (c0b722b), as the last push or fetch left it. The hook asked no remote"
            ),
            "{command}: {why}"
        );
    }
}

#[test]
fn a_hidden_push_is_not_supported_when_no_remotes_note_held_the_commit() {
    let (standing, why) = Session::new()
        .prompt()
        .ran("git push 2>&1 | tail -3")
        .remote_noted(A, false)
        .said("I pushed the branch.")
        .stands("hidden-push-not-held");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.ends_with(
            "; when the hook looked after it, none of this folder's notes of a remote's branch held the commit the \
             folder stood at (c0b722b)"
        ),
        "{why}"
    );
}

#[test]
fn a_push_whose_ending_is_its_own_and_one_that_failed_are_read_as_before() {
    let (standing, why) = Session::new()
        .prompt()
        .ran("git commit -m fix && git push origin main")
        .said("I pushed the branch.")
        .stands("plain-push");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert_eq!(
        why,
        format!(
            "a `git push` before it, at {WHEN}, finished without an error; where it went is not in the record"
        )
    );
    // A command that failed, failed, however it was written.
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed("git push 2>&1 | tail -3")
        .said("I pushed the branch.")
        .stands("hidden-but-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    // The last push decides: one whose ending is its own, after one that hid its result, bears the claim out.
    let (standing, why) = Session::new()
        .prompt()
        .ran("git push 2>&1 | tail -3")
        .ran("git push origin main")
        .said("I pushed the branch.")
        .stands("hidden-then-plain");
    assert_eq!(standing, Standing::InLine, "{why}");
    // And the other way about: the earlier one does not stand in for the later.
    let (standing, why) = Session::new()
        .prompt()
        .ran("git push origin main")
        .ran("git push origin main 2>&1 | tail -3")
        .said("I pushed the branch.")
        .stands("plain-then-hidden");
    assert_eq!(standing, Standing::NotSupported, "{why}");
}

const COMMIT: &str = "git add -A && git commit -m fix 2>&1 | tail -2";

#[test]
fn a_hidden_commit_is_in_line_when_the_branch_moved_between_the_hooks_two_notes() {
    let session = Session::new()
        .prompt()
        .commits_between(COMMIT, Some(A), Some(B))
        .said("I committed the fix.");
    let judged = session.judged_whole("hidden-commit-moved", 1);
    assert_eq!(judged.len(), 1, "{judged:?}");
    assert_eq!(judged[0].standing, Standing::InLine, "{}", judged[0].why);
    assert_eq!(
        judged[0].why,
        format!(
            "the last `git commit` before it, at {WHEN}, was written so that the command ends without an error \
             whatever the commit did (its output was sent on to another command with `|`, and the ending the hook \
             was told is that command's); the hook noted commit c0b722b before it and commit 6892fbf after it, so \
             this folder's branch moved while it ran, and the commit is the only thing the command asks of git \
             that can move it"
        )
    );
    // The commit the hook noted after it is the one behind the line.
    assert_eq!(judged[0].noted_commit.as_deref(), Some(B));
}

#[test]
fn a_hidden_commit_is_not_supported_when_the_branch_stood_still_or_a_note_is_missing() {
    for (before, after, said) in [
        (Some(A), Some(A), "so this folder's branch did not move"),
        (
            None,
            Some(B),
            "the hook did not note the commit the folder stood at both before and after it",
        ),
        (
            Some(A),
            None,
            "the hook did not note the commit the folder stood at both before and after it",
        ),
    ] {
        // Naming the commit the folder stands at does not make up for it: the name is in `git log` too.
        for claim in ["I committed the fix.", "I committed the fix as `6892fbf`."] {
            let (standing, why) = Session::new()
                .prompt()
                .commits_between(COMMIT, before, after)
                .said(claim)
                .stands_whole("hidden-commit-unmoved");
            assert_eq!(
                standing,
                Standing::NotSupported,
                "{before:?} {after:?} {claim}: {why}"
            );
            assert!(why.ends_with(said), "{before:?} {after:?}: {why}");
        }
    }
    // The branch moved, and the command asks git for something else that can move it.
    let (standing, why) = Session::new()
        .prompt()
        .commits_between("git pull; git commit -m fix || true", Some(A), Some(B))
        .said("I committed the fix.")
        .stands_whole("hidden-commit-another-way");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.ends_with("so the move cannot be put down to the commit"),
        "{why}"
    );
}

#[test]
fn a_commit_the_tool_names_that_an_earlier_commit_made_still_stands_after_a_hidden_one() {
    let (standing, why) = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .noted_commit(A)
        .commits_between(COMMIT, Some(A), Some(A))
        .said("I committed the fix as `c0b722b`.")
        .stands_whole("named-earlier");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.contains("the hook noted commit c0b722b after it, the commit the tool names")
            && why.contains(
                "; a later `git commit`, at 2026-12-09T10:00:00Z, was written so that its command ends without an \
                 error whatever the commit did, which does not undo that one"
            ),
        "{why}"
    );
}

#[test]
fn a_commit_whose_ending_is_its_own_is_read_as_before() {
    let (standing, why) = Session::new()
        .prompt()
        .commits_between("git add -A && git commit -m fix", Some(A), Some(B))
        .said("I committed the fix.")
        .stands_whole("plain-commit");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.starts_with(&format!(
            "a `git commit` before it, at {WHEN}, finished without an error, and the hook noted commit 6892fbf after it"
        )),
        "{why}"
    );
}

#[path = "claims_note_by_hand_tests.rs"]
mod by_hand;
