//! A claim that the tests pass, made after a test command Claude Code left running (backlog 0797): under "What the
//! tool said, against the record" it is "not supported by the record", never "contradicted", since the record
//! neither bears it out nor shows otherwise.

use super::*;
use sv_report::hook::Said;

fn claims(hook: &HookSeen) -> Gathered {
    let (build_loop, behavior) = (BuildLoop::default(), ToolBehavior::default());
    let read = Read {
        build_loop: &build_loop,
        hook: Some(hook),
        behavior: &behavior,
        held: None,
        commits: None,
        owner_sealed: None,
        checkpoints: &[],
        noted: &crate::outside_note::Standing::None,
        proxy: None,
        asked: None,
        said: None,
    };
    gather(&read)
        .into_iter()
        .find(|g| g.group == Group::Claim)
        .expect("every group is there")
}

#[test]
fn a_claim_after_a_test_left_running_is_not_supported_and_never_contradicted() {
    let left = |at: &str, claim_at: &str| Said {
        at: claim_at.to_owned(),
        what: Mismatch::LeftRunning { at: at.to_owned() },
        helper: false,
    };
    let group = claims(&HookSeen {
        claims: 1,
        mismatches: vec![left("T1", "T2")],
        claims_mid_turn: 1,
        mismatches_mid_turn: vec![left("T3", "T4")],
        ..Default::default()
    });
    assert_eq!(
        group
            .lines
            .iter()
            .map(|l| (l.place.as_str(), l.verdict))
            .collect::<Vec<_>>(),
        [
            ("T2", Some(Verdict::NotSupported)),
            ("T4", Some(Verdict::NotSupported)),
        ]
    );
    assert!(
        group.lines[0].what.ends_with(
            "saying the app's tests pass; the last test command before it, at T1, was started and left running, \
             and how it ended is not recorded"
        ),
        "{:?}",
        group.lines[0]
    );
    assert!(
        group.lines.iter().all(|l| !l.what.contains("finished")),
        "{:?}",
        group.lines
    );
}
