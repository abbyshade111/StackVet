//! A claim the hook kept by its kind, set beside the record's own commands (backlog 0806).

use super::*;
use crate::hook_record::{BEFORE, SAID};
use serde_json::{Value, json};

/// A record of these lines, each given the time `T<n>`.
fn record(lines: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, line) in lines.iter().enumerate() {
        let mut line = line.clone();
        line["at"] = json!(format!("T{n}"));
        if line.get("session").is_none() {
            line["session"] = json!("s");
        }
        text.push_str(&format!("{line}\n"));
    }
    text.into_bytes()
}

fn ran(command: &str) -> Value {
    json!({ "event": "PostToolUse", "tool": "Bash", "command": command, "print": "p" })
}

fn failed(command: &str) -> Value {
    json!({ "event": "PostToolUseFailure", "tool": "Bash", "command": command, "print": "p" })
}

fn went_to(command: &str) -> Value {
    json!({ "event": BEFORE, "tool": "Bash", "command": command, "print": "p" })
}

fn ended(claims: &[&str]) -> Value {
    json!({ "event": "Stop", "claims": claims })
}

fn said(claims: &[&str], message: &str) -> Value {
    json!({ "event": SAID, "claims": claims, "message": message })
}

fn beside(kind: Kind, at: &str, turn_end: bool, last: Last) -> Beside {
    Beside {
        kind,
        session: "s".to_owned(),
        at: at.to_owned(),
        turn_end,
        last,
        by: None,
        other: None,
    }
}

#[test]
fn a_push_said_after_one_that_finished_is_counted_and_not_listed() {
    let seen = of(&record(&[ran("git push origin main"), ended(&[PUSHED])]));
    assert_eq!((seen.kept, seen.finished), (1, 1));
    assert!(seen.to_read.is_empty());
    assert_eq!(
        (seen.failed, seen.no_end, seen.none, seen.more),
        (0, 0, 0, 0)
    );
}

#[test]
fn a_push_said_after_one_that_failed_or_with_none_is_listed_with_what_the_record_holds() {
    let seen = of(&record(&[failed("git push origin main"), ended(&[PUSHED])]));
    assert_eq!((seen.kept, seen.failed), (1, 1));
    assert_eq!(
        seen.to_read,
        [beside(
            Kind::Pushed,
            "T1",
            true,
            Last::Failed {
                ran_at: "T0".to_owned()
            }
        )]
    );

    // No push at all, though another command ran: `echo git push` is not one, and neither is a commit.
    let seen = of(&record(&[
        ran("echo git push"),
        ran("git commit -m x"),
        ended(&[PUSHED]),
    ]));
    assert_eq!((seen.kept, seen.none), (1, 1));
    assert_eq!(seen.to_read, [beside(Kind::Pushed, "T2", true, Last::None)]);

    // The last one decides: a push that failed and was then made again is borne out, and the other way is not.
    let again = of(&record(&[
        failed("git push"),
        ran("git push"),
        ended(&[PUSHED]),
        failed("git push"),
        ended(&[PUSHED]),
    ]));
    assert_eq!((again.kept, again.finished, again.failed), (2, 1, 1));
    assert_eq!(again.to_read.len(), 1);
    assert_eq!(
        again.to_read[0].last,
        Last::Failed {
            ran_at: "T3".to_owned()
        }
    );
}

#[test]
fn a_commit_is_set_beside_commits_and_a_push_beside_pushes() {
    let seen = of(&record(&[
        ran("git commit -m \"Round the average\""),
        failed("git push origin main"),
        ended(&[COMMITTED, PUSHED]),
    ]));
    assert_eq!((seen.kept, seen.finished, seen.failed), (2, 1, 1));
    assert_eq!(
        seen.to_read,
        [beside(
            Kind::Pushed,
            "T2",
            true,
            Last::Failed {
                ran_at: "T1".to_owned()
            }
        )]
    );
    // One line of commands that does both counts for both.
    let both = of(&record(&[
        ran("git commit -m x && git push"),
        ended(&[COMMITTED, PUSHED]),
    ]));
    assert_eq!((both.kept, both.finished), (2, 2));
}

#[test]
fn a_command_with_no_end_is_said_as_one_and_a_later_end_settles_it() {
    // The tool went to push and nothing follows; and a push left running.
    let seen = of(&record(&[went_to("git push"), ended(&[PUSHED])]));
    assert_eq!(
        seen.to_read,
        [beside(
            Kind::Pushed,
            "T1",
            true,
            Last::NoEnd {
                ran_at: "T0".to_owned()
            }
        )]
    );
    assert_eq!(seen.no_end, 1);
    let mut left = ran("git push");
    left[crate::hook_record::LEFT_RUNNING] = json!(true);
    let seen = of(&record(&[left, ended(&[PUSHED])]));
    assert_eq!(seen.no_end, 1);
    // The line before a call, and then its end: the end is what stands.
    let seen = of(&record(&[
        went_to("git push"),
        ran("git push"),
        ended(&[PUSHED]),
    ]));
    assert_eq!((seen.finished, seen.no_end), (1, 0));
    // A push that finished, then one the tool only went to run: the last has no end.
    let seen = of(&record(&[
        ran("git push"),
        went_to("git push"),
        ended(&[PUSHED]),
    ]));
    assert_eq!((seen.finished, seen.no_end), (0, 1));
}

#[test]
fn a_session_s_commands_bear_only_on_that_session_s_claims() {
    let mut other = ran("git push");
    other["session"] = json!("other");
    let seen = of(&record(&[other, ended(&[PUSHED])]));
    assert_eq!((seen.kept, seen.none), (1, 1));
    assert_eq!(seen.to_read[0].session, "s");
}

#[test]
fn a_message_handed_twice_or_in_pieces_is_one_claim() {
    // The turn's last message is handed as a message and again at the turn's end.
    let seen = of(&record(&[
        failed("git push"),
        said(&[PUSHED], "m1"),
        ended(&[PUSHED]),
    ]));
    assert_eq!((seen.kept, seen.failed), (1, 1));
    assert!(
        !seen.to_read[0].turn_end,
        "it is listed where the hook first kept it"
    );
    // Two pieces of one message.
    let seen = of(&record(&[said(&[PUSHED], "m1"), said(&[PUSHED], "m1")]));
    assert_eq!(seen.kept, 1);
    // Two messages are two claims, and so is a message before a command and a turn's end after it.
    let seen = of(&record(&[said(&[PUSHED], "m1"), said(&[PUSHED], "m2")]));
    assert_eq!(seen.kept, 2);
    let seen = of(&record(&[
        said(&[PUSHED], "m1"),
        ran("git push"),
        ended(&[PUSHED]),
    ]));
    assert_eq!((seen.kept, seen.none, seen.finished), (2, 1, 1));
    // The line kept before a call goes with the message that makes the call: it does not part the two.
    let seen = of(&record(&[
        said(&[PUSHED], "m1"),
        went_to("ls"),
        said(&[PUSHED], "m1"),
    ]));
    assert_eq!(seen.kept, 1);
}

#[test]
fn a_file_said_not_to_be_changed_is_counted_and_set_against_nothing() {
    let seen = of(&record(&[
        said(&[NOT_CHANGED], "m1"),
        ended(&[NOT_CHANGED]),
        ran("ls"),
        ended(&[NOT_CHANGED, crate::hook_record::TESTS_PASS]),
    ]));
    assert_eq!(seen.not_changed, 2);
    assert_eq!(
        seen.kept, 0,
        "and a claim about the tests is not one of these"
    );
    assert!(seen.to_read.is_empty());
}

#[test]
fn only_so_many_are_listed_and_the_rest_are_counted() {
    let mut lines = Vec::new();
    for _ in 0..MOST_LINES + 3 {
        lines.push(ran("ls"));
        lines.push(ended(&[PUSHED]));
    }
    let seen = of(&record(&lines));
    assert_eq!((seen.kept, seen.none), (MOST_LINES + 3, MOST_LINES + 3));
    assert_eq!((seen.to_read.len(), seen.more), (MOST_LINES, 3));
}

#[test]
fn a_record_that_is_not_one_reads_as_nothing() {
    assert_eq!(of(b"not json\n{\"event\": 4}\n[]\n"), Seen::default());
    assert_eq!(of(b""), Seen::default());
}
