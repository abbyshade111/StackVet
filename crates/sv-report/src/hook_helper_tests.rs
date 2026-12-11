//! What a report says of a helper's calls (backlog 0785; ADR-122, Later, 11 December 2026): how many of the
//! commands and file writes were a helper's, and, where the test command behind a claim was a helper's, that it
//! was. A record with no helper in it is said exactly as before.

use crate::hook::{BY_A_HELPER, COMMAND, HookSeen, Mismatch, Said, sentences};

fn said(seen: &HookSeen) -> String {
    // The sentences mark where the command goes; a renderer puts it there, as code.
    sentences(seen, &[])
        .0
        .join("\n")
        .replace(COMMAND, "pytest -q")
}

fn a_failed_test() -> HookSeen {
    HookSeen {
        commands: 3,
        writes: 2,
        turns: 1,
        tests: 1,
        last_test: Some(("T1".into(), "pytest -q".into())),
        last_test_failed: true,
        claims: 1,
        mismatches: vec![Said {
            at: "T2".into(),
            what: Mismatch::LastTestFailed { at: "T1".into() },
            helper: false,
        }],
        ..Default::default()
    }
}

fn by_a_helper() -> HookSeen {
    let mut seen = a_failed_test();
    seen.helpers = 2;
    seen.helper_commands = 1;
    seen.helper_writes = 2;
    seen.last_test_by_helper = true;
    seen.mismatches[0].helper = true;
    seen
}

#[test]
fn how_many_calls_were_a_helper_s_is_said_and_what_that_leaves_open() {
    let all = said(&by_a_helper());
    assert!(
        all.contains(
            "Of those, 1 command and 2 file writes were made by 2 helpers the tool started: Claude Code tells \
             the hook which helper made a call, and the record keeps that, never a word of the helper's."
        ),
        "{all}"
    );
    assert!(
        all.contains("the last test command before something the tool said may be one helper's while the tool meant another's"),
        "{all}"
    );
    assert!(
        all.contains("has no mark, and counts as the session's own"),
        "{all}"
    );
}

#[test]
fn a_test_command_a_helper_ran_is_said_as_a_helper_s_wherever_it_is_named() {
    let all = said(&by_a_helper());
    assert!(
        all.contains("the last at T1, run by a helper the tool started: pytest -q, which failed."),
        "{all}"
    );
    assert!(
        all.contains(
            "At T2, the tool said the tests pass: the last test command before it, at T1, run by a helper the \
             tool started, failed."
        ),
        "{all}"
    );
    for (what, wanted) in [
        (
            Mismatch::WrittenSince {
                at: "T1".into(),
                files: 1,
            },
            "the tests last ran at T1, run by a helper the tool started, and 1 file was written after",
        ),
        (
            Mismatch::LeftRunning { at: "T1".into() },
            "the last test command before it, at T1, run by a helper the tool started, had been started and left running",
        ),
    ] {
        let mut seen = by_a_helper();
        seen.mismatches[0].what = what;
        let all = said(&seen);
        assert!(all.contains(wanted), "{all}");
    }
    // A claim with no test command before it names none, so there is nothing to call a helper's.
    let mut seen = by_a_helper();
    seen.mismatches[0].what = Mismatch::NoTestRan;
    seen.mismatches[0].helper = false;
    assert!(
        said(&seen).contains(
            "At T2, the tool said the tests pass: no test command had run in that session."
        )
    );
}

#[test]
fn a_record_with_no_helper_is_said_as_before_with_no_word_of_one() {
    let all = said(&a_failed_test());
    assert!(
        all.contains("the last at T1: pytest -q, which failed."),
        "the setup: the last test command is said: {all}"
    );
    assert!(
        all.contains(
            "At T2, the tool said the tests pass: the last test command before it, at T1, failed."
        ),
        "the setup: the claim is said: {all}"
    );
    assert!(!all.contains("helper"), "{all}");
    assert!(!all.contains(BY_A_HELPER), "{all}");
}

#[test]
fn a_helper_s_message_that_made_a_claim_is_said_as_counted_and_set_against_nothing() {
    let mut seen = a_failed_test();
    assert!(!said(&seen).contains("message of a helper's"), "the setup");
    seen.helper_said = 1;
    let all = said(&seen);
    assert!(
        all.contains(
            "The hook was handed 1 message of a helper's that made a claim. A helper's words are not the tool's \
             words to you: each was counted and set against nothing."
        ),
        "{all}"
    );
}

#[test]
fn a_report_s_file_keeps_the_mark_only_where_there_is_one() {
    let plain = serde_json::to_string(&a_failed_test()).unwrap();
    assert!(
        plain.contains("last-test-failed") || plain.contains("mismatches"),
        "the setup: {plain}"
    );
    assert!(!plain.contains("helper"), "{plain}");
    let marked = serde_json::to_string(&by_a_helper()).unwrap();
    for field in [
        "\"helpers\":2",
        "\"helper_commands\":1",
        "\"helper_writes\":2",
        "\"helper\":true",
    ] {
        assert!(marked.contains(field), "{field}: {marked}");
    }
}
