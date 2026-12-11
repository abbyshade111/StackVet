//! The checks of `av proxy --to` that need no connection (backlog 0781): which addresses it takes, which `Host` and
//! `Origin` it lets through, which headers it changes, and how it reads an answer's body as it passes.

use super::*;

#[test]
fn only_an_http_address_on_this_computer_is_taken() {
    for (to, addr, host, path) in [
        (
            "http://127.0.0.1:8931/mcp",
            "127.0.0.1:8931",
            "127.0.0.1:8931",
            "/mcp",
        ),
        (
            "http://localhost:8931/mcp",
            "127.0.0.1:8931",
            "localhost:8931",
            "/mcp",
        ),
        (
            "HTTP://LocalHost:8931",
            "127.0.0.1:8931",
            "LocalHost:8931",
            "/",
        ),
        (
            "http://127.1.2.3:9000/a?b=c",
            "127.1.2.3:9000",
            "127.1.2.3:9000",
            "/a?b=c",
        ),
        ("http://[::1]:8931/mcp", "[::1]:8931", "[::1]:8931", "/mcp"),
        ("http://127.0.0.1/mcp", "127.0.0.1:80", "127.0.0.1", "/mcp"),
    ] {
        let target = target_of(to).unwrap_or_else(|why| panic!("{to}: {why}"));
        assert_eq!(target.addr, addr.parse::<SocketAddr>().unwrap(), "{to}");
        assert_eq!(
            (target.host.as_str(), target.path.as_str()),
            (host, path),
            "{to}"
        );
    }
    for to in [
        "http://example.com:8931/mcp",
        "http://10.0.0.5:8931/mcp",
        "http://192.168.1.2/mcp",
        "http://0.0.0.0:8931/mcp",
        "http://[::]:8931/mcp",
        "http://[2001:db8::1]:8931/mcp",
        // A name that only looks like this computer: no name server is asked, so only `localhost` itself is.
        "http://localhost.example.com:8931/mcp",
        "http://127.0.0.1.nip.io:8931/mcp",
        // A sign-in in the address, a port that is not one, and no scheme.
        "http://someone@127.0.0.1:8931/mcp",
        "http://127.0.0.1:0/mcp",
        "http://127.0.0.1:99999/mcp",
        "http://127.0.0.1:/mcp",
        "127.0.0.1:8931/mcp",
        "ftp://127.0.0.1/mcp",
        "http://127.0.0.1:8931/mcp#part",
    ] {
        let why = target_of(to).expect_err(to);
        assert!(
            why.contains("this computer only") && why.contains("Nothing was opened")
                || why.contains("nothing was opened"),
            "{to}: {why}"
        );
    }
    let why = target_of("https://127.0.0.1:8931/mcp").unwrap_err();
    assert!(why.contains("speaks https"), "{why}");
}

#[test]
fn a_host_is_ours_only_by_our_own_address_and_port() {
    for host in ["127.0.0.1:4100", "localhost:4100", " LOCALHOST:4100 "] {
        assert!(host_is_ours(host, 4100), "{host}");
    }
    for host in [
        "127.0.0.1:4101",
        "127.0.0.1",
        "evil.example:4100",
        "attacker.localhost:4100",
        "127.0.0.2:4100",
        "",
    ] {
        assert!(!host_is_ours(host, 4100), "{host}");
    }
    // With no port named, it is 80.
    assert!(host_is_ours("localhost", 80));
}

#[test]
fn an_origin_passes_only_when_it_is_a_page_on_this_computer() {
    for origin in [
        "http://localhost:3000",
        "https://localhost",
        "http://127.0.0.1:8080",
        "http://[::1]:5173",
        "HTTP://LOCALHOST:3000",
    ] {
        assert!(origin_is_here(origin), "{origin}");
    }
    for origin in [
        "null",
        "https://example.com",
        "http://localhost.example.com",
        "http://127.0.0.1.nip.io",
        "http://10.0.0.1",
        "http://localhost:3000/path",
        "http://someone@localhost",
        "file://",
        "http://localhost:notaport",
        "",
    ] {
        assert!(!origin_is_here(origin), "{origin}");
    }
}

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
        Some("too large")
    );
    assert_eq!(
        read_head(Vec::new(), &mut &b"GET / HTTP/1.1\r\n"[..]).err(),
        Some("ended")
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
    assert_eq!(calls_in(one, rules).len(), 1);
    let batch = br#"[{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"a"}},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"b"}}]"#;
    let found = calls_in(batch, rules);
    assert_eq!(
        found
            .iter()
            .map(|(id, c)| (id.as_str(), c.tool.as_str()))
            .collect::<Vec<_>>(),
        [("1", "a"), ("2", "b")]
    );
    assert_eq!(calls_in(b"not json", rules).len(), 0);
    assert_eq!(
        calls_in(br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, rules).len(),
        0
    );
}
