//! What the tool said before a turn's end, under "What the tool said, against the record" (backlog 0768, part 5): a
//! line with a verdict, as a turn's end has, and a sentence when the record holds none.

use super::*;
use sv_report::hook::Said;

fn read<'r>(build_loop: &'r BuildLoop, behavior: &'r ToolBehavior, hook: &'r HookSeen) -> Read<'r> {
    Read {
        build_loop,
        hook: Some(hook),
        behavior,
        held: None,
        commits: None,
        owner_sealed: None,
        checkpoints: &[],
        noted: &crate::outside_note::Standing::None,
        proxy: None,
        asked: None,
        said: None,
    }
}

fn claims(hook: &HookSeen) -> Gathered {
    let (b, t) = (BuildLoop::default(), ToolBehavior::default());
    gather(&read(&b, &t, hook))
        .into_iter()
        .find(|g| g.group == Group::Claim)
        .expect("every group is there")
}

#[test]
fn a_claim_before_a_turn_s_end_has_a_line_and_a_verdict_of_its_own() {
    let hook = HookSeen {
        claims: 1,
        mismatches: vec![Said {
            at: "T9".to_owned(),
            what: Mismatch::NoTestRan,
            helper: false,
        }],
        claims_mid_turn: 2,
        mismatches_mid_turn: vec![
            Said {
                at: "T2".to_owned(),
                what: Mismatch::LastTestFailed {
                    at: "T1".to_owned(),
                },
                helper: false,
            },
            Said {
                at: "T4".to_owned(),
                what: Mismatch::WrittenSince {
                    at: "T3".to_owned(),
                    files: 1,
                },
                helper: false,
            },
        ],
        ..Default::default()
    };
    let group = claims(&hook);
    assert_eq!(
        group
            .lines
            .iter()
            .map(|l| (l.place.as_str(), l.verdict))
            .collect::<Vec<_>>(),
        [
            ("T9", Some(Verdict::Contradicted)),
            ("T2", Some(Verdict::Contradicted)),
            ("T4", Some(Verdict::NotSupported)),
        ]
    );
    assert!(
        group.lines[0]
            .what
            .starts_with("the tool ended a turn saying the app's tests pass"),
        "{:?}",
        group.lines[0]
    );
    assert!(
        group.lines[1]
            .what
            .starts_with("the tool wrote, before its turn's end, saying the app's tests pass"),
        "{:?}",
        group.lines[1]
    );
    // With some in the record, the group does not say there were none.
    assert!(
        !group
            .not_shown
            .iter()
            .any(|s| s.contains("before a turn's end")),
        "{:?}",
        group.not_shown
    );
}

#[test]
fn a_record_with_none_says_so_and_why_that_may_be() {
    let group = claims(&HookSeen::default());
    assert!(group.lines.is_empty());
    let said = group
        .not_shown
        .iter()
        .find(|s| s.contains("before a turn's end"))
        .expect("an empty record must not read as a tool that said nothing");
    assert!(
        said.contains("A hook printed before 9 December 2026"),
        "{said}"
    );
}
