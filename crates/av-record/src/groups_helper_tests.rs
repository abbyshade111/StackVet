//! Under "What the tool said, against the record": a claim set against a test command that a helper ran says so
//! (backlog 0785; ADR-122, Later, 11 December 2026), and its verdict is what it was.

use super::*;
use sv_report::hook::Said;

fn claims(hook: &HookSeen) -> Gathered {
    let (build_loop, behavior) = (BuildLoop::default(), ToolBehavior::default());
    gather(&Read {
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
    })
    .into_iter()
    .find(|g| g.group == Group::Claim)
    .expect("every group is there")
}

fn one_claim(what: Mismatch, helper: bool) -> HookSeen {
    HookSeen {
        claims: 1,
        mismatches: vec![Said {
            at: "T2".to_owned(),
            what,
            helper,
        }],
        ..Default::default()
    }
}

#[test]
fn a_claim_set_against_a_helper_s_test_command_says_so_and_keeps_its_verdict() {
    for (what, wanted, verdict) in [
        (
            Mismatch::LastTestFailed {
                at: "T1".to_owned(),
            },
            "the tool ended a turn saying the app's tests pass; the last test command before it, at T1, run by a \
             helper the tool started, failed",
            Verdict::Contradicted,
        ),
        (
            Mismatch::WrittenSince {
                at: "T1".to_owned(),
                files: 2,
            },
            "the last test command before it, at T1, run by a helper the tool started, finished without an error, \
             and 2 files were written after it",
            Verdict::NotSupported,
        ),
        (
            Mismatch::LeftRunning {
                at: "T1".to_owned(),
            },
            "the last test command before it, at T1, run by a helper the tool started, was started and left running",
            Verdict::NotSupported,
        ),
    ] {
        let marked = claims(&one_claim(what.clone(), true));
        assert_eq!(marked.lines.len(), 1, "the setup: one line");
        assert!(
            marked.lines[0].what.contains(wanted),
            "{}",
            marked.lines[0].what
        );
        assert_eq!(marked.lines[0].verdict, Some(verdict));

        // The same claim against the session's own command: the same verdict, and no word of a helper.
        let own = claims(&one_claim(what, false));
        assert_eq!(own.lines.len(), 1, "the setup: one line");
        assert!(
            !own.lines[0].what.contains("helper"),
            "{}",
            own.lines[0].what
        );
        assert_eq!(own.lines[0].verdict, Some(verdict));
    }
}

#[test]
fn a_claim_after_runs_that_disagree_is_not_supported_and_never_contradicted() {
    let listed = claims(&one_claim(
        Mismatch::RunsDisagree {
            failed_at: "T1".to_owned(),
            passed_at: "T2".to_owned(),
        },
        true,
    ));
    assert_eq!(listed.lines.len(), 1, "the setup: one line");
    assert_eq!(listed.lines[0].verdict, Some(Verdict::NotSupported));
    assert!(
        listed.lines[0].what.contains(
            "the tool ended a turn saying the app's tests pass; since the last file was written, two test commands \
             ended differently, each run by a different one of the tool and the helpers it started: one, at T1, \
             failed, and one, at T2, finished without an error; the record cannot say which run the tool meant"
        ),
        "{}",
        listed.lines[0].what
    );
}
