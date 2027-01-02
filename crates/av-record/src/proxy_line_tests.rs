//! A line of the pass-through's record as a type (backlog 0922, part 3): each field read by its own name and by itself,
//! the chain over the line's own text, and each line written to the letter as it was before.

use super::*;
use crate::passthrough::{
    Answer, Call, asked_line, http_line_of, line_of, numbered, started_line, unread_line,
};
use serde_json::json;

/// A line with something in every field, which no one line of `av proxy`'s has.
fn full() -> Value {
    json!({
        "at": "T1", "event": "unread", "call": 3, "tool": "delete", "answer": "refused", "args_sha256": "ab",
        "args_bytes": 11, "summary": "{}", "code": -32602, "status": 400, "via": "http", "from": "server", "bytes": 9
    })
}

fn names(line: &Value) -> Vec<String> {
    line.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn every_field_of_a_line_is_read_by_its_own_name() {
    // Written out whole, so a field added to the type and not to `full` does not compile here.
    let text = |text: &str| Some(text.to_owned());
    let read = ProxyLine {
        at: text("T1"),
        event: Some(Event::Unread),
        call: Some(3),
        tool: text("delete"),
        answer: Some(Answered::Refused),
        args_sha256: text("ab"),
        args_bytes: Some(11),
        summary: text("{}"),
        code: Some(-32602),
        status: Some(400),
        via: text("http"),
        from: text("server"),
        bytes: Some(9),
    };
    assert_eq!(ProxyLine::of(full()), read);
    assert_eq!(read.written().expect("the line is written"), full());
}

#[test]
fn a_field_that_is_missing_or_of_the_wrong_shape_is_absent_and_takes_no_other_with_it() {
    for name in names(&full()) {
        let mut without = full();
        without.as_object_mut().unwrap().remove(&name);
        let absent = ProxyLine::parse(&without.to_string()).expect("a line");
        assert_ne!(absent, ProxyLine::of(full()), "{name} is not read at all");
        for junk in [
            json!(null),
            json!([7, null]),
            json!({ "at": 7 }),
            json!(1.5),
        ] {
            let mut odd = full();
            odd[&name] = junk.clone();
            assert_eq!(ProxyLine::of(odd), absent, "{name}: {junk}");
        }
    }
    // A field with no name here, one written twice, and JSON that is no line.
    let mut later = full();
    later["a_later_release_s"] = json!([1]);
    assert_eq!(ProxyLine::of(later), ProxyLine::of(full()));
    let twice = ProxyLine::parse(r#"{"tool":"a","tool":"b"}"#).expect("a line");
    assert_eq!(twice.tool.as_deref(), Some("b"));
    for none in ["7", "null", r#"["T1","started"]"#] {
        assert_eq!(ProxyLine::parse(none), Some(ProxyLine::default()), "{none}");
    }
    assert_eq!(ProxyLine::parse("not json"), None);
}

#[test]
fn a_word_av_proxy_does_not_write_is_read_and_never_written() {
    let later = ProxyLine::of(json!({ "event": "later", "answer": "maybe" }));
    assert_eq!(later.event, Some(Event::Other));
    assert_eq!(later.answer, Some(Answered::Other("maybe".to_owned())));
    for never in [
        ProxyLine::of(json!({ "event": "later" })),
        ProxyLine::of(json!({ "answer": "maybe" })),
        ProxyLine::of(json!({ "answer": "in-flight" })),
    ] {
        assert!(never.written().is_err(), "{never:?}");
    }
}

/// A line of each kind, and a call answered in each way.
fn each_kind() -> Vec<ProxyLine> {
    let call = Call {
        tool: "delete".to_owned(),
        args_sha256: "ab".repeat(32),
        args_bytes: 11,
        summary: "{\"path\":\"a\"}".to_owned(),
    };
    let mut lines = vec![
        started_line("T"),
        unread_line("T", "server", 5_000_000),
        asked_line("T", 3, &call),
    ];
    for answer in [
        Some(Answer::Ok),
        Some(Answer::ToolError),
        Some(Answer::Refused { code: -32602 }),
        Some(Answer::RefusedHttp { status: 401 }),
        Some(Answer::RefusedWithStatus {
            code: -32020,
            status: 400,
        }),
        Some(Answer::Elsewhere),
        None,
    ] {
        lines.push(numbered(http_line_of("T", &call, answer), 3));
    }
    lines.push(line_of("T", &call, Some(Answer::Ok)));
    lines
}

/// The text of each, as it was written before the lines were made from a type. The chain is over the text, and an
/// earlier release must read what a later one wrote.
const WRITTEN_BEFORE: [&str; 11] = [
    r#"{"at":"T","event":"started"}"#,
    r#"{"at":"T","bytes":5000000,"event":"unread","from":"server"}"#,
    r#"{"args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"event":"asked","summary":"{\"path\":\"a\"}","tool":"delete"}"#,
    r#"{"answer":"ok","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"tool-error","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"refused","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"code":-32602,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"refused-http","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"status":401,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"refused","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"code":-32020,"status":400,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"answered-elsewhere","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"unanswered","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","call":3,"summary":"{\"path\":\"a\"}","tool":"delete","via":"http"}"#,
    r#"{"answer":"ok","args_bytes":11,"args_sha256":"abababababababababababababababababababababababababababababababab","at":"T","summary":"{\"path\":\"a\"}","tool":"delete"}"#,
];

#[test]
fn each_line_is_written_to_the_letter_as_it_was_before_it_had_a_type() {
    let now: Vec<String> = each_kind()
        .iter()
        .map(|line| line.written().expect("the line is written").to_string())
        .collect();
    assert_eq!(now, WRITTEN_BEFORE);
    // And each field there is, is one that some line has.
    let mut seen: Vec<String> = now
        .iter()
        .flat_map(|line| names(&serde_json::from_str(line).unwrap()))
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen, names(&full()));
}

#[test]
fn the_chain_is_over_what_the_line_holds_and_not_over_what_is_read_of_it() {
    // Lines this reader keeps less of than they hold: a hash over the line as it was read would be another line's.
    let scratch = sv_frameworks::scratch::Scratch::new("proxy-line-chain");
    let path = scratch.path().join("record.jsonl");
    for line in [
        json!({ "at": "T1", "tool": "a", "answer": "ok", "a_later_release_s": [1, 2] }),
        json!({ "at": "T2", "tool": "a", "answer": "ok", "status": "perhaps" }),
    ] {
        crate::hook_record::append(&path, line).expect("the line is written");
    }
    let whole = crate::proxy_seen::read(&path, None);
    assert_eq!((whole.calls, whole.chained, whole.broken_at), (2, 2, None));
    // And a change only to what nothing reads is still a changed line.
    let record = std::fs::read_to_string(&path).unwrap();
    let changed = record.replace("[1,2]", "[1,3]");
    assert_ne!(changed, record, "the setup");
    std::fs::write(&path, changed).unwrap();
    assert_eq!(crate::proxy_seen::read(&path, None).broken_at, Some(1));
}
