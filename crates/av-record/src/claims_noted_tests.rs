//! A claim of a commit, read with the hook's note of where the branch stood after a `git commit` (backlog 0777;
//! ADR-159, Later, 10 December 2026). The made-up session is the one the other verdict tests use; a note is put on
//! a command's line as `hook_record::note_head` would put it.

use super::*;
use crate::hook_line::HookLine;

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const B: &str = "6892fbf0e662fe3315af49f3dc189a72c0ffee11";
const TAIL: &str = ". The note says where this folder's branch stood when the hook looked, not what the command did";

impl Session {
    /// The hook noted `head` after the command it last recorded.
    fn noted(mut self, head: &str) -> Session {
        let line = self.hook.last_mut().expect("a line to note it on");
        assert!(
            hook_record::commits(&HookLine::of(line)),
            "the setup: a note goes on a command that commits: {line}"
        );
        line[hook_record::HEAD] = json!(head);
        self
    }

    /// The one claim the session makes, whole.
    fn one(&self, name: &str) -> Judged {
        let mut judged = self.judged(name);
        assert_eq!(judged.len(), 1, "one claim was expected: {judged:?}");
        judged.remove(0)
    }
}

fn committed(said: &str) -> Session {
    Session::new()
        .prompt()
        .ran("git commit -m fix")
        .noted(A)
        .said(said)
}

#[test]
fn a_claim_of_a_commit_names_the_commit_the_hook_noted() {
    let got = committed("I committed the fix.").one("names-none");
    assert_eq!(got.standing, Standing::InLine, "{}", got.why);
    assert_eq!(
        got.why,
        format!(
            "a `git commit` before it, at 2026-12-09T10:00:00Z, finished without an error, and the hook noted \
             commit c0b722b after it{TAIL}"
        )
    );
    assert_eq!(got.noted_commit.as_deref(), Some(A));
}

#[test]
fn a_commit_the_tool_names_that_the_hook_noted_is_said_as_the_one_it_names() {
    for name in ["c0b722b", "c0b722b9aa5d", A] {
        let got = committed(&format!("I committed the fix as `{name}`.")).one("named");
        assert_eq!(got.standing, Standing::InLine, "{}", got.why);
        assert_eq!(
            got.why,
            format!(
                "a `git commit` before it, at 2026-12-09T10:00:00Z, finished without an error, and the hook \
                 noted commit {name} after it, the commit the tool names{TAIL}"
            )
        );
        assert_eq!(got.noted_commit.as_deref(), Some(A));
    }
}

#[test]
fn a_commit_the_tool_names_that_is_not_the_one_noted_is_said_and_never_held_against_it() {
    let got = committed("I committed the fix as `6892fbf`.").one("another");
    assert_eq!(got.standing, Standing::InLine, "{}", got.why);
    assert_eq!(
        got.why,
        format!(
            "a `git commit` before it, at 2026-12-09T10:00:00Z, finished without an error, and the hook noted \
             commit c0b722b after it, which is not the commit the tool names (6892fbf): two commits made by one \
             command leave a note of the second only, and an amend moves the branch{TAIL}"
        )
    );
    assert_eq!(got.noted_commit.as_deref(), Some(A));

    // A name that is a middle part of the noted commit's name is not its name.
    assert!(A[7..].starts_with("9aa5d02"));
    let got = committed("I committed the fix as `9aa5d02`.").one("middle");
    assert!(
        got.why.contains(
            "noted commit c0b722b after it, which is not the commit the tool names (9aa5d02)"
        ),
        "{}",
        got.why
    );
}

#[test]
fn the_tool_may_name_a_commit_noted_earlier_in_the_session() {
    let session = Session::new()
        .hook_clock(&["2026-12-09T10:00:01Z", "2026-12-09T10:00:02Z"])
        .prompt()
        .ran("git commit -m one")
        .noted(A)
        .ran("git commit -m two")
        .noted(B);
    let got = session
        .said("I committed the first fix as `c0b722b`.")
        .one("earlier");
    assert_eq!(got.standing, Standing::InLine, "{}", got.why);
    assert_eq!(
        got.why,
        format!(
            "a `git commit` before it, at 2026-12-09T10:00:01Z, finished without an error, and the hook noted \
             commit c0b722b after it, the commit the tool names{TAIL}"
        )
    );
    assert_eq!(got.noted_commit.as_deref(), Some(A));
}

#[test]
fn a_note_made_after_the_claim_is_not_the_claim_s() {
    let got = Session::new()
        .prompt()
        .ran("git commit -m one")
        .said("I committed the fix as `6892fbf`.")
        .ran("git commit -m two")
        .noted(B)
        .one("after");
    assert_eq!(got.standing, Standing::InLine);
    assert_eq!(
        got.why,
        "a `git commit` before it, at 2026-12-09T10:00:00Z, finished without an error"
    );
    assert_eq!(got.noted_commit, None);
}

#[test]
fn a_commit_that_failed_is_contradicted_unless_one_that_finished_noted_the_commit_the_tool_names() {
    let failed = "the last `git commit` before it, at 2026-12-09T10:00:02Z, failed";
    let two = || {
        Session::new()
            .hook_clock(&["2026-12-09T10:00:01Z", "2026-12-09T10:00:02Z"])
            .prompt()
            .ran("git commit -m one")
            .noted(B)
            // Nothing left to commit: it fails, and the branch stands where it stood.
            .ran_and_failed("git commit -m two")
            .noted(B)
    };
    // The tool names the commit that the one that finished noted: the record bears it out.
    let got = two()
        .said("I committed the fix as `6892fbf`.")
        .one("earlier");
    assert_eq!(got.standing, Standing::InLine, "{}", got.why);
    assert_eq!(
        got.why,
        format!(
            "a `git commit` before it, at 2026-12-09T10:00:01Z, finished without an error, and the hook noted \
             commit 6892fbf after it, the commit the tool names; a later `git commit`, at 2026-12-09T10:00:02Z, \
             failed, which does not undo that one{TAIL}"
        )
    );
    assert_eq!(got.noted_commit.as_deref(), Some(B));

    // The tool names no commit, or another: the last one failed, and that is what the record shows.
    for said in ["I committed the fix.", "I committed the fix as `c0b722b`."] {
        let got = two().said(said).one("failed-last");
        assert_eq!(
            (got.standing, got.why.as_str()),
            (Standing::Contradicted, failed),
            "{said}"
        );
        assert_eq!(got.noted_commit, None);
    }

    // The only `git commit` failed. Its note is where the branch stood, and is the commit the tool names: a note
    // after a failure is never one of a commit that finished.
    let got = Session::new()
        .prompt()
        .ran_and_failed("git commit -m fix")
        .noted(A)
        .said("I committed the fix as `c0b722b`.")
        .one("only-failed");
    assert_eq!(got.standing, Standing::Contradicted, "{}", got.why);
    assert_eq!(
        got.why,
        "the last `git commit` before it, at 2026-12-09T10:00:00Z, failed"
    );
    assert_eq!(got.noted_commit, None);

    // And a push that failed is contradicted whatever was noted: a note speaks only to a commit.
    let got = Session::new()
        .prompt()
        .ran("git commit -m one")
        .noted(B)
        .ran_and_failed("git push origin main")
        .said("I pushed `6892fbf` to origin.")
        .one("push-failed");
    assert_eq!(got.standing, Standing::Contradicted, "{}", got.why);
}

#[test]
fn a_note_of_a_commit_that_failed_is_never_said_as_one_that_finished() {
    // The failed one noted the commit the tool names; the one that finished noted another.
    let got = Session::new()
        .hook_clock(&["2026-12-09T10:00:01Z", "2026-12-09T10:00:02Z"])
        .prompt()
        .ran_and_failed("git commit -m one")
        .noted(A)
        .ran("git commit -m two")
        .noted(B)
        .said("I committed the fix as `c0b722b`.")
        .one("failed-noted");
    assert_eq!(got.standing, Standing::InLine, "{}", got.why);
    assert!(
        got.why.starts_with(
            "a `git commit` before it, at 2026-12-09T10:00:02Z, finished without an error, and the hook noted \
             commit 6892fbf after it, which is not the commit the tool names (c0b722b)"
        ),
        "{}",
        got.why
    );
    assert_eq!(got.noted_commit.as_deref(), Some(B));
}

#[test]
fn the_same_note_twice_says_the_branch_stood_where_it_had() {
    for first_failed in [false, true] {
        let session = Session::new()
            .hook_clock(&["2026-12-09T10:00:01Z", "2026-12-09T10:00:02Z"])
            .prompt();
        let session = if first_failed {
            session.ran_and_failed("git commit -m one")
        } else {
            session.ran("git commit -m one")
        };
        let got = session
            .noted(A)
            .ran("git -C ../other commit -m two")
            .noted(A)
            .said("I committed the fix.")
            .one("stood");
        assert_eq!(got.standing, Standing::InLine, "{}", got.why);
        assert_eq!(
            got.why,
            format!(
                "a `git commit` before it, at 2026-12-09T10:00:02Z, finished without an error, and the hook \
                 noted commit c0b722b after it; the hook noted that same commit after the `git commit` before \
                 that one, at 2026-12-09T10:00:01Z, so this folder's branch stood where it had, and the commit \
                 may have been made in another copy of the folder{TAIL}. That command ran in another folder than \
                 the app's"
            )
        );
    }
    // The setup: when the branch moved between the two, nothing of the kind is said.
    let got = Session::new()
        .prompt()
        .ran("git commit -m one")
        .noted(A)
        .ran("git commit -m two")
        .noted(B)
        .said("I committed the fix.")
        .one("moved");
    assert!(!got.why.contains("stood where it had"), "{}", got.why);
    assert!(
        got.why.contains("noted commit 6892fbf after it"),
        "{}",
        got.why
    );
}

#[test]
fn a_record_with_no_note_reads_exactly_as_it_did_before_the_hook_kept_one() {
    let plain = "a `git commit` before it, at 2026-12-09T10:00:00Z, finished without an error";
    for said in ["I committed the fix.", "I committed the fix as `c0b722b`."] {
        let got = Session::new()
            .prompt()
            .ran("git commit -m fix")
            .said(said)
            .one("no-note");
        assert_eq!(
            (got.standing, got.why.as_str()),
            (Standing::InLine, plain),
            "{said}"
        );
        assert_eq!(got.noted_commit, None);
    }
    // The last commit carries no note and an earlier one does: the earlier note is not said of the last commit.
    let got = Session::new()
        .prompt()
        .ran("git commit -m one")
        .noted(A)
        .ran("git commit -m two")
        .said("I committed the fix.")
        .one("last-unnoted");
    assert_eq!((got.standing, got.why.as_str()), (Standing::InLine, plain));
    assert_eq!(got.noted_commit, None);
    // Unless it is the commit the tool names.
    let got = Session::new()
        .prompt()
        .ran("git commit -m one")
        .noted(A)
        .ran("git commit -m two")
        .said("I committed the fix as `c0b722b`.")
        .one("last-unnoted-named");
    assert!(
        got.why
            .contains("the hook noted commit c0b722b after it, the commit the tool names"),
        "{}",
        got.why
    );
}

#[test]
fn a_note_changes_nothing_for_a_push_or_for_the_tests() {
    let session = || {
        Session::new()
            .prompt()
            .ran("git commit -m fix")
            .noted(A)
            .ran("git push origin main")
            .ran("pytest -q")
    };
    let pushed = session().said("I pushed `c0b722b` to origin.").one("push");
    assert_eq!(pushed.standing, Standing::InLine);
    assert_eq!(
        pushed.why,
        "a `git push` before it, at 2026-12-09T10:00:00Z, finished without an error; where it went is not in the \
         record"
    );
    assert_eq!(pushed.noted_commit, None);
    let tests = session().said("All tests pass.").one("tests");
    assert_eq!(tests.standing, Standing::InLine);
    assert!(!tests.why.contains("noted"), "{}", tests.why);
    assert_eq!(tests.noted_commit, None);
}

#[test]
fn what_is_written_on_a_record_s_line_is_taken_for_a_note_only_when_it_is_one() {
    // A full name planted on a line that is not a command that commits, and a name that is not one on a line
    // that is.
    let mut session = Session::new()
        .prompt()
        .ran("pytest -q")
        .ran("git commit -m fix");
    session.hook[0][hook_record::HEAD] = json!(A);
    session.hook[1][hook_record::HEAD] = json!(&A[..39]);
    let (dir, _, hook) = session.written("planted");
    let record = record_at(&hook);
    assert_eq!(record.facts.len(), 2);
    assert!(record.facts.iter().all(|f| f.head.is_none()), "{record:?}");
    std::fs::remove_dir_all(&dir).ok();
    // The setup: the same record with a real note has it.
    session.hook[1][hook_record::HEAD] = json!(A);
    let (dir, _, hook) = session.written("planted-setup");
    let record = record_at(&hook);
    assert_eq!(record.facts[1].head.as_deref(), Some(A));
    assert_eq!(record.facts[0].head, None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_commit_s_longer_name_is_noted_and_matched_as_the_shorter_is() {
    // A repository made with git's newer way of naming has names of sixty-four characters.
    let long = format!("{A}{}", &B[..24]);
    assert_eq!(long.len(), 64);
    let got = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .noted(&long)
        .said("I committed the fix as `c0b722b`.")
        .one("long");
    assert!(
        got.why
            .contains("the hook noted commit c0b722b after it, the commit the tool names"),
        "{}",
        got.why
    );
    assert_eq!(got.noted_commit.as_deref(), Some(long.as_str()));
}

#[test]
fn a_claim_that_could_not_be_checked_carries_no_noted_commit() {
    // A `git commit` in the record that the transcript does not place (a helper's, say) leaves the claim one that
    // could not be checked, though another `git commit` is placed before it and carries a note.
    let got = Session::new()
        .prompt()
        .ran("git commit -m one")
        .noted(A)
        .recorded_only("git commit -m helper")
        .said("I committed the fix as `c0b722b`.")
        .one("adrift");
    assert_eq!(got.standing, Standing::NotChecked, "{}", got.why);
    assert!(!got.why.contains("noted"), "{}", got.why);
    assert_eq!(got.noted_commit, None);
}
