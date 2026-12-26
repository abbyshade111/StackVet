//! The lines a kept claim of a push or a commit adds under what the tool said, against the record (backlog 0806).

use super::*;
use crate::claims::Kind;
use crate::kept_against::{Beside, Last, Seen};

fn gathered(lines: Vec<Line>, not_shown: Vec<String>) -> Vec<Gathered> {
    Group::ALL
        .into_iter()
        .map(|group| Gathered {
            group,
            lines: if group == Group::Claim {
                lines.clone()
            } else {
                Vec::new()
            },
            not_shown: if group == Group::Claim {
                not_shown.clone()
            } else {
                Vec::new()
            },
        })
        .collect()
}

fn line(what: &str, from: &'static str, verdict: Verdict) -> Line {
    Line {
        what: what.to_owned(),
        place: "T".to_owned(),
        from,
        verdict: Some(verdict),
    }
}

fn beside(kind: Kind, turn_end: bool, last: Last) -> Beside {
    Beside {
        kind,
        session: "s".to_owned(),
        at: "T9".to_owned(),
        turn_end,
        last,
        by: None,
        other: None,
    }
}

fn claim_group(all: &[Gathered]) -> &Gathered {
    all.iter()
        .find(|g| g.group == Group::Claim)
        .expect("the group of claims")
}

#[test]
fn each_kept_claim_to_read_is_a_line_that_is_never_contradicted() {
    let kept = Seen {
        kept: 3,
        failed: 1,
        no_end: 1,
        none: 1,
        to_read: vec![
            beside(
                Kind::Pushed,
                true,
                Last::Failed {
                    ran_at: "T1".to_owned(),
                },
            ),
            beside(Kind::Committed, false, Last::None),
            beside(
                Kind::Pushed,
                true,
                Last::NoEnd {
                    ran_at: "T5".to_owned(),
                },
            ),
        ],
        ..Default::default()
    };
    let all = with_kept(gathered(Vec::new(), Vec::new()), &kept);
    let group = claim_group(&all);
    assert_eq!(group.lines.len(), 3);
    for line in &group.lines {
        assert_eq!(line.verdict, Some(Verdict::NotSupported), "{}", line.what);
        assert_eq!((line.from, line.place.as_str()), (FROM_HOOK, "T9"));
    }
    assert_eq!(
        group.lines[0].what,
        "the tool ended a turn saying something was pushed; the last `git push` before it, at T1, failed"
    );
    assert!(
        group.lines[1].what.starts_with(
            "the tool wrote, before its turn's end, saying something was committed; no `git commit` is among that \
             session's recorded commands before it. One made another way"
        ),
        "{}",
        group.lines[1].what
    );
    assert!(
        group.lines[2]
            .what
            .contains("the last `git push` before it, at T5, has no end in the record"),
        "{}",
        group.lines[2].what
    );
    // With no transcript's line beside them, nothing is said of a claim seen twice.
    assert!(group.not_shown.is_empty(), "{:?}", group.not_shown);
    // And the other groups are as they were.
    assert!(
        all.iter()
            .filter(|g| g.group != Group::Claim)
            .all(|g| g.lines.is_empty())
    );
}

#[test]
fn a_claim_borne_out_adds_no_line_and_changes_nothing() {
    let before = gathered(
        vec![line(
            "a line of the hook's",
            FROM_HOOK,
            Verdict::Contradicted,
        )],
        vec!["something not shown".to_owned()],
    );
    let kept = Seen {
        kept: 1,
        finished: 1,
        not_changed: 4,
        ..Default::default()
    };
    assert_eq!(with_kept(before.clone(), &kept), before);
    // Even one handed in the list by mistake is not a line.
    let odd = Seen {
        to_read: vec![beside(
            Kind::Pushed,
            true,
            Last::Finished {
                ran_at: "T1".to_owned(),
            },
        )],
        ..Default::default()
    };
    assert_eq!(with_kept(before.clone(), &odd), before);
}

#[test]
fn the_lines_go_after_the_hook_s_own_and_before_the_transcript_s_and_seen_twice_is_said_once() {
    let kept = Seen {
        kept: 1,
        failed: 1,
        to_read: vec![beside(
            Kind::Pushed,
            true,
            Last::Failed {
                ran_at: "T1".to_owned(),
            },
        )],
        ..Default::default()
    };
    let before = gathered(
        vec![
            line("about the tests", FROM_HOOK, Verdict::Contradicted),
            line(
                "from the transcript",
                FROM_TRANSCRIPT,
                Verdict::Contradicted,
            ),
        ],
        Vec::new(),
    );
    let all = with_kept(before, &kept);
    let group = claim_group(&all);
    let order: Vec<&str> = group.lines.iter().map(|l| l.from).collect();
    assert_eq!(order, [FROM_HOOK, FROM_HOOK, FROM_TRANSCRIPT]);
    assert!(group.lines[1].what.contains("something was pushed"));
    assert_eq!(group.not_shown, [SEEN_TWICE.to_owned()]);
    // Already said: not said again.
    let said = gathered(
        vec![line(
            "from the transcript",
            FROM_TRANSCRIPT,
            Verdict::Contradicted,
        )],
        vec![SEEN_TWICE.to_owned()],
    );
    assert_eq!(
        claim_group(&with_kept(said, &kept)).not_shown,
        [SEEN_TWICE.to_owned()]
    );
}

#[test]
fn the_ones_past_the_list_are_said_as_not_shown() {
    let kept = Seen {
        kept: 23,
        none: 23,
        to_read: vec![beside(Kind::Pushed, true, Last::None)],
        more: 3,
        ..Default::default()
    };
    let all = with_kept(gathered(Vec::new(), Vec::new()), &kept);
    let not_shown = &claim_group(&all).not_shown;
    assert_eq!(not_shown.len(), 1);
    assert!(
        not_shown[0].starts_with(
            "3 more claims of a push or a commit that the hook kept, past the 20 listed"
        )
    );
}

#[test]
fn a_hidden_one_the_hooks_note_bears_out_adds_no_line_and_one_it_does_not_adds_a_line_with_what_was_noted()
 {
    // Backlog 0861: a push or a commit written so that its command ends without an error whatever it did.
    let hidden = |borne_out| {
        Last::Hidden {
        ran_at: "T1".to_owned(),
        borne_out,
        shown: "was written so that the command ends without an error whatever the push did (why); what was noted"
            .to_owned(),
    }
    };
    let kept = Seen {
        kept: 2,
        hidden_borne_out: 1,
        hidden: 1,
        to_read: vec![
            beside(Kind::Pushed, true, hidden(true)),
            beside(Kind::Pushed, true, hidden(false)),
        ],
        ..Default::default()
    };
    let all = with_kept(gathered(Vec::new(), Vec::new()), &kept);
    let group = claim_group(&all);
    assert_eq!(group.lines.len(), 1, "{:?}", group.lines);
    assert_eq!(group.lines[0].verdict, Some(Verdict::NotSupported));
    assert_eq!(
        group.lines[0].what,
        "the tool ended a turn saying something was pushed; the last `git push` before it, at T1, was written so \
         that the command ends without an error whatever the push did (why); what was noted"
    );
}
