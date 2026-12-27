//! What a report says of a claim that the tests pass, made after a command that may have run them and whose words
//! do not say (backlog 0967; ADR-122, Later, 27 December 2026): that the record cannot say, never that the record
//! shows otherwise.

use crate::hook::{HookSeen, Mismatch, Said, sentences};

fn cannot_tell(claim_at: &str, first_at: &str, commands: usize, failed_at: Option<&str>) -> Said {
    Said {
        at: claim_at.into(),
        what: Mismatch::CannotTell {
            first_at: first_at.into(),
            commands,
            failed_at: failed_at.map(str::to_owned),
        },
        helper: false,
    }
}

fn said(seen: &HookSeen) -> String {
    sentences(seen, &[]).0.join("\n")
}

#[test]
fn a_claim_after_a_command_that_may_have_run_the_tests_is_said_apart_from_those_shown_otherwise() {
    let all = said(&HookSeen {
        commands: 1,
        claims: 1,
        mismatches: vec![cannot_tell("T2", "T1", 1, None)],
        ..Default::default()
    });
    assert!(
        all.contains(
            "in each, a command had run that may have run the tests, and its words do not say, so the record \
             cannot say."
        ),
        "{all}"
    );
    assert!(!all.contains("shows otherwise"), "{all}");
    assert!(
        all.contains(
            "At T2, the tool said the tests pass: no test command the hook knows had run in that session, and 1 \
             command before it, at T1, may have run the tests: the hook cannot tell from its words, since a \
             script, `make`, or a program it has no word for can run them, so the record cannot say whether they \
             did."
        ),
        "{all}"
    );
}

#[test]
fn several_commands_and_a_failed_test_before_them_are_said_as_they_were() {
    let all = said(&HookSeen {
        commands: 4,
        claims: 3,
        mismatches: vec![
            cannot_tell("T5", "T3", 2, Some("T1")),
            Said {
                at: "T7".into(),
                what: Mismatch::NoTestRan,
                helper: false,
            },
        ],
        ..Default::default()
    });
    assert!(
        all.contains(
            "in 1 of them the record shows otherwise, and in 1 a command had run that may have run the tests, \
             and its words do not say, so the record cannot say."
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "At T5, the tool said the tests pass: the last test command the hook knows, at T1, failed, and 2 \
             commands after it, the first at T3, may have run the tests again: the hook cannot tell from their \
             words, since a script, `make`, or a program it has no word for can run them, so the record cannot \
             say whether they did."
        ),
        "{all}"
    );
}
