//! How `av proxy --to` reads a message, with no connection (backlog 0781): which headers it changes, and how it reads
//! an answer's body as it passes. Moved from `av-cli` word for word (backlog 1096).

use super::*;

fn head_of(text: &str) -> (Head, Vec<u8>) {
    read_head(Vec::new(), &mut text.as_bytes()).expect("a head")
}

#[test]
fn going_on_host_and_connection_change_and_nothing_else_does() {
    // The value that looks like a token is built from pieces, as test data that looks like a key must be.
    let token = ["Bearer ", "abcd", "efgh", "1234"].concat();
    let (head, rest) = head_of(&format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:4100\r\nAuthorization: {token}\r\nConnection: keep-alive\r\nX-Odd:  \
         spaced \r\nContent-Length: 2\r\n\r\n{{}}"
    ));
    assert_eq!(rest, b"{}");
    let sent = String::from_utf8(head.written(Some("localhost:8931"))).unwrap();
    assert_eq!(
        sent,
        format!(
            "POST /mcp HTTP/1.1\r\nHost: localhost:8931\r\nAuthorization: {token}\r\nX-Odd:  spaced \r\n\
             Content-Length: 2\r\nConnection: close\r\n\r\n"
        )
    );
    // An answer's head keeps its own headers, and says the connection closes.
    let (head, _) = head_of(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: keep-alive\r\n\r\n",
    );
    assert_eq!(
        String::from_utf8(head.written(None)).unwrap(),
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n"
    );
}

#[test]
fn a_head_larger_than_the_limit_is_not_read() {
    let big = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(MAX_HEAD + 10));
    assert_eq!(
        read_head(Vec::new(), &mut big.as_bytes()).err(),
        Some(HeadNotRead::TooLarge)
    );
    assert_eq!(
        read_head(Vec::new(), &mut &b"GET / HTTP/1.1\r\n"[..]).err(),
        Some(HeadNotRead::Ended)
    );
}

/// Reads `body` in pieces of `step` bytes, as it might arrive.
fn read(framing: Framing, events: bool, body: &[u8], step: usize) -> Reading {
    let mut reading = Reading::new(framing, events);
    for piece in body.chunks(step) {
        reading.take(piece);
    }
    reading.end();
    reading
}

fn ids(reading: &Reading) -> Vec<(String, Answer)> {
    reading.answers.clone()
}

#[test]
fn an_answer_is_read_from_json_a_batch_and_an_event_stream_in_any_pieces() {
    let one = br#"{"jsonrpc":"2.0","id":7,"result":{"content":[],"isError":false}}"#;
    let batch = br#"[{"jsonrpc":"2.0","id":1,"result":{}},{"jsonrpc":"2.0","id":"b","error":{"code":-32601,"message":"no"}}]"#;
    let events = b"event: message\r\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\r\n\r\n: a comment\n\
                   data: {\"jsonrpc\":\"2.0\",\"id\":3,\n\
                   data: \"result\":{\"isError\":true}}\n\n";
    for step in [1, 3, 7, 1000] {
        let r = read(Framing::Length(one.len()), false, one, step);
        assert_eq!(ids(&r), [("7".into(), Answer::Ok)], "step {step}");
        assert!(r.done());
        let r = read(Framing::ToTheEnd, false, batch, step);
        assert_eq!(
            ids(&r),
            [
                ("1".into(), Answer::Ok),
                ("\"b\"".into(), Answer::Refused { code: -32601 })
            ],
            "step {step}"
        );
        let r = read(Framing::ToTheEnd, true, events, step);
        assert_eq!(ids(&r), [("3".into(), Answer::ToolError)], "step {step}");
    }
}

#[test]
fn chunking_is_undone_for_reading_wherever_the_pieces_fall() {
    let body = br#"{"jsonrpc":"2.0","id":9,"result":{}}"#;
    let (a, b) = body.split_at(10);
    let mut chunked = format!("{:x};ext=1\r\n", a.len()).into_bytes();
    chunked.extend_from_slice(a);
    chunked.extend_from_slice(format!("\r\n{:X}\r\n", b.len()).as_bytes());
    chunked.extend_from_slice(b);
    chunked.extend_from_slice(b"\r\n0\r\nX-Trailer: y\r\n\r\n");
    for step in [1, 2, 5, 13, 1000] {
        let r = read(Framing::Chunked, false, &chunked, step);
        assert!(r.done(), "step {step}");
        assert_eq!(ids(&r), [("9".into(), Answer::Ok)], "step {step}");
    }
    // Chunking that cannot be read reads nothing, and the bytes still go on (that is the relay's, not this).
    let r = read(Framing::Chunked, false, b"zz\r\nhello\r\n", 4);
    assert_eq!(ids(&r), []);
}

#[test]
fn a_body_past_its_length_or_larger_than_the_limit_is_not_read_past_it() {
    let one = br#"{"jsonrpc":"2.0","id":7,"result":{}}"#;
    let mut longer = one.to_vec();
    longer.extend_from_slice(b"garbage after the length");
    let r = read(Framing::Length(one.len()), false, &longer, 5);
    assert_eq!(ids(&r), [("7".into(), Answer::Ok)]);
    let mut huge = Reading::new(Framing::ToTheEnd, false);
    huge.take(&vec![b' '; passthrough::MAX_LINE]);
    huge.take(one);
    huge.end();
    assert_eq!(ids(&huge), []);
}

#[test]
fn calls_are_found_in_one_message_or_a_batch_and_nothing_else_is_one() {
    let rules = sv_check::secrets::SecretRules::shared().unwrap();
    let one = br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"fetch","arguments":{"url":"x"}}}"#;
    assert_eq!(passthrough::calls_in(one, rules).len(), 1);
    let batch = br#"[{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"a"}},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"b"}}]"#;
    let found = passthrough::calls_in(batch, rules);
    assert_eq!(
        found
            .iter()
            .map(|(id, c)| (id.as_str(), c.tool.as_str()))
            .collect::<Vec<_>>(),
        [("1", "a"), ("2", "b")]
    );
    assert_eq!(passthrough::calls_in(b"not json", rules).len(), 0);
    assert_eq!(
        passthrough::calls_in(br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, rules).len(),
        0
    );
}
