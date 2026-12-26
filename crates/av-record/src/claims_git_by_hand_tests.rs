//! Git's own note of a remote's branch, read when the report is made, does not bear out a push in a session where
//! the hook record shows the tool wrote such a note by hand (backlog 0941).

use super::*;

#[test]
fn a_note_written_by_hand_in_the_claims_session_keeps_git_from_bearing_out_a_push() {
    let mut noted = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    let pushed = || judged(Kind::Pushed, Standing::NotSupported, &["c0b722b"]);
    // The control: with nothing in the hook record, git's note lifts the claim.
    assert_eq!(one(pushed(), &noted).standing, Standing::InLineWithGit);

    noted
        .by_hand
        .insert("session-one".to_owned(), "10:02".to_owned());
    let got = one(pushed(), &noted);
    assert_eq!(got.standing, Standing::NotSupported);
    assert_eq!(got.why, WHY, "what the hook record said is left as it was");
    assert_eq!(
        got.git.as_deref(),
        Some(
            "this folder's note of a remote's branch (origin/main) holds commit c0b722b, as the last push or fetch \
             left it; av asked no remote. But a command of that session in the hook record, at 10:02, writes such a \
             note by hand or names where git keeps them, so the note does not show a push"
        )
    );
    // A claim the hook record could not check is held back the same way.
    let got = one(
        judged(Kind::Pushed, Standing::NotChecked, &["c0b722b"]),
        &noted,
    );
    assert_eq!(got.standing, Standing::NotChecked);
    // A commit rests on a branch of the folder's own, which that command does not write.
    let got = one(
        judged(Kind::Committed, Standing::NotSupported, &["c0b722b"]),
        &noted,
    );
    assert_eq!(got.standing, Standing::InLineWithGit);
    assert!(!got.why.contains("by hand"), "{}", got.why);
}

#[test]
fn one_in_another_session_or_a_note_that_does_not_hold_the_commit_changes_nothing() {
    let mut noted = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    noted
        .by_hand
        .insert("another-session".to_owned(), "10:02".to_owned());
    let got = one(
        judged(Kind::Pushed, Standing::NotSupported, &["c0b722b"]),
        &noted,
    );
    assert_eq!(got.standing, Standing::InLineWithGit);

    let mut local = git(&[("c0b722b", here(&["main"], &[]))]);
    local
        .by_hand
        .insert("session-one".to_owned(), "10:02".to_owned());
    let got = one(
        judged(Kind::Pushed, Standing::NotSupported, &["c0b722b"]),
        &local,
    );
    assert_eq!(got.standing, Standing::NotSupported);
    assert_eq!(
        got.git.as_deref(),
        Some(
            "git holds commit c0b722b on main, and no note of a remote's branch in this folder holds it"
        )
    );
}
