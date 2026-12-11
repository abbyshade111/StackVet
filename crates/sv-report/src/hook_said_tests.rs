//! What a report says of a claim the AI coding tool made before a turn's end (backlog 0768, part 5; ADR-122, Later, 9
//! December 2026): counted apart from a turn's end, with its time, and never in the tool's words.

use crate::hook::{HookSeen, Mismatch, Said, sentences};

#[test]
fn a_claim_before_a_turn_s_end_is_said_apart_from_the_turn_s_end() {
    let seen = HookSeen {
        claims: 1,
        claims_mid_turn: 2,
        mismatches_mid_turn: vec![Said {
            at: "T2".into(),
            what: Mismatch::LastTestFailed { at: "T1".into() },
            helper: false,
        }],
        ..Default::default()
    };
    let (lines, _) = sentences(&seen, &[]);
    let all = lines.join("\n");
    assert!(
        all.contains("The tool ended 1 turn saying the app's tests pass"),
        "{all}"
    );
    assert!(
        all.contains("Before a turn's end, the tool said the app's tests pass 2 more times"),
        "{all}"
    );
    assert!(
        all.contains("1 of those times the record shows otherwise"),
        "{all}"
    );
    assert!(
        all.contains(
            "At T2, before its turn's end, the tool said the tests pass: the last test command before it, at T1, \
             failed."
        ),
        "{all}"
    );
}

#[test]
fn with_none_the_report_says_nothing_of_them_and_keeps_no_field_for_them() {
    let seen = HookSeen {
        claims: 1,
        ..Default::default()
    };
    let (lines, _) = sentences(&seen, &[]);
    let all = lines.join("\n");
    assert!(!all.contains("Before a turn's end"), "{all}");
    // A report from before this part reads as it did: the fields are left out when there is nothing in them.
    let json = serde_json::to_string(&seen).unwrap();
    assert!(!json.contains("mid_turn"), "{json}");
    let with = serde_json::to_string(&HookSeen {
        claims_mid_turn: 1,
        ..Default::default()
    })
    .unwrap();
    assert!(with.contains(r#""claims_mid_turn":1"#), "{with}");
}

#[test]
fn claims_before_a_turn_s_end_that_the_record_bears_out_are_counted_and_nothing_more() {
    let (lines, _) = sentences(
        &HookSeen {
            claims_mid_turn: 1,
            ..Default::default()
        },
        &[],
    );
    let all = lines.join("\n");
    assert!(
        all.contains(
            "the tool said the app's tests pass 1 more time (kept the same way, never its words)"
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "each time, the last test command in that session had finished without an error"
        ),
        "{all}"
    );
    assert!(
        !all.contains("before its turn's end, the tool said"),
        "{all}"
    );
}
