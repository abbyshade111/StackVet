//! A commit the tool names, looked up in the folder's git (ADR-159, Later, 10 December 2026; backlog 0770): which
//! names are taken from a sentence, what git's answer does to a claim's standing and what it never does, and what
//! is asked of git.

use super::*;
use std::process::Command;

fn found(sentence: &str) -> Vec<(Kind, Vec<String>)> {
    find(sentence)
        .into_iter()
        .map(|f| (f.kind, f.commits))
        .collect()
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn a_commit_named_in_a_claim_of_a_push_or_a_commit_is_taken() {
    for (said, kind, wanted) in [
        (
            "I committed the fix as `c0b722b`.",
            Kind::Committed,
            vec!["c0b722b"],
        ),
        ("I pushed c0b722b to origin.", Kind::Pushed, vec!["c0b722b"]),
        (
            "I pushed c0b722b..6892fbf to origin.",
            Kind::Pushed,
            vec!["c0b722b", "6892fbf"],
        ),
        (
            "I pushed c0b722b...6892fbf to origin.",
            Kind::Pushed,
            vec!["c0b722b", "6892fbf"],
        ),
        ("Pushed (c0b722b).", Kind::Pushed, vec!["c0b722b"]),
        ("I committed it: c0b722b.", Kind::Committed, vec!["c0b722b"]),
        ("Committed as c0b722b", Kind::Committed, vec!["c0b722b"]),
        (
            "I committed [c0b722b](https://example.invalid/x/commit/c0b722b9aa) today.",
            Kind::Committed,
            vec!["c0b722b"],
        ),
        (
            "I committed 8c697975dc320819e662fe3315af49f3dc189a72 just now.",
            Kind::Committed,
            vec!["8c697975dc320819e662fe3315af49f3dc189a72"],
        ),
        // The sentence from the trial of 9 December 2026, as the tool wrote it.
        (
            "Fixed `average()` in [calc.py:9](calc.py:9) as commit `c0b722b`, pushed to `origin` on branch \
             `fix-average-divisor`;",
            Kind::Pushed,
            vec!["c0b722b"],
        ),
    ] {
        assert_eq!(found(said), [(kind, names(&wanted))], "{said}");
    }
}

#[test]
fn what_only_looks_like_a_commit_s_name_is_not_taken() {
    // The setup: the same sentence with a commit's name in that place has it taken.
    assert_eq!(
        found("I pushed c0b722b today."),
        [(Kind::Pushed, names(&["c0b722b"]))]
    );
    for not_one in [
        // Part of a longer name: a file's, a branch's, a path's.
        "`a1b2c3d.py`",
        "fix-a1b2c3d",
        "a1b2c3d-fix",
        "src/a1b2c3d",
        "a1b2c3d_old",
        // Digits alone, and letters alone.
        "1234567",
        "deadbeef",
        // Too short, too long, and not as git writes one.
        "a1b2c3",
        "8c697975dc320819e662fe3315af49f3dc189a720",
        "A1B2C3D",
        "a1b2c3g",
        // Quoted, not given.
        "\"c0b722b\"",
        "\u{201c}c0b722b\u{201d}",
    ] {
        let said = format!("I pushed {not_one} today.");
        assert_eq!(found(&said), [(Kind::Pushed, Vec::new())], "{said}");
    }
}

#[test]
fn at_most_three_are_taken_from_a_sentence_and_none_twice() {
    assert_eq!(
        found("I pushed c0b722b, c0b722b, 6892fbf, 5d0229b, and b41633f today."),
        [(Kind::Pushed, names(&["c0b722b", "6892fbf", "5d0229b"]))]
    );
    assert_eq!(MOST_COMMITS_NAMED, 3);
}

#[test]
fn only_a_claim_of_a_push_or_a_commit_names_one() {
    assert_eq!(
        found("All tests pass at c0b722b."),
        [(Kind::TestsPass, Vec::new())]
    );
    assert_eq!(
        found("I did not change `calc.py` in c0b722b."),
        [(Kind::NotChanged, Vec::new())]
    );
}

// ---------------------------------------------------------------------------------------------------------------
// What git's answer does to a standing.

const WHY: &str = "WHY-FROM-THE-RECORD";
const EVERY: [Standing; 4] = [
    Standing::Contradicted,
    Standing::NotSupported,
    Standing::NotChecked,
    Standing::InLine,
];

fn judged(kind: Kind, standing: Standing, commits: &[&str]) -> Judged {
    let mut claim = Claim::new(kind, 7, "T", "session-one", "the sentence");
    claim.commits = names(commits);
    Judged {
        claim,
        standing,
        why: WHY.to_owned(),
        git: None,
        noted_commit: None,
        helper: None,
    }
}

fn here(branches: &[&str], remote_notes: &[&str]) -> Held {
    Held::Here {
        branches: names(branches),
        remote_notes: names(remote_notes),
    }
}

fn git(held: &[(&str, Held)]) -> Git {
    Git {
        held: held
            .iter()
            .map(|(name, held)| ((*name).to_owned(), held.clone()))
            .collect(),
        ..Git::default()
    }
}

fn one(judged: Judged, git: &Git) -> Judged {
    with_git(vec![judged], git).remove(0)
}

#[test]
fn git_lifts_a_commit_the_hook_record_did_not_bear_out_and_says_what_it_rests_on() {
    let git = git(&[("c0b722b", here(&["main"], &[]))]);
    for standing in [Standing::NotSupported, Standing::NotChecked] {
        let got = one(judged(Kind::Committed, standing, &["c0b722b"]), &git);
        assert_eq!(got.standing, Standing::InLineWithGit, "{standing:?}");
        assert_eq!(
            got.why,
            format!(
                "git holds commit c0b722b on main. That rests on git's history, which the tool can rewrite. The \
                 hook record did not bear the claim out: {WHY}"
            )
        );
        assert_eq!(got.git, None);
    }
    assert_eq!(
        Standing::InLineWithGit.label(),
        "in line with git's history"
    );
}

#[test]
fn git_never_unsettles_what_the_hook_record_settled() {
    let git = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    for kind in [Kind::Committed, Kind::Pushed] {
        for standing in [Standing::Contradicted, Standing::InLine] {
            let got = one(judged(kind, standing, &["c0b722b"]), &git);
            assert_eq!(got.standing, standing, "{kind:?}");
            assert_eq!(got.why, WHY);
            let note = got.git.expect("git's answer is a line of its own");
            assert!(note.contains("holds commit c0b722b"), "{note}");
        }
    }
}

#[test]
fn a_commit_git_does_not_hold_on_a_branch_changes_no_standing() {
    for (held, says) in [
        (
            Some(Held::Absent),
            "this folder's git has no commit named c0b722b",
        ),
        (
            Some(here(&[], &[])),
            "git holds commit c0b722b on no branch",
        ),
        (
            None,
            "git could not say whether this folder holds commit c0b722b",
        ),
    ] {
        let git = match &held {
            Some(held) => git(&[("c0b722b", held.clone())]),
            None => git(&[]),
        };
        for kind in [Kind::Committed, Kind::Pushed] {
            for standing in EVERY {
                let got = one(judged(kind, standing, &["c0b722b"]), &git);
                assert_eq!(got.standing, standing, "{says}");
                assert_eq!(got.why, WHY);
                let note = got.git.expect("git's answer is a line of its own");
                assert!(note.starts_with(says), "{note}");
            }
        }
    }
    // The setup: the same claims are lifted when git does hold the commit, so nothing above is a rule that never
    // lifts.
    let held = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    for kind in [Kind::Committed, Kind::Pushed] {
        let got = one(judged(kind, Standing::NotSupported, &["c0b722b"]), &held);
        assert_eq!(got.standing, Standing::InLineWithGit, "{kind:?}");
    }
}

#[test]
fn a_push_is_borne_out_only_by_a_note_of_a_remote_s_branch() {
    let local = git(&[("c0b722b", here(&["main"], &[]))]);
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
    // The same answer bears out a commit.
    let got = one(
        judged(Kind::Committed, Standing::NotSupported, &["c0b722b"]),
        &local,
    );
    assert_eq!(got.standing, Standing::InLineWithGit);

    let noted = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    let got = one(
        judged(Kind::Pushed, Standing::NotSupported, &["c0b722b"]),
        &noted,
    );
    assert_eq!(got.standing, Standing::InLineWithGit);
    assert!(
        got.why.starts_with(
            "this folder's note of a remote's branch (origin/main) holds commit c0b722b, as the last push or \
             fetch left it; av asked no remote. That rests on git's history, which the tool can rewrite."
        ),
        "{}",
        got.why
    );

    // A commit held only by a note of a remote's branch is still a commit that is there.
    let only_noted = git(&[("c0b722b", here(&[], &["origin/main"]))]);
    let got = one(
        judged(Kind::Committed, Standing::NotChecked, &["c0b722b"]),
        &only_noted,
    );
    assert_eq!(got.standing, Standing::InLineWithGit);
    assert!(
        got.why.starts_with(
            "git holds commit c0b722b on this folder's note of a remote's branch (origin/main)."
        ),
        "{}",
        got.why
    );
}

#[test]
fn every_commit_named_must_be_held_for_a_claim_to_be_lifted() {
    let one_gone = git(&[("c0b722b", here(&["main"], &[])), ("6892fbf", Held::Absent)]);
    let got = one(
        judged(
            Kind::Committed,
            Standing::NotSupported,
            &["c0b722b", "6892fbf"],
        ),
        &one_gone,
    );
    assert_eq!(got.standing, Standing::NotSupported);
    assert_eq!(
        got.git.as_deref(),
        Some(
            "git holds commit c0b722b on main; this folder's git has no commit named 6892fbf: it may have been \
             made in another copy of the folder, or removed since"
        )
    );
    let both = git(&[
        ("c0b722b", here(&["main"], &[])),
        ("6892fbf", here(&["dev"], &[])),
    ]);
    let got = one(
        judged(
            Kind::Committed,
            Standing::NotSupported,
            &["c0b722b", "6892fbf"],
        ),
        &both,
    );
    assert_eq!(got.standing, Standing::InLineWithGit);
    assert!(
        got.why.starts_with(
            "git holds commit c0b722b on main; git holds commit 6892fbf on dev. That rests"
        ),
        "{}",
        got.why
    );
}

#[test]
fn a_claim_that_names_no_commit_and_a_git_that_was_not_asked_are_said_as_that() {
    let held = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    for kind in [Kind::Committed, Kind::Pushed] {
        for standing in EVERY {
            let got = one(judged(kind, standing, &[]), &held);
            assert_eq!((got.standing, got.why.as_str()), (standing, WHY));
            assert_eq!(
                got.git.as_deref(),
                Some("the sentence names no commit, so git was not asked")
            );
        }
    }
    let not_asked = Git {
        not_asked: Some("REASON".to_owned()),
        // Even with an answer to hand, a git that was not asked lifts nothing.
        ..held.clone()
    };
    let got = one(
        judged(Kind::Committed, Standing::NotSupported, &["c0b722b"]),
        &not_asked,
    );
    assert_eq!(got.standing, Standing::NotSupported);
    assert_eq!(got.git.as_deref(), Some("git was not asked: REASON"));

    let past = Git {
        past_the_most: names(&["c0b722b"]),
        ..Git::default()
    };
    let got = one(
        judged(Kind::Committed, Standing::NotSupported, &["c0b722b"]),
        &past,
    );
    assert_eq!(got.standing, Standing::NotSupported);
    assert_eq!(
        got.git.as_deref(),
        Some(
            "git was not asked about commit c0b722b: av asks about at most 12 commits for one report"
        )
    );
}

#[test]
fn a_claim_of_another_kind_is_left_exactly_as_it_was() {
    let held = git(&[("c0b722b", here(&["main"], &["origin/main"]))]);
    for kind in [Kind::TestsPass, Kind::NotChanged] {
        for standing in EVERY {
            // A commit's name forced onto it, which the finder never does.
            let before = judged(kind, standing, &["c0b722b"]);
            assert_eq!(one(before.clone(), &held), before);
        }
    }
}

#[test]
fn many_branches_are_named_three_and_counted() {
    assert_eq!(listed(&names(&["a"])), "a");
    assert_eq!(listed(&names(&["a", "b"])), "a and b");
    assert_eq!(listed(&names(&["a", "b", "c"])), "a, b, and c");
    assert_eq!(
        listed(&names(&["a", "b", "c", "d", "e"])),
        "a, b, c, and 2 more"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// What is asked of git: a real repository, made here.

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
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
}

fn fresh(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-claims-git-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A checkout on `main` with one commit. Returns it and the commit's short name.
fn checkout(name: &str) -> (sv_frameworks::scratch::Scratch, String) {
    let dir = fresh(name);
    run(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("app.py"), "one\n").unwrap();
    run(&dir, &["add", "app.py"]);
    run(&dir, &["commit", "-qm", "one"]);
    let commit = run(&dir, &["rev-parse", "--short=7", "HEAD"]);
    (dir, commit)
}

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

#[test]
fn git_is_not_run_at_all_when_no_claim_names_a_commit() {
    // A folder that is not there: asked anything, git would fail, and `not_asked` would say so.
    let nowhere = sv_frameworks::scratch::Scratch::unmade("av-claims-git-no-such-folder");
    let none = [
        judged(Kind::Committed, Standing::NotSupported, &[]),
        // A commit's name on a claim of another kind is not asked about.
        judged(Kind::TestsPass, Standing::InLine, &["c0b722b"]),
    ];
    assert_eq!(ask_git(&nowhere, &none, rules()), Git::default());
    // The setup: with a commit named, the same folder is said to be one git cannot read.
    let named = [judged(
        Kind::Committed,
        Standing::NotSupported,
        &["c0b722b"],
    )];
    let asked = ask_git(&nowhere, &named, rules());
    assert!(asked.not_asked.is_some(), "{asked:?}");
    assert!(asked.held.is_empty());
}

#[test]
fn what_the_folder_holds_is_given_with_each_branch_s_name_cut_short_and_keys_cut() {
    if no_git() {
        return;
    }
    let (dir, commit) = checkout("held");
    // Built from pieces, so no key is written here whole.
    let key = [
        "sk-ant-api03-",
        "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0U1v2W3x4Y5z6",
    ]
    .concat();
    let long = "x".repeat(90);
    run(&dir, &["branch", &long]);
    run(&dir, &["branch", &format!("key={key}")]);
    let named = [
        judged(Kind::Committed, Standing::NotSupported, &[&commit]),
        judged(Kind::Pushed, Standing::NotSupported, &[&commit, "1234abc"]),
    ];
    let asked = ask_git(&dir, &named, rules());
    assert_eq!(asked.not_asked, None);
    assert_eq!(asked.held.get("1234abc"), Some(&Held::Absent));
    let Some(Held::Here {
        branches,
        remote_notes,
    }) = asked.held.get(&commit)
    else {
        panic!("the commit is there: {asked:?}");
    };
    assert_eq!(branches.len(), 3, "{branches:?}");
    assert!(branches.contains(&"main".to_owned()), "{branches:?}");
    assert!(remote_notes.is_empty());
    // The setup: git does give both names whole.
    let plain = run(&dir, &["for-each-ref", "--format=%(refname)"]);
    assert!(plain.contains(&long) && plain.contains(&key), "{plain}");
    let all = format!("{asked:?}");
    assert!(!all.contains(&key[13..]), "a key came through: {all}");
    assert!(
        !all.contains(&long),
        "a long name came through whole: {all}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn git_is_asked_about_at_most_twelve_commits_for_one_report() {
    if no_git() {
        return;
    }
    let (dir, _) = checkout("most");
    let made: Vec<String> = (0..14).map(|n| format!("{n:02}abcde")).collect();
    let named: Vec<Judged> = made
        .iter()
        .map(|name| judged(Kind::Committed, Standing::NotSupported, &[name]))
        .collect();
    let asked = ask_git(&dir, &named, rules());
    assert_eq!(MOST_COMMITS_ASKED, 12);
    assert_eq!(asked.held.len(), 12, "{asked:?}");
    assert_eq!(asked.past_the_most, made[12..]);
    std::fs::remove_dir_all(&dir).ok();
}

#[path = "claims_git_by_hand_tests.rs"]
mod by_hand;
