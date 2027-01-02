//! How many times the tool said a file was not changed (backlog 0959, from the first weekly run of changed lines):
//! a message handed to the hook in pieces, or again at the turn's end, is one saying, and two messages are two.

use super::*;
use crate::hook_record::SAID;
use serde_json::{Value, json};

fn record(lines: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, line) in lines.iter().enumerate() {
        let mut line = line.clone();
        line["at"] = json!(format!("T{n}"));
        line["session"] = json!("s");
        text.push_str(&format!("{line}\n"));
    }
    text.into_bytes()
}

fn ended(claims: &[&str]) -> Value {
    json!({ "event": "Stop", "claims": claims })
}

fn said(claims: &[&str], message: &str) -> Value {
    json!({ "event": SAID, "claims": claims, "message": message })
}

fn counted(lines: &[Value]) -> usize {
    of(&record(lines)).not_changed
}

#[test]
fn a_message_and_the_turn_s_end_that_repeats_it_are_one_saying() {
    assert_eq!(counted(&[said(&[NOT_CHANGED], "m1")]), 1);
    assert_eq!(counted(&[ended(&[NOT_CHANGED])]), 1);
    assert_eq!(
        counted(&[said(&[NOT_CHANGED], "m1"), ended(&[NOT_CHANGED])]),
        1
    );
}

#[test]
fn the_pieces_of_one_message_are_one_saying_and_two_messages_are_two() {
    assert_eq!(
        counted(&[said(&[NOT_CHANGED], "m1"), said(&[NOT_CHANGED], "m1")]),
        1
    );
    assert_eq!(
        counted(&[said(&[NOT_CHANGED], "m1"), said(&[NOT_CHANGED], "m2")]),
        2
    );
    // A message with no id is tied to no other: each is its own saying.
    assert_eq!(
        counted(&[said(&[NOT_CHANGED], ""), said(&[NOT_CHANGED], "")]),
        2
    );
}

#[test]
fn another_kind_of_claim_in_the_same_turn_is_not_this_one_said_before() {
    // The message said something was pushed. The turn's end says a file was not changed: that is its first saying.
    assert_eq!(counted(&[said(&[PUSHED], "m1"), ended(&[NOT_CHANGED])]), 1);
    assert_eq!(
        counted(&[said(&[PUSHED], "m1"), said(&[NOT_CHANGED], "m1")]),
        1
    );
    // The setup for both: the push itself was counted as a claim, so the line was read.
    assert_eq!(
        of(&record(&[said(&[PUSHED], "m1"), ended(&[NOT_CHANGED])])).kept,
        1
    );
}

#[test]
fn a_command_between_two_sayings_makes_the_second_a_new_one() {
    let ran = json!({ "event": "PostToolUse", "tool": "Bash", "command": "ls", "print": "p" });
    assert_eq!(
        counted(&[said(&[NOT_CHANGED], "m1"), ran, said(&[NOT_CHANGED], "m1")]),
        2
    );
}
