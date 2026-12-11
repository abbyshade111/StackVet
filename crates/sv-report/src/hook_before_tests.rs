//! What a report says of the lines the hook keeps before a call (backlog 0799; ADR-122, Later, 10 December 2026):
//! how many there are and for how many no end is recorded, every reading the record cannot rule out, never that
//! such a call started or was stopped, and that a record from an older hook has no such line.

use crate::hook::{HookSeen, NoEnd, sentences};

fn said(seen: &HookSeen) -> String {
    sentences(seen, &[]).0.join("\n")
}

fn call(at: &str, last_of_session: bool) -> NoEnd {
    NoEnd {
        at: at.into(),
        tool: "Bash".into(),
        last_of_session,
        what: "python3 -m unittest SECRET-COMMAND-WORDS".into(),
        session: "SECRET-SESSION".into(),
        print: "SECRET-PRINT".into(),
        helper: None,
    }
}

/// What every reading of "no end" names. A report that leaves one out says more than the record shows.
const READINGS: [&str; 7] = [
    "the call was stopped partway, after which no hook runs",
    "it was refused before it ran, by you, by a setting, or by another hook",
    "the session ended first",
    "what the tool was given was changed before it ran",
    "it was still running when the record was read",
    "The record cannot tell which of these happened",
    "A command among them may have run in part, and may have written files.",
];

#[test]
fn a_record_from_an_older_hook_is_said_to_hold_no_such_line_and_what_that_leaves_out() {
    let all = said(&HookSeen {
        commands: 3,
        writes: 1,
        ..Default::default()
    });
    assert!(
        all.contains(
            "No line in this record was written before a call: the hook that wrote it does not keep one. So a \
             command that was stopped partway, with no asking, left nothing here. `sv connect claude --hook` prints \
             the hook that does."
        ),
        "{all}"
    );
    assert!(!all.contains("no end is recorded"), "{all}");
    // A file write alone is enough to say it.
    let all = said(&HookSeen {
        writes: 1,
        ..Default::default()
    });
    assert!(
        all.contains("No line in this record was written before a call"),
        "{all}"
    );
    // A record with no command and no file write says nothing of it: there was no call to keep a line before.
    let all = said(&HookSeen {
        turns: 2,
        ..Default::default()
    });
    assert!(!all.contains("before a call"), "{all}");
    assert!(!all.contains("went to run"), "{all}");
}

#[test]
fn when_each_call_has_an_end_that_is_said_and_no_more() {
    let all = said(&HookSeen {
        commands: 4,
        before: 4,
        before_since: Some("T1".into()),
        ..Default::default()
    });
    assert!(
        all.contains(
            "The hook also wrote a line 4 times when the tool went to run a command or write a file, the first at \
             T1: each before you were asked about the call, so it does not show that the call started. An end is \
             recorded after each."
        ),
        "{all}"
    );
    for never in READINGS.iter().chain(&[
        "No line in this record",
        "Nobody was asked",
        "You were asked about",
    ]) {
        assert!(!all.contains(never), "{never:?} is in:\n{all}");
    }
    let all = said(&HookSeen {
        commands: 1,
        before: 1,
        ..Default::default()
    });
    assert!(
        all.contains("The hook also wrote a line once when the tool went to run a command or write a file: each"),
        "no time is made up: {all}"
    );
    assert!(all.contains("An end is recorded after it."), "{all}");
}

#[test]
fn a_call_with_no_end_is_said_with_every_reading_and_never_as_started_or_stopped() {
    let all = said(&HookSeen {
        commands: 2,
        before: 3,
        before_since: Some("T1".into()),
        no_end: vec![call("T5", false)],
        ..Default::default()
    });
    assert!(all.contains("For 1 of them no end is recorded."), "{all}");
    assert!(
        all.contains("No end recorded means no line after the call, in its session, for the same tool given the same thing."),
        "{all}"
    );
    for reading in READINGS {
        assert!(all.contains(reading), "missing {reading:?} in:\n{all}");
    }
    assert!(all.contains("Nobody was asked about it: at T5."), "{all}");
    // Nothing says which it was, and the command is not quoted in a report's sentences.
    for never in [
        "was stopped partway.",
        "you stopped",
        "you refused",
        "did not run",
        "SECRET-COMMAND-WORDS",
        "may still have been running",
    ] {
        assert!(!all.contains(never), "{never:?} is in:\n{all}");
    }
    // The only line there is.
    let all = said(&HookSeen {
        before: 1,
        no_end: vec![call("T1", false)],
        ..Default::default()
    });
    assert!(all.contains("No end is recorded after it."), "{all}");
}

#[test]
fn those_you_were_asked_about_are_told_apart_from_those_nobody_was() {
    // All asked: the askings already show them.
    let all = said(&HookSeen {
        before: 5,
        no_end_asked: 2,
        ..Default::default()
    });
    assert!(all.contains("For 2 of them no end is recorded."), "{all}");
    assert!(
        all.contains("You were asked about both, so nothing here adds to what the askings show."),
        "{all}"
    );
    assert!(!all.contains("Nobody was asked"), "{all}");
    let all = said(&HookSeen {
        before: 5,
        no_end_asked: 1,
        ..Default::default()
    });
    assert!(
        all.contains("You were asked about it, so nothing here adds"),
        "{all}"
    );
    let all = said(&HookSeen {
        before: 5,
        no_end_asked: 3,
        ..Default::default()
    });
    assert!(
        all.contains("You were asked about all 3, so nothing here adds"),
        "{all}"
    );
    // Some of each.
    let all = said(&HookSeen {
        before: 9,
        no_end_asked: 2,
        no_end: vec![call("T3", false), call("T7", false), call("T8", false)],
        ..Default::default()
    });
    assert!(all.contains("For 5 of them no end is recorded."), "{all}");
    assert!(
        all.contains(
            "You were asked about 2 of them; nobody was asked about the other 3: at T3, T7, and T8."
        ),
        "{all}"
    );
    // None asked, and more than are listed.
    let all = said(&HookSeen {
        before: 30,
        no_end: vec![call("T3", false), call("T7", false)],
        no_end_more: 4,
        ..Default::default()
    });
    assert!(all.contains("For 6 of them no end is recorded."), "{all}");
    assert!(
        all.contains("Nobody was asked about any of them: at T3, T7, and 4 more."),
        "{all}"
    );
    let all = said(&HookSeen {
        before: 30,
        no_end: vec![call("T3", false), call("T7", false)],
        ..Default::default()
    });
    assert!(
        all.contains("Nobody was asked about any of them: at T3 and T7."),
        "{all}"
    );
}

#[test]
fn one_with_nothing_after_it_in_its_session_may_still_have_been_running() {
    let all = said(&HookSeen {
        before: 4,
        no_end: vec![call("T3", false), call("T9", true)],
        ..Default::default()
    });
    assert!(
        all.contains(
            "Nothing follows one of those in its session, so it may still have been running when the record was \
             read."
        ),
        "{all}"
    );
    let all = said(&HookSeen {
        before: 4,
        no_end: vec![call("T3", true), call("T9", true)],
        ..Default::default()
    });
    assert!(
        all.contains(
            "Nothing follows 2 of those in their sessions, so each may still have been running"
        ),
        "{all}"
    );
}

#[test]
fn a_report_from_before_these_lines_reads_as_it_did_and_the_command_is_never_written_into_one() {
    // Nothing new is written for a record with none.
    let old = serde_json::to_value(HookSeen {
        commands: 2,
        ..Default::default()
    })
    .unwrap();
    for name in [
        "before",
        "before_since",
        "no_end_asked",
        "no_end",
        "no_end_more",
    ] {
        assert!(old.get(name).is_none(), "{name} is in {old}");
    }
    let new = serde_json::to_value(HookSeen {
        before: 3,
        before_since: Some("T1".into()),
        no_end_asked: 1,
        no_end: vec![call("T5", true)],
        no_end_more: 2,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(new["before"], 3);
    assert_eq!(new["before_since"], "T1");
    assert_eq!(new["no_end_asked"], 1);
    assert_eq!(new["no_end_more"], 2);
    assert_eq!(
        new["no_end"],
        serde_json::json!([{ "at": "T5", "tool": "Bash", "last_of_session": true }])
    );
    assert!(!new.to_string().contains("SECRET-COMMAND-WORDS"), "{new}");
    // Nor the session and the fingerprint a call is handed with, for `av` to tie a mark to it (backlog 0804).
    for never in ["SECRET-SESSION", "SECRET-PRINT"] {
        assert!(!new.to_string().contains(never), "{never} is in {new}");
    }
}
