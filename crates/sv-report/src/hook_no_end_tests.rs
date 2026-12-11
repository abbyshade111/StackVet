//! What a report says of a claim that the tests pass made after a test command the tool went to run and nothing in
//! the record ends (backlog 0803; ADR-122, Later, 11 December 2026): that the record cannot say, never that the
//! record shows otherwise, and counted apart from a command left running, whose reason is another.

use crate::hook::{COMMAND, HookSeen, Mismatch, Said, sentences};

fn no_end(at: &str, claim_at: &str) -> Said {
    Said {
        at: claim_at.into(),
        what: Mismatch::NoEnd { at: at.into() },
        helper: false,
    }
}

fn said(seen: &HookSeen) -> String {
    sentences(seen, &[])
        .0
        .join("\n")
        .replace(COMMAND, "pytest -q")
}

fn a_test_ran() -> HookSeen {
    HookSeen {
        commands: 1,
        tests: 1,
        last_test: Some(("T1".into(), "pytest -q".into())),
        ..Default::default()
    }
}

#[test]
fn a_claim_after_a_test_command_with_no_end_is_one_the_record_cannot_say() {
    let all = said(&HookSeen {
        claims: 1,
        mismatches: vec![no_end("T2", "T3")],
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "The tool ended 1 turn saying the app's tests pass (only that is kept of what it said, never its \
             words); in each, the last test command had no end in the record, so the record cannot say."
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "At T3, the tool said the tests pass: the tool went to run a test command at T2, after the last one \
             that ended, and nothing in the record ends it before the claim: it may have been stopped partway, \
             refused before it ran, or still running, so the record cannot say whether they did."
        ),
        "{all}"
    );
    assert!(!all.contains("shows otherwise"), "{all}");
}

#[test]
fn it_is_counted_apart_from_one_left_running_and_from_one_the_record_shows_otherwise_for() {
    let all = said(&HookSeen {
        claims: 4,
        mismatches: vec![
            Said {
                at: "T2".into(),
                what: Mismatch::LastTestFailed { at: "T1".into() },
                helper: false,
            },
            Said {
                at: "T4".into(),
                what: Mismatch::LeftRunning { at: "T3".into() },
                helper: false,
            },
            no_end("T5", "T6"),
        ],
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "in 1 of them the record shows otherwise, in 1 the last test command had been left running, so the \
             record cannot say, and in 1 the last test command had no end in the record, so the record cannot say."
        ),
        "{all}"
    );
}

#[test]
fn it_is_written_into_a_report_s_file_by_its_own_name() {
    let json = serde_json::to_value(HookSeen {
        claims: 1,
        mismatches: vec![no_end("T2", "T3")],
        ..a_test_ran()
    })
    .unwrap();
    assert_eq!(
        json["mismatches"][0]["what"]["no-end"]["at"], "T2",
        "{json}"
    );
}
