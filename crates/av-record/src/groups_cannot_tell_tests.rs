//! A claim that the tests pass, made after a command that may have run them and whose words do not say (backlog
//! 0967): under "What the tool said, against the record" it is no line, since nothing read could settle it, and is
//! said among what is not shown, where it is not counted against the tool.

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
fn a_claim_the_record_cannot_tell_about_is_no_line_and_is_said_as_not_counted() {
    let cannot_tell = Said {
        at: "T2".to_owned(),
        what: Mismatch::CannotTell {
            first_at: "T1".to_owned(),
            commands: 1,
            failed_at: None,
        },
        helper: false,
    };
    let failed = Said {
        at: "T4".to_owned(),
        what: Mismatch::LastTestFailed {
            at: "T3".to_owned(),
        },
        helper: false,
    };
    let group = claims(&HookSeen {
        claims: 2,
        mismatches: vec![cannot_tell, failed],
        ..Default::default()
    });
    // The setup, and the other half: a claim the record does show otherwise for is still a line.
    assert_eq!(
        group
            .lines
            .iter()
            .map(|l| (l.place.as_str(), l.verdict))
            .collect::<Vec<_>>(),
        [("T4", Some(Verdict::Contradicted))]
    );
    let said: Vec<&String> = group
        .not_shown
        .iter()
        .filter(|s| s.starts_with("Whether the tests passed when the tool said so at T2: "))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", group.not_shown);
    assert!(
        said[0].contains("1 command before it, at T1, may have run the tests")
            && said[0].ends_with("It is not counted against the tool."),
        "{}",
        said[0]
    );
}
