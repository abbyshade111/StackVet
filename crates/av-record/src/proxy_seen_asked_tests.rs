//! A call asked with no answer in the record is counted, and so is a line passed on unread (23 December 2026). A call
//! being carried out when `av proxy` was stopped left no line before, so a report showed nothing of it.

use super::*;
use crate::passthrough::{
    Answer, append, asked_line, line_of, numbered, started_line, unread_line,
};

fn written(name: &str, lines: Vec<ProxyLine>) -> Record {
    let record = record(name);
    for line in lines {
        append(&record, &line).expect("the line is written");
    }
    record
}

#[test]
fn a_call_asked_and_answered_is_one_call_and_one_asked_and_not_answered_is_counted_as_that() {
    let read = call("read_file", r#"{"path":"a"}"#);
    let run = call("run", r#"{"cmd":"deploy"}"#);
    let record = written(
        "asked",
        vec![
            started_line("2026-12-23T00:00:00Z"),
            asked_line("2026-12-23T00:00:01Z", 1, &read),
            numbered(line_of("2026-12-23T00:00:02Z", &read, Some(Answer::Ok)), 1),
            asked_line("2026-12-23T00:00:03Z", 2, &run),
        ],
    );
    let seen = read_record(&record);
    assert_eq!(seen.broken_at, None, "the setup: the record's chain holds");
    assert_eq!(seen.calls, 2, "{seen:?}");
    assert_eq!((seen.ok, seen.unanswered, seen.in_flight), (1, 0, 1));
    assert_eq!(seen.runs.len(), 1);
    assert_eq!((seen.runs[0].calls, seen.runs[0].in_flight), (2, 1));
    let by_tool: Vec<(&str, usize)> = seen
        .tools
        .iter()
        .map(|t| (t.name.as_str(), t.calls))
        .collect();
    assert_eq!(by_tool, [("read_file", 1), ("run", 1)]);
    assert_eq!(seen.last.as_deref(), Some("2026-12-23T00:00:03Z"));
}

#[test]
fn a_tool_asked_and_not_answered_is_still_set_against_what_may_be_called() {
    let record = written(
        "outside",
        vec![
            started_line("2026-12-23T00:00:00Z"),
            asked_line("2026-12-23T00:00:01Z", 1, &call("delete_everything", "{}")),
        ],
    );
    let seen = read(&record, Some(&["read_file".to_owned()]));
    let outside: Vec<&str> = seen
        .outside
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(outside, ["delete_everything"]);
}

#[test]
fn a_line_passed_on_unread_is_counted_and_is_not_a_call() {
    let record = written(
        "unread",
        vec![
            started_line("2026-12-23T00:00:00Z"),
            unread_line("2026-12-23T00:00:01Z", "agent", 5_000_000),
            unread_line("2026-12-23T00:00:02Z", "server", 6_000_000),
        ],
    );
    let seen = read_record(&record);
    assert_eq!((seen.calls, seen.unread), (0, 2));
}

#[test]
fn a_record_from_before_reads_as_it_did() {
    let record = record("before");
    write(
        &record,
        &[("read_file", "{}", Some(Answer::Ok)), ("run", "{}", None)],
    );
    let seen = read_record(&record);
    assert_eq!((seen.calls, seen.ok, seen.unanswered), (2, 1, 1));
    assert_eq!((seen.in_flight, seen.unread), (0, 0));
}

fn read_record(record: &Record) -> Seen {
    read(record, None)
}
