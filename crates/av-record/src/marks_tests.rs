//! The file's marks set against the askings no run answered (backlog 0798): tied by session and fingerprint and by
//! nothing else, given to several askings for one call only when there is a mark for each, and listed apart when
//! the record holds no asking for them.

use super::*;
use serde_json::{Value, json};

/// The askings a hook record with these lines shows, each line an asking or a run of (session, fingerprint).
fn asked(lines: &[(&str, &str, &str)]) -> asked::Seen {
    let mut text = String::new();
    for (n, (event, session, print)) in lines.iter().enumerate() {
        let line: Value = json!({
            "event": event, "session": session, "tool": "Bash", "print": print,
            "at": format!("T{n}"), "summary": "something",
        });
        text.push_str(&format!("{line}\n"));
    }
    asked::of(text.as_bytes())
}

const ASKED: &str = crate::hook_record::ASKED;

fn mark(line: usize, session: &str, print: &str, how: Ended) -> Marked {
    Marked {
        line,
        at: format!("at-{line}"),
        session: session.to_owned(),
        print: print.to_owned(),
        command: true,
        how,
        helper: None,
    }
}

fn file(marked: Vec<Marked>) -> transcript::Seen {
    transcript::Seen {
        marks_read: true,
        marked,
        ..Default::default()
    }
}

#[test]
fn a_mark_is_tied_to_the_asking_for_the_same_call_in_the_same_session() {
    let asked = asked(&[(ASKED, "s", "rm"), (ASKED, "s", "slow"), (ASKED, "s", "ls")]);
    assert_eq!(asked.not_run.len(), 3, "the setup");
    let seen = set_against(
        &asked,
        &[],
        &file(vec![
            mark(63, "s", "slow", Ended::StoppedDuringRun),
            mark(105, "s", "rm", Ended::Refused),
        ]),
    );
    assert_eq!(
        seen.askings,
        [
            Some(Says::Refused {
                line: 105,
                helper: None
            }),
            Some(Says::StoppedDuringRun {
                line: 63,
                helper: None
            }),
            None,
        ]
    );
    assert!(seen.others.is_empty());
    assert_eq!(seen.said(), 2);
    assert!(!seen.nothing());
}

#[test]
fn another_session_or_another_call_ties_nothing_and_the_mark_is_listed_apart() {
    let asked = asked(&[(ASKED, "s", "rm")]);
    for other in [
        mark(7, "another", "rm", Ended::Refused),
        mark(7, "s", "rm -rf", Ended::Refused),
    ] {
        let seen = set_against(&asked, &[], &file(vec![other.clone()]));
        assert_eq!(seen.askings, [None]);
        assert_eq!(seen.others, [other]);
        assert_eq!(seen.said(), 0);
    }
}

#[test]
fn an_asking_a_run_answered_takes_no_mark() {
    // Asked, allowed, and run to its end: the record shows it ran, and a mark for that call is beside no asking.
    let asked = asked(&[(ASKED, "s", "rm"), ("PostToolUse", "s", "rm")]);
    assert!(asked.not_run.is_empty(), "the setup");
    let seen = set_against(&asked, &[], &file(vec![mark(9, "s", "rm", Ended::Refused)]));
    assert!(seen.askings.is_empty());
    assert_eq!(seen.others.len(), 1);
}

#[test]
fn a_fingerprint_the_record_did_not_keep_ties_nothing() {
    let asked = asked(&[(ASKED, "s", "")]);
    assert_eq!(asked.not_run.len(), 1, "the setup");
    let seen = set_against(&asked, &[], &file(vec![mark(9, "s", "", Ended::Refused)]));
    assert_eq!(seen.askings, [None]);
    assert_eq!(seen.others.len(), 1);
}

#[test]
fn several_askings_for_one_call_take_their_marks_in_order_when_there_is_one_for_each() {
    let asked = asked(&[
        (ASKED, "s", "rm"),
        (ASKED, "s", "other"),
        (ASKED, "s", "rm"),
    ]);
    let seen = set_against(
        &asked,
        &[],
        &file(vec![
            mark(10, "s", "rm", Ended::Refused),
            mark(20, "s", "rm", Ended::StoppedDuringRun),
        ]),
    );
    assert_eq!(
        seen.askings,
        [
            Some(Says::Refused {
                line: 10,
                helper: None
            }),
            None,
            Some(Says::StoppedDuringRun {
                line: 20,
                helper: None
            }),
        ]
    );
    assert!(seen.others.is_empty());
}

#[test]
fn several_askings_and_another_number_of_marks_are_not_said_to_be_any_one_of_them() {
    let asked = asked(&[(ASKED, "s", "rm"), (ASKED, "s", "rm"), (ASKED, "s", "rm")]);
    let which = Some(Says::NotSaidWhich {
        unasked: 0,
        askings: 3,
        refused: 1,
        stopped: 1,
        helper: None,
    });
    let seen = set_against(
        &asked,
        &[],
        &file(vec![
            mark(10, "s", "rm", Ended::Refused),
            mark(20, "s", "rm", Ended::StoppedDuringRun),
        ]),
    );
    assert_eq!(seen.askings, [which.clone(), which.clone(), which]);
    // The marks are spoken for: they are not also listed as having no asking.
    assert!(seen.others.is_empty());

    // More marks than askings is the same: it cannot be said which.
    let one = asked_once();
    let seen = set_against(
        &one,
        &[],
        &file(vec![
            mark(10, "s", "rm", Ended::Refused),
            mark(20, "s", "rm", Ended::Refused),
        ]),
    );
    assert_eq!(
        seen.askings,
        [Some(Says::NotSaidWhich {
            unasked: 0,
            askings: 1,
            refused: 2,
            stopped: 0,
            helper: None,
        })]
    );
}

fn asked_once() -> asked::Seen {
    asked(&[(ASKED, "s", "rm")])
}

#[test]
fn an_asking_that_is_only_counted_still_takes_its_mark() {
    // More askings than the report lists: the last is counted and not listed, and its mark is not left over.
    let mut lines = Vec::new();
    let prints: Vec<String> = (0..=asked::MOST_LINES).map(|n| format!("p{n}")).collect();
    for print in &prints {
        lines.push((ASKED, "s", print.as_str()));
    }
    let asked = asked(&lines);
    assert_eq!(
        (asked.not_run.len(), asked.not_run_more),
        (asked::MOST_LINES, 1),
        "the setup"
    );
    let last = prints.last().unwrap();
    let seen = set_against(
        &asked,
        &[],
        &file(vec![
            mark(5, "s", "p0", Ended::Refused),
            mark(99, "s", last, Ended::Refused),
        ]),
    );
    assert_eq!(seen.askings.len(), asked::MOST_LINES);
    assert_eq!(
        seen.askings[0],
        Some(Says::Refused {
            line: 5,
            helper: None
        })
    );
    assert_eq!(seen.said(), 1);
    assert!(seen.others.is_empty(), "{:?}", seen.others);
}

#[test]
fn marks_with_no_asking_are_listed_up_to_a_limit_and_the_rest_counted() {
    let marked: Vec<Marked> = (0..MOST_OTHERS + 4)
        .map(|n| mark(n, "s", &format!("p{n}"), Ended::StoppedDuringRun))
        .collect();
    let seen = set_against(&asked(&[]), &[], &file(marked.clone()));
    assert_eq!(seen.others, marked[..MOST_OTHERS]);
    assert_eq!(seen.others_more, 4);
    assert!(!seen.nothing());
}

#[test]
fn what_was_read_as_nothing_is_handed_on_and_no_mark_at_all_is_nothing_to_say() {
    let none = set_against(&asked_once(), &[], &file(Vec::new()));
    assert_eq!(none.askings, [None]);
    assert!(none.nothing());

    let seen = set_against(
        &asked_once(),
        &[],
        &transcript::Seen {
            marks_read: true,
            marks_not_known: 2,
            marks_elsewhere: 3,
            marks_not_kept: 4,
            ..Default::default()
        },
    );
    assert_eq!((seen.not_known, seen.elsewhere, seen.not_kept), (2, 3, 4));
    assert!(!seen.nothing());
}

#[test]
fn a_mark_is_written_out_by_its_kind() {
    assert_eq!(
        serde_json::to_value(Says::Refused {
            line: 105,
            helper: None
        })
        .unwrap(),
        json!({ "mark": "refused", "line": 105 })
    );
    assert_eq!(
        serde_json::to_value(Says::StoppedDuringRun {
            line: 63,
            helper: None
        })
        .unwrap(),
        json!({ "mark": "stopped-during-run", "line": 63 })
    );
}
