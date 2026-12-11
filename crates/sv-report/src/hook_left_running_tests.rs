//! What a report says of a test command Claude Code left running in the background (backlog 0797; ADR-122, Later, 10
//! December 2026): that it was started and left running, never that it finished, and of a claim that follows it,
//! that the record cannot say, never that the record shows otherwise.

use crate::hook::{COMMAND, HookSeen, Mismatch, Said, sentences};

fn left(at: &str, claim_at: &str) -> Said {
    Said {
        at: claim_at.into(),
        what: Mismatch::LeftRunning { at: at.into() },
        helper: false,
    }
}

fn said(seen: &HookSeen) -> String {
    // The sentences mark where the command goes; a renderer puts it there, as code.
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
fn a_last_test_command_left_running_is_never_said_to_have_finished() {
    let all = said(&HookSeen {
        last_test_left_running: true,
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "1 of the commands ran tests; the last at T1: pytest -q, which was started and left running in the \
             background, so how it ended is not recorded."
        ),
        "{all}"
    );
    assert!(!all.contains("finished without an error"), "{all}");
    // And one that ran to its end is said as it always was.
    let all = said(&a_test_ran());
    assert!(all.contains("which finished without an error."), "{all}");
    assert!(!all.contains("left running"), "{all}");
}

#[test]
fn a_claim_after_one_is_said_apart_from_those_the_record_shows_otherwise_for() {
    // Every claim rested on a test left running.
    let all = said(&HookSeen {
        claims: 1,
        mismatches: vec![left("T1", "T2")],
        last_test_left_running: true,
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "The tool ended 1 turn saying the app's tests pass (only that is kept of what it said, never its \
             words); in each, the last test command had been left running, so the record cannot say."
        ),
        "{all}"
    );
    assert!(!all.contains("shows otherwise"), "{all}");
    assert!(
        all.contains(
            "At T2, the tool said the tests pass: the last test command before it, at T1, had been started and \
             left running, and no hook runs when such a command ends, so the record cannot say whether they did."
        ),
        "{all}"
    );
    // Some did, and some the record shows otherwise for.
    let all = said(&HookSeen {
        claims: 4,
        mismatches: vec![
            left("T1", "T2"),
            Said {
                at: "T4".into(),
                what: Mismatch::LastTestFailed { at: "T3".into() },
                helper: false,
            },
            left("T5", "T6"),
        ],
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "in 1 of them the record shows otherwise, and in 2 the last test command had been left running, so \
             the record cannot say."
        ),
        "{all}"
    );
    // Some did, and the rest were borne out.
    let all = said(&HookSeen {
        claims: 3,
        mismatches: vec![left("T1", "T2")],
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "in 1 of them the last test command had been left running, so the record cannot say."
        ),
        "{all}"
    );
    assert!(!all.contains("shows otherwise"), "{all}");
}

#[test]
fn a_claim_before_a_turn_s_end_is_said_the_same_way() {
    let all = said(&HookSeen {
        claims_mid_turn: 2,
        mismatches_mid_turn: vec![left("T1", "T2")],
        ..a_test_ran()
    });
    assert!(
        all.contains(
            "Before a turn's end, the tool said the app's tests pass 2 more times (kept the same way, never its \
             words); 1 of those times the last test command had been left running, so the record cannot say."
        ),
        "{all}"
    );
    assert!(!all.contains("shows otherwise"), "{all}");
    assert!(
        all.contains(
            "At T2, before its turn's end, the tool said the tests pass: the last test command before it, at T1, \
             had been started and left running"
        ),
        "{all}"
    );
}

#[test]
fn a_report_from_before_this_reads_as_it_did() {
    // The new field is written only when it is a yes.
    let json = serde_json::to_value(a_test_ran()).unwrap();
    assert!(json.get("last_test_left_running").is_none(), "{json}");
    assert_eq!(json["last_test_failed"], false);
    let json = serde_json::to_value(HookSeen {
        last_test_left_running: true,
        mismatches: vec![left("T1", "T2")],
        claims: 1,
        ..a_test_ran()
    })
    .unwrap();
    assert_eq!(json["last_test_left_running"], true, "{json}");
    assert_eq!(
        json["mismatches"][0]["what"]["left-running"]["at"], "T1",
        "{json}"
    );
}
