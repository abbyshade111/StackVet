//! What a report says of test runs that disagree (backlog 0785; ADR-122, Later, 11 December 2026, "runs that
//! disagree"): that the record cannot say which the tool meant, never that it shows otherwise and never that it
//! bears the claim out.

use crate::hook::{COMMAND, HookSeen, Mismatch, Said, sentences};

fn said(seen: &HookSeen) -> String {
    sentences(seen, &[])
        .0
        .join("\n")
        .replace(COMMAND, "pytest -q")
}

fn split(at: &str) -> Said {
    Said {
        at: at.into(),
        what: Mismatch::RunsDisagree {
            failed_at: "T1".into(),
            passed_at: "T2".into(),
        },
        helper: true,
    }
}

fn seen(claims: usize, mismatches: Vec<Said>) -> HookSeen {
    HookSeen {
        commands: 2,
        tests: 2,
        helpers: 2,
        helper_commands: 2,
        last_test: Some(("T2".into(), "pytest -q".into())),
        claims,
        mismatches,
        ..Default::default()
    }
}

#[test]
fn a_claim_after_runs_that_disagree_is_said_as_one_the_record_cannot_settle() {
    let all = said(&seen(1, vec![split("T3")]));
    assert!(
        all.contains(
            "The tool ended 1 turn saying the app's tests pass (only that is kept of what it said, never its \
             words); in each, two test runs had ended differently, one by a helper the tool started, so the \
             record cannot say."
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "At T3, the tool said the tests pass: since the last file was written, two test commands ended \
             differently, each run by a different one of the tool and the helpers it started: one, at T1, failed, \
             and one, at T2, finished without an error. Helpers can work at the same time, so the record cannot \
             say which run the tool meant."
        ),
        "{all}"
    );
    assert!(!all.contains("the record shows otherwise"), "{all}");
    assert!(
        !all.contains("had finished without an error, with no file"),
        "{all}"
    );
}

#[test]
fn it_is_counted_apart_from_a_claim_the_record_shows_false_and_one_left_running() {
    let failed = Said {
        at: "T5".into(),
        what: Mismatch::LastTestFailed { at: "T4".into() },
        helper: false,
    };
    let left = Said {
        at: "T7".into(),
        what: Mismatch::LeftRunning { at: "T6".into() },
        helper: false,
    };
    let two = said(&seen(3, vec![failed.clone(), split("T3")]));
    assert!(
        two.contains(
            "in 1 of them the record shows otherwise, and in 1 two test runs had ended differently, one by a \
             helper the tool started, so the record cannot say."
        ),
        "{two}"
    );
    let three = said(&seen(4, vec![failed, left, split("T3")]));
    assert!(
        three.contains(
            "in 1 of them the record shows otherwise, in 1 the last test command had been left running, so the \
             record cannot say, and in 1 two test runs had ended differently, one by a helper the tool started, \
             so the record cannot say."
        ),
        "{three}"
    );
    let some = said(&seen(2, vec![split("T3")]));
    assert!(
        some.contains("in 1 of them two test runs had ended differently"),
        "{some}"
    );
}

#[test]
fn a_report_s_file_names_both_runs() {
    let written = serde_json::to_value(seen(1, vec![split("T3")])).unwrap();
    assert_eq!(
        written["mismatches"][0]["what"]["runs-disagree"],
        serde_json::json!({ "failed_at": "T1", "passed_at": "T2" }),
        "{written}"
    );
}
