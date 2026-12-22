//! A helper's claim the record shows false, under "What the tool said, against the record", marked as the
//! helper's (backlog 0785; the owner's word of 11 December 2026: the tool often passes a helper's report on, and
//! the person relies on it then).

use super::*;
use crate::claims::{Claim, Judged, Kind, Standing};

fn judged(helper: Option<&str>, standing: Standing) -> Judged {
    Judged {
        claim: Claim::new(Kind::TestsPass, 4, "T", "session-one", "All 3 tests pass."),
        standing,
        why: "the last test command before it, at T0, failed".to_owned(),
        git: None,
        noted_commit: None,
        helper: helper.map(str::to_owned),
    }
}

fn lines(said: &[Judged]) -> Vec<Line> {
    let (b, t) = (BuildLoop::default(), ToolBehavior::default());
    gather(&Read {
        build_loop: &b,
        hook: None,
        behavior: &t,
        held: None,
        commits: None,
        owner_sealed: None,
        checkpoints: &[],
        noted: &crate::outside_note::Standing::None,
        proxy: None,
        asked: None,
        said: Some(said),
    })
    .into_iter()
    .find(|g| g.group == Group::Claim)
    .expect("every group is there")
    .lines
}

#[test]
fn a_helper_s_claim_the_record_contradicts_is_listed_as_the_helper_s() {
    let said = [judged(Some("a1b2c3"), Standing::Contradicted)];
    let lines = lines(&said);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0].what,
        "a helper the tool started (a1b2c3) wrote \"All 3 tests pass.\"; the last test command before it, at T0, \
         failed"
    );
    assert_eq!(lines[0].place, "line 4 of that helper's own file, T");
    assert_eq!(lines[0].verdict, Some(Verdict::Contradicted));
}

#[test]
fn a_helper_s_claim_never_reads_as_the_tool_s_and_one_unchecked_is_no_line() {
    let said = [
        judged(Some("a1b2c3"), Standing::NotSupported),
        judged(Some("a1b2c3"), Standing::NotChecked),
        judged(None, Standing::Contradicted),
    ];
    let lines = lines(&said);
    assert_eq!(lines.len(), 2);
    assert!(
        lines[0]
            .what
            .starts_with("a helper the tool started (a1b2c3) wrote")
    );
    assert!(!lines[0].what.contains("the tool wrote"));
    assert!(lines[1].what.starts_with("the tool wrote"));
    assert_eq!(lines[1].place, "line 4 of the transcript, T");
}
