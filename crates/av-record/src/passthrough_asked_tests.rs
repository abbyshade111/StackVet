//! A call is written down when it is asked, and a list of messages is read (23 December 2026): the pass-through wrote
//! a call only once its answer came, and read a line that held several messages as none.

use super::*;
use serde_json::json;

#[test]
fn calls_and_answers_sent_together_as_a_list_are_each_read() {
    let list = json!([
        { "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "read_file", "arguments": {} } },
        { "jsonrpc": "2.0", "method": "notifications/progress" },
        { "jsonrpc": "2.0", "id": "b", "method": "tools/call", "params": { "name": "run", "arguments": { "x": 1 } } },
    ])
    .to_string();
    let calls = calls_in(list.as_bytes(), rules());
    let named: Vec<(&str, &str)> = calls
        .iter()
        .map(|(id, call)| (id.as_str(), call.tool.as_str()))
        .collect();
    assert_eq!(named, [("1", "read_file"), ("\"b\"", "run")]);
    // The control: the same line read as one message holds no call, as it did before.
    assert!(call_in(list.as_bytes(), rules()).is_none());

    let answers = json!([
        { "jsonrpc": "2.0", "id": 1, "result": { "content": [] } },
        { "jsonrpc": "2.0", "id": "b", "error": { "code": -32001, "message": "no" } },
    ])
    .to_string();
    assert_eq!(
        answers_in(answers.as_bytes()),
        [
            ("1".to_owned(), Answer::Ok),
            ("\"b\"".to_owned(), Answer::Refused { code: -32001 })
        ]
    );
    // One message is still one, and a line that is no message is none.
    assert_eq!(
        calls_in(&call("7", "read_file", json!({})), rules()).len(),
        1
    );
    assert!(calls_in(b"not json", rules()).is_empty());
    assert!(answers_in(b"[1, 2]").is_empty());
}

#[test]
fn an_asked_line_holds_what_the_calls_line_holds_and_a_reader_from_before_passes_it_over() {
    let (_, asked_call) =
        call_in(&call("7", "read_file", json!({ "path": "a" })), rules()).unwrap();
    let line = asked_line("2026-12-23T00:00:00Z", 3, &asked_call)
        .written()
        .unwrap();
    assert_eq!(line["event"], "asked");
    assert_eq!(line["call"], 3);
    assert_eq!(line["tool"], "read_file");
    assert_eq!(line["args_sha256"], asked_call.args_sha256);
    // A reader from before takes a line as a call only when it has an answer.
    assert!(line.get("answer").is_none());
    let answered = numbered(
        line_of("2026-12-23T00:00:01Z", &asked_call, Some(Answer::Ok)),
        3,
    )
    .written()
    .unwrap();
    assert_eq!(answered["call"], 3);
    assert_eq!(answered["answer"], "ok");
}

#[test]
fn an_asked_line_is_told_from_its_place_as_answered_later_or_not() {
    let (_, c) = call_in(&call("7", "read_file", json!({})), rules()).unwrap();
    let lines = [
        started_line("t0"),
        asked_line("t1", 1, &c),
        asked_line("t2", 2, &c),
        numbered(line_of("t3", &c, Some(Answer::Ok)), 1),
        // A second run counts its calls from one again.
        started_line("t4"),
        asked_line("t5", 1, &c),
    ];
    let text: String = lines
        .iter()
        .map(|l| format!("{}\n", l.written().unwrap()))
        .collect();
    let answered = answered_in(&text);
    assert_eq!(answered.len(), 1);
    let mut taken = Vec::new();
    let mut run = 0;
    for mut line in lines {
        if line.event == Some(Event::Started) {
            run += 1;
        }
        taken.push(asked(&mut line, run, &answered));
        if taken.last() == Some(&Asked::InFlight) {
            assert_eq!(line.answer, Some(Answered::InFlight));
        }
    }
    assert_eq!(
        taken,
        [
            Asked::No,
            Asked::Answered,
            Asked::InFlight,
            Asked::No,
            Asked::No,
            // Run two's call 1 is not run one's.
            Asked::InFlight
        ]
    );
}
