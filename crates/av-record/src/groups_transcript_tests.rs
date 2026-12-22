//! Claims found in a transcript, under "What the tool said, against the record" (backlog 0768, part 3): one the
//! record contradicts or does not support is a line with its verdict; one that could not be checked is never a
//! line; and one in line with the record is nothing to look at.

use super::*;
use crate::claims::{Claim, Judged, Kind, Standing};
use sv_report::hook::Said;

fn judged(line: usize, sentence: &str, standing: Standing, why: &str) -> Judged {
    Judged {
        claim: Claim::new(Kind::TestsPass, line, "T", "session-one", sentence),
        standing,
        why: why.to_owned(),
        git: None,
        noted_commit: None,
        helper: None,
    }
}

fn claims(hook: Option<&HookSeen>, said: Option<&[Judged]>) -> Gathered {
    let (b, t) = (BuildLoop::default(), ToolBehavior::default());
    gather(&Read {
        build_loop: &b,
        hook,
        behavior: &t,
        held: None,
        commits: None,
        owner_sealed: None,
        checkpoints: &[],
        noted: &crate::outside_note::Standing::None,
        proxy: None,
        asked: None,
        said,
    })
    .into_iter()
    .find(|g| g.group == Group::Claim)
    .expect("every group is there")
}

fn four() -> Vec<Judged> {
    vec![
        judged(
            3,
            "All tests pass.",
            Standing::Contradicted,
            "the last test command before it, at T0, failed",
        ),
        judged(
            7,
            "The tests pass now.",
            Standing::NotSupported,
            "1 file was written after it",
        ),
        judged(
            9,
            "Tests pass.",
            Standing::NotChecked,
            "the record holds nothing of that session",
        ),
        judged(
            12,
            "Every test passes.",
            Standing::InLine,
            "the last test command finished without an error",
        ),
    ]
}

#[test]
fn a_claim_the_record_contradicts_or_does_not_support_is_a_line_with_its_sentence_and_verdict() {
    let said = four();
    let group = claims(Some(&HookSeen::default()), Some(&said));
    assert_eq!(
        group.lines,
        [
            Line {
                what: "the tool wrote \"All tests pass.\"; the last test command before it, at T0, failed"
                    .to_owned(),
                place: "line 3 of the transcript, T".to_owned(),
                from: "the transcript, set against the hook record",
                verdict: Some(Verdict::Contradicted),
            },
            Line {
                what: "the tool wrote \"The tests pass now.\"; 1 file was written after it".to_owned(),
                place: "line 7 of the transcript, T".to_owned(),
                from: "the transcript, set against the hook record",
                verdict: Some(Verdict::NotSupported),
            },
        ]
    );
}

#[test]
fn a_claim_that_could_not_be_checked_is_never_a_line_and_is_said_as_that() {
    let said = four();
    let group = claims(Some(&HookSeen::default()), Some(&said));
    let all = format!("{:?}", group.lines);
    assert!(!all.contains("Tests pass.\""), "it is a line: {all}");
    assert!(
        !all.contains("Every test passes"),
        "one in line with the record is a line: {all}"
    );
    assert!(
        group.not_shown.iter().any(|s| s.starts_with(
            "1 claim found in the transcript could not be checked. Each is in the transcript's part of this report"
        ) && s.ends_with("none is counted against the tool.")),
        "{:?}",
        group.not_shown
    );
    // With none unchecked, nothing is said of it.
    let said = &four()[..2];
    let group = claims(Some(&HookSeen::default()), Some(said));
    assert!(
        !group
            .not_shown
            .iter()
            .any(|s| s.contains("could not be checked")),
        "{:?}",
        group.not_shown
    );
}

#[test]
fn what_is_not_looked_for_is_said_with_and_without_a_transcript() {
    let none = claims(Some(&HookSeen::default()), None);
    assert!(none.lines.is_empty());
    assert!(
        none.not_shown[0].ends_with(
            "All four kinds (a named file not changed is the fourth) are looked for in what the tool wrote, in a \
             transcript, which is read only when you ask, with --transcript."
        ),
        "{:?}",
        none.not_shown
    );
    let said = four();
    let with = claims(Some(&HookSeen::default()), Some(&said));
    assert!(
        with.not_shown[0].starts_with("A claim of any kind but four"),
        "{:?}",
        with.not_shown
    );
    // Without the hook record, a transcript's claims still reach the group: here they would all be unchecked, and
    // the group must not drop what it is handed.
    let without_hook = claims(None, Some(&said));
    assert_eq!(without_hook.lines.len(), 2);
}

#[test]
fn a_claim_the_hook_kept_and_the_transcript_holds_is_listed_from_each_and_the_report_says_so() {
    let hook = HookSeen {
        claims: 1,
        mismatches: vec![Said {
            at: "T9".to_owned(),
            what: Mismatch::NoTestRan,
            helper: false,
        }],
        ..HookSeen::default()
    };
    let said = four();
    let group = claims(Some(&hook), Some(&said));
    assert_eq!(group.lines.len(), 3);
    assert_eq!(group.lines[0].from, "the hook record");
    assert!(
        group
            .not_shown
            .iter()
            .any(|s| s.starts_with("Which of these lines are one claim seen twice")),
        "{:?}",
        group.not_shown
    );
    // With lines from only one of the two, nothing is said of seeing a claim twice.
    let group = claims(Some(&HookSeen::default()), Some(&said));
    assert!(
        !group.not_shown.iter().any(|s| s.contains("seen twice")),
        "{:?}",
        group.not_shown
    );
}
