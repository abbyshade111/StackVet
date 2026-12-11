//! The file's marks set against the calls nobody was asked about, which the hook record shows as begun with no
//! end (backlog 0804): tied by session and fingerprint as a mark is tied to an asking, after the askings, and no
//! longer listed apart once tied.

use super::*;
use serde_json::{Value, json};

/// The askings a hook record with these lines shows, each line an asking of (session, fingerprint).
fn asked(lines: &[(&str, &str)]) -> asked::Seen {
    let mut text = String::new();
    for (n, (session, print)) in lines.iter().enumerate() {
        let line: Value = json!({
            "event": crate::hook_record::ASKED, "session": session, "tool": "Bash", "print": print,
            "at": format!("T{n}"), "summary": "something",
        });
        text.push_str(&format!("{line}\n"));
    }
    asked::of(text.as_bytes())
}

/// A call the record shows as begun, with no asking and no end.
fn call(session: &str, print: &str) -> NoEnd {
    NoEnd {
        at: "T".to_owned(),
        tool: "Bash".to_owned(),
        last_of_session: false,
        what: "sleep 600".to_owned(),
        session: session.to_owned(),
        print: print.to_owned(),
        helper: None,
    }
}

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
fn a_stop_mark_is_said_beside_the_call_it_is_for_and_is_no_longer_listed_apart() {
    let stopped = mark(7, "s", "sleep", Ended::StoppedDuringRun);
    let seen = set_against(
        &asked(&[]),
        &[call("s", "sleep")],
        &file(vec![stopped.clone()]),
    );
    assert_eq!(
        seen.calls,
        [Some(Says::StoppedDuringRun {
            line: 7,
            helper: None
        })]
    );
    assert!(
        seen.others.is_empty() && seen.others_more == 0,
        "{:?}",
        seen.others
    );
    assert_eq!((seen.said(), seen.said_of_calls()), (0, 1));
    assert!(!seen.nothing());
    // The same mark with no such call in the record is listed apart, as it always was.
    let apart = set_against(&asked(&[]), &[], &file(vec![stopped.clone()]));
    assert_eq!(
        (apart.calls.len(), apart.others.as_slice()),
        (0, &[stopped][..])
    );
    // A refusal's mark is said in its own words too: the file's word, whatever it is.
    let refused = set_against(
        &asked(&[]),
        &[call("s", "sleep")],
        &file(vec![mark(3, "s", "sleep", Ended::Refused)]),
    );
    assert_eq!(
        refused.calls,
        [Some(Says::Refused {
            line: 3,
            helper: None
        })]
    );
}

#[test]
fn another_session_another_call_or_a_fingerprint_not_kept_ties_nothing() {
    for (session, print) in [("other", "sleep"), ("s", "other"), ("s", "")] {
        let other = mark(7, session, print, Ended::StoppedDuringRun);
        let seen = set_against(
            &asked(&[]),
            &[call("s", "sleep")],
            &file(vec![other.clone()]),
        );
        assert_eq!(seen.calls, [None], "{session} {print}");
        assert_eq!(seen.others, [other], "{session} {print}");
    }
    // A call whose fingerprint the record did not keep is tied to no mark, not even one with none either.
    let blank = mark(7, "s", "", Ended::StoppedDuringRun);
    let seen = set_against(&asked(&[]), &[call("s", "")], &file(vec![blank.clone()]));
    assert_eq!(seen.calls, [None]);
    assert_eq!(seen.others, [blank]);
    // No mark at all: nothing is said of the call.
    let none = set_against(&asked(&[]), &[call("s", "sleep")], &file(Vec::new()));
    assert_eq!(none.calls, [None]);
    assert!(none.nothing());
}

#[test]
fn the_same_call_begun_twice_gets_its_marks_in_order_only_when_there_is_one_for_each() {
    let calls = [call("s", "sleep"), call("s", "ls"), call("s", "sleep")];
    let both = set_against(
        &asked(&[]),
        &calls,
        &file(vec![
            mark(4, "s", "sleep", Ended::Refused),
            mark(9, "s", "sleep", Ended::StoppedDuringRun),
        ]),
    );
    assert_eq!(
        both.calls,
        [
            Some(Says::Refused {
                line: 4,
                helper: None
            }),
            None,
            Some(Says::StoppedDuringRun {
                line: 9,
                helper: None
            })
        ]
    );
    assert!(both.others.is_empty());
    // One mark for two such calls: which it is for cannot be said, and it is said so beside each.
    let one = set_against(
        &asked(&[]),
        &calls,
        &file(vec![mark(9, "s", "sleep", Ended::StoppedDuringRun)]),
    );
    let which = Some(Says::NotSaidWhich {
        askings: 0,
        unasked: 2,
        refused: 0,
        stopped: 1,
        helper: None,
    });
    assert_eq!(one.calls, [which.clone(), None, which]);
    assert!(
        one.others.is_empty(),
        "the one mark is spoken for: {:?}",
        one.others
    );
}

#[test]
fn askings_are_served_first_and_a_call_that_also_went_unanswered_after_an_asking_is_not_told_apart()
{
    // An asking for one command and a call with no asking for another: each has its own mark.
    let apart = set_against(
        &asked(&[("s", "rm")]),
        &[call("s", "sleep")],
        &file(vec![
            mark(2, "s", "rm", Ended::Refused),
            mark(7, "s", "sleep", Ended::StoppedDuringRun),
        ]),
    );
    assert_eq!(
        apart.askings,
        [Some(Says::Refused {
            line: 2,
            helper: None
        })]
    );
    assert_eq!(
        apart.calls,
        [Some(Says::StoppedDuringRun {
            line: 7,
            helper: None
        })]
    );
    assert!(apart.others.is_empty());

    // The same command, once asked about and unanswered, once begun with no asking: two marks, and no saying
    // which is whose.
    let same = set_against(
        &asked(&[("s", "sleep")]),
        &[call("s", "sleep")],
        &file(vec![
            mark(2, "s", "sleep", Ended::Refused),
            mark(7, "s", "sleep", Ended::StoppedDuringRun),
        ]),
    );
    assert_eq!(
        same.calls,
        [Some(Says::NotSaidWhich {
            askings: 1,
            unasked: 1,
            refused: 1,
            stopped: 1,
            helper: None,
        })]
    );
    assert_eq!(
        same.askings, same.calls,
        "the asking and the call are told the same thing"
    );
    assert!(same.others.is_empty());
    // With one mark only, it is still not known whether it is the asking's or the other call's: both say so.
    let one = set_against(
        &asked(&[("s", "sleep")]),
        &[call("s", "sleep")],
        &file(vec![mark(2, "s", "sleep", Ended::Refused)]),
    );
    let which = Some(Says::NotSaidWhich {
        askings: 1,
        unasked: 1,
        refused: 1,
        stopped: 0,
        helper: None,
    });
    assert_eq!((one.askings, one.calls), (vec![which.clone()], vec![which]));
    assert!(one.others.is_empty());
    // And an asking with no such other call keeps its mark, as before this.
    let alone = set_against(
        &asked(&[("s", "sleep")]),
        &[call("s", "ls")],
        &file(vec![mark(2, "s", "sleep", Ended::Refused)]),
    );
    assert_eq!(
        alone.askings,
        [Some(Says::Refused {
            line: 2,
            helper: None
        })]
    );
    assert_eq!(alone.calls, [None]);
}
