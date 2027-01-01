//! `av proxy --to` (backlog 0781; ADR-159, Later, 11 December 2026), run as a person runs it: started at a terminal
//! in front of a tool server reached at an address on this computer, with requests sent to the address it prints, as
//! an AI coding tool sends them. The tool server here is a few lines of this file that answer by a call's id, and
//! keep every request they are sent, so a test can read what the pass-through sent on.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-proxy-http-{test}-{}",
        std::process::id()
    ))
}

fn call(id: u32, tool: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments}}}}}"#
    )
}

/// What the tool server answers to a request with this path and body.
fn answer_to(path: &str, body: &str) -> Vec<u8> {
    let json = |text: &str| {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nMcp-Session-Id: s-1\r\nContent-Length: {}\r\n\r\n{text}",
            text.len()
        )
        .into_bytes()
    };
    if path.ends_with("/locked") {
        return b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Bearer\r\nContent-Length: 0\r\n\r\n".to_vec();
    }
    // A status that is not a success (backlog 0812): with the protocol's own error answering the call, as the MCP
    // project's example server answered a call missing a header its revision requires; with an error answering
    // another call; and with a body that is not JSON.
    if path.ends_with("/strict") {
        let text = r#"{"jsonrpc":"2.0","id":10,"error":{"code":-32020,"message":"the request headers and body disagree"}}"#;
        return format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{text}",
            text.len()
        )
        .into_bytes();
    }
    if path.ends_with("/broken") {
        let text = r#"{"jsonrpc":"2.0","id":99,"error":{"code":-32603,"message":"internal"}}"#;
        return format!(
            "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{text}",
            text.len()
        )
        .into_bytes();
    }
    if path.ends_with("/plain") {
        let text = r#"{"jsonrpc":"2.0","id":12,"error":{"code":-32020,"message":"x"}}"#;
        return format!(
            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{text}",
            text.len()
        )
        .into_bytes();
    }
    if path.ends_with("/moved") {
        return b"HTTP/1.1 302 Found\r\nLocation: http://example.com/elsewhere\r\nContent-Length: 0\r\n\r\n".to_vec();
    }
    if body.starts_with('[') {
        return json(
            r#"[{"jsonrpc":"2.0","id":6,"result":{"content":[]}},{"jsonrpc":"2.0","id":7,"error":{"code":-32602,"message":"bad"}}]"#,
        );
    }
    if body.contains(r#""id":1,"#) {
        return json(
            r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"THE ANSWER TEXT"}]}}"#,
        );
    }
    if body.contains(r#""id":2,"#) {
        // A stream of events, closed when it is done: a note of progress, then the answer over two data lines.
        return b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n\
                 event: message\r\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\r\n\r\n\
                 data: {\"jsonrpc\":\"2.0\",\"id\":2,\r\ndata: \"result\":{\"content\":[],\"isError\":true}}\r\n\r\n"
            .to_vec();
    }
    if body.contains(r#""id":3,"#) {
        return b"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\n".to_vec();
    }
    if body.contains(r#""id":4,"#) {
        return json(
            r#"{"jsonrpc":"2.0","id":4,"error":{"code":-32601,"message":"no such tool"}}"#,
        );
    }
    if body.contains(r#""id":5,"#) {
        let text = r#"{"jsonrpc":"2.0","id":5,"result":{"content":[]}}"#;
        let (a, b) = text.split_at(11);
        return format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{a}\r\n{:x}\r\n{b}\r\n0\r\n\r\n",
            a.len(),
            b.len()
        )
        .into_bytes();
    }
    if path.ends_with("/picture") {
        // One event on one line, longer than `av` reads, as a picture in an answer comes (backlog 1096).
        let picture = "A".repeat(5 * 1024 * 1024);
        return format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\ndata: \
             {{\"jsonrpc\":\"2.0\",\"id\":13,\"result\":{{\"content\":[{{\"type\":\"image\",\"data\":\"{picture}\"}}]}}}}\n\n"
        )
        .into_bytes();
    }
    json("{}")
}

/// A tool server on this computer: gives its port, and every request it was sent, whole.
fn tool_server() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let got = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&got);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let head_end = loop {
                if let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break at + 4;
                }
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break 0,
                    Ok(n) => raw.extend_from_slice(&buf[..n]),
                }
            };
            if head_end == 0 {
                continue;
            }
            let head = String::from_utf8_lossy(&raw[..head_end]).into_owned();
            let length: usize = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|n| n.trim().parse().unwrap())
                })
                .unwrap_or(0);
            while raw.len() < head_end + length {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => raw.extend_from_slice(&buf[..n]),
                }
            }
            let text = String::from_utf8_lossy(&raw).into_owned();
            let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
            let answer = answer_to(&path, &text[head_end..]);
            kept.lock().unwrap().push(text);
            let _ = stream.write_all(&answer);
        }
    });
    (port, got)
}

/// `av proxy --to`, running, and the port it said to use. Stopped when the test is done with it.
struct Running {
    child: Child,
    port: u16,
    printed: String,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Starts `av proxy --to <to> --port 0` for `app`, and reads the address it prints.
fn start(app: &Path, state: &Path, to: &str) -> Running {
    let mut child = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args([
            "proxy",
            "--app",
            app.to_str().unwrap(),
            "--to",
            to,
            "--port",
            "0",
        ])
        .env("XDG_STATE_HOME", state)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("av runs");
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut printed = String::new();
    let mut port = None;
    // Up to the line that says how to stop it, the last of what it prints when it starts.
    while !printed.contains("Ctrl-C") {
        let line = lines.next().expect("av proxy prints its address").unwrap();
        printed.push_str(&line);
        printed.push('\n');
        if let Some(rest) = line.trim().strip_prefix("http://127.0.0.1:") {
            port = Some(rest.split('/').next().unwrap().parse().unwrap());
        }
    }
    let port = port.expect("an address to use");
    // The rest of what it prints, read so that it never waits on a full pipe.
    std::thread::spawn(move || lines.for_each(drop));
    Running {
        child,
        port,
        printed,
    }
}

/// Sends `request` as it is to the pass-through on `port`, and gives the whole answer.
fn send(port: u16, request: &[u8]) -> String {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.write_all(request).unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    String::from_utf8_lossy(&answer).into_owned()
}

fn post(port: u16, path: &str, extra: &str, body: &str) -> String {
    send(
        port,
        format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: \
             application/json, text/event-stream\r\n{extra}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .as_bytes(),
    )
}

/// The record's text for `app`, as `av` keeps it under `state`.
fn record_text(app: &Path, state: &Path) -> String {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join("stackvet/proxy-records")
        .join(format!("{}.jsonl", &key[..16]));
    std::fs::read_to_string(&path).unwrap_or_default()
}

/// The record's calls, each as (tool, answer, the line).
fn calls(app: &Path, state: &Path) -> Vec<(String, String, serde_json::Value)> {
    record_text(app, state)
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("a line of JSON"))
        .filter(|l| l.get("event").is_none())
        .map(|l| {
            (
                l["tool"].as_str().unwrap().to_owned(),
                l["answer"].as_str().unwrap().to_owned(),
                l,
            )
        })
        .collect()
}

#[test]
fn a_request_and_its_answer_pass_unchanged_but_for_host_and_connection_and_the_call_is_written_down()
 {
    let (app, state) = (folder("relay"), folder("relay-state"));
    let (server, got) = tool_server();
    let running = start(&app, &state, &format!("http://127.0.0.1:{server}/mcp"));
    assert!(
        running
            .printed
            .contains(&format!("http://127.0.0.1:{}/mcp", running.port)),
        "{}",
        running.printed
    );
    assert!(
        running
            .printed
            .contains("Signing in through a browser is not supported"),
        "{}",
        running.printed
    );
    // Built from pieces, so no token is written here whole.
    let token = [
        "sk-ant-",
        "api03-",
        "Zq9",
        "Xw8Vu7Ts6Rq5Po4Nm3Lk2Ji1Hg0FeDcBa",
    ]
    .concat();
    let body = call(1, "read_file", r#"{"path":"src/app.py"}"#);
    let answer = post(
        running.port,
        "/mcp",
        &format!(
            "Authorization: Bearer {token}\r\nX-Odd-Header:  kept as it was \r\nConnection: keep-alive\r\n"
        ),
        &body,
    );
    // What the server answered comes back whole, its own headers and the answer's text included.
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.contains("Mcp-Session-Id: s-1\r\n"), "{answer}");
    assert!(answer.contains("Connection: close\r\n"), "{answer}");
    assert!(answer.ends_with("THE ANSWER TEXT\"}]}}"), "{answer}");
    // What the server was sent: Host set to its own address, Connection to close, every other header and the body
    // as they came, the sign-in header included.
    let sent = got.lock().unwrap().clone();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].starts_with("POST /mcp HTTP/1.1\r\n"), "{}", sent[0]);
    assert!(
        sent[0].contains(&format!("\r\nHost: 127.0.0.1:{server}\r\n")),
        "{}",
        sent[0]
    );
    assert!(
        sent[0].contains(&format!("\r\nAuthorization: Bearer {token}\r\n")),
        "the sign-in header goes on"
    );
    assert!(
        sent[0].contains("\r\nX-Odd-Header:  kept as it was \r\n"),
        "{}",
        sent[0]
    );
    assert!(
        sent[0].contains("\r\nConnection: close\r\n") && !sent[0].contains("keep-alive"),
        "{}",
        sent[0]
    );
    assert!(sent[0].ends_with(&format!("\r\n\r\n{body}")), "{}", sent[0]);
    // The call is written down, marked as kept over HTTP, and no header is: not the token, nor any piece of it.
    let calls = calls(&app, &state);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(
        (calls[0].0.as_str(), calls[0].1.as_str()),
        ("read_file", "ok")
    );
    assert_eq!(calls[0].2["via"], "http");
    let record = record_text(&app, &state);
    for never in [
        &token[..],
        "Zq9Xw8",
        "Authorization",
        "Bearer",
        "X-Odd-Header",
        "THE ANSWER TEXT",
    ] {
        assert!(!record.contains(never), "the record holds {never}");
    }
}

#[test]
fn each_way_of_answering_is_written_down_as_it_was_answered() {
    let (app, state) = (folder("answers"), folder("answers-state"));
    let (server, _) = tool_server();
    let running = start(&app, &state, &format!("http://localhost:{server}/mcp"));
    let port = running.port;
    // A stream of events: passed on whole, the note of progress included, and its answer found.
    let events = post(port, "/mcp", "", &call(2, "run_tests", "{}"));
    assert!(
        events.contains("notifications/progress") && events.contains("\"isError\":true"),
        "{events}"
    );
    // Taken, with the answer to come some other way; the protocol's own error; chunked; a batch of two.
    let accepted = post(port, "/mcp", "", &call(3, "slow_tool", "{}"));
    assert!(accepted.starts_with("HTTP/1.1 202 Accepted"), "{accepted}");
    let refused = post(port, "/mcp", "", &call(4, "no_such", "{}"));
    assert!(refused.contains("-32601"), "{refused}");
    let chunked = post(port, "/mcp", "", &call(5, "chunky", "{}"));
    assert!(
        chunked.contains("Transfer-Encoding: chunked") && chunked.ends_with("0\r\n\r\n"),
        "{chunked}"
    );
    let batch = format!("[{},{}]", call(6, "first", "{}"), call(7, "second", "{}"));
    assert!(post(port, "/mcp", "", &batch).contains("-32602"));
    // Refused by the address, before the protocol said anything; and a redirect, handed back and never followed.
    let locked = post(port, "/mcp/locked", "", &call(8, "locked_tool", "{}"));
    assert!(
        locked.starts_with("HTTP/1.1 401 Unauthorized")
            && locked.contains("WWW-Authenticate: Bearer"),
        "{locked}"
    );
    let moved = post(port, "/mcp/moved", "", &call(9, "moved_tool", "{}"));
    assert!(
        moved.contains("Location: http://example.com/elsewhere"),
        "{moved}"
    );
    // The protocol's own error in an answer whose status is not a success; an error answering another call; and a
    // body that is not JSON. Each is handed back as it came.
    let strict = post(port, "/mcp/strict", "", &call(10, "strict_tool", "{}"));
    assert!(
        strict.starts_with("HTTP/1.1 400 Bad Request") && strict.contains("-32020"),
        "{strict}"
    );
    let broken = post(port, "/mcp/broken", "", &call(11, "broken_tool", "{}"));
    assert!(broken.starts_with("HTTP/1.1 500"), "{broken}");
    let plain = post(port, "/mcp/plain", "", &call(12, "plain_tool", "{}"));
    assert!(plain.starts_with("HTTP/1.1 400 Bad Request"), "{plain}");
    let mut seen: Vec<(String, String)> = calls(&app, &state)
        .into_iter()
        .map(|(tool, answer, line)| {
            let extra = match (line.get("code"), line.get("status")) {
                (Some(code), Some(status)) => format!(" {code} {status}"),
                (Some(code), _) => format!(" {code}"),
                (_, Some(status)) => format!(" {status}"),
                _ => String::new(),
            };
            (tool, format!("{answer}{extra}"))
        })
        .collect();
    seen.sort();
    let expected = [
        ("broken_tool", "refused-http 500"),
        ("chunky", "ok"),
        ("first", "ok"),
        ("locked_tool", "refused-http 401"),
        ("moved_tool", "refused-http 302"),
        ("no_such", "refused -32601"),
        ("plain_tool", "refused-http 400"),
        ("run_tests", "tool-error"),
        ("second", "refused -32602"),
        ("slow_tool", "answered-elsewhere"),
        ("strict_tool", "refused -32020 400"),
    ];
    assert_eq!(
        seen,
        expected.map(|(t, a)| (t.to_owned(), a.to_owned())),
        "each call, as it was answered"
    );
}

/// The report once said that the server never answered this call (backlog 1096).
#[test]
fn an_answer_longer_than_av_reads_passes_whole_and_is_not_written_down_as_no_answer() {
    let root = folder("picture");
    let (app, state) = (root.join("app"), root.join("state"));
    std::fs::create_dir_all(&app).unwrap();
    let (port, _) = tool_server();
    let av = start(&app, &state, &format!("http://127.0.0.1:{port}/picture"));
    let got = post(av.port, "/picture", "", &call(13, "draw", "{}"));
    assert!(
        got.len() > 5 * 1024 * 1024 && got.ends_with("}]}}\n\n"),
        "{} bytes came",
        got.len()
    );
    let written = calls(&app, &state);
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(
        (written[0].0.as_str(), written[0].1.as_str()),
        ("draw", "answered-elsewhere")
    );
}

#[test]
fn a_request_not_from_this_pass_through_s_address_or_from_a_page_elsewhere_is_refused_and_never_sent_on()
 {
    let (app, state) = (folder("guard"), folder("guard-state"));
    let (server, got) = tool_server();
    let running = start(&app, &state, &format!("http://127.0.0.1:{server}/mcp"));
    let port = running.port;
    let body = call(1, "read_file", "{}");
    let with_host = |host: &str, extra: &str| {
        send(
            port,
            format!(
                "POST /mcp HTTP/1.1\r\nHost: {host}\r\n{extra}Content-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
    };
    for (host, extra, why) in [
        ("evil.example", "", "Host"),
        (&format!("attacker.localhost:{port}")[..], "", "Host"),
        (&format!("127.0.0.1:{}", port + 1)[..], "", "Host"),
        (
            &format!("127.0.0.1:{port}\r\nHost: evil.example")[..],
            "",
            "Host",
        ),
        (
            &format!("127.0.0.1:{port}")[..],
            "Origin: https://evil.example\r\n",
            "Origin",
        ),
        (
            &format!("127.0.0.1:{port}")[..],
            "Origin: null\r\n",
            "Origin",
        ),
        (
            &format!("localhost:{port}")[..],
            "Origin: http://localhost.evil.example\r\n",
            "Origin",
        ),
    ] {
        let answer = with_host(host, extra);
        assert!(
            answer.starts_with("HTTP/1.1 403 Forbidden"),
            "{host} {extra}: {answer}"
        );
        assert!(answer.contains(why), "{answer}");
    }
    // A request body not sent with Content-Length, and a version it does not relay: refused out loud.
    let chunked = send(
        port,
        format!("POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n").as_bytes(),
    );
    assert!(chunked.starts_with("HTTP/1.1 411"), "{chunked}");
    let old = send(port, b"GET /mcp HTTP/0.9\r\nHost: x\r\n\r\n");
    assert!(old.starts_with("HTTP/1.1 505"), "{old}");
    assert!(
        got.lock().unwrap().is_empty(),
        "nothing refused reached the server"
    );
    assert!(
        calls(&app, &state).is_empty(),
        "nothing refused here is a call the server was sent"
    );
    // The setup worked: the same request, from its own address and a page on this computer, goes through.
    let answer = with_host(
        &format!("localhost:{port}"),
        "Origin: http://localhost:3000\r\n",
    );
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    assert_eq!(got.lock().unwrap().len(), 1);
}

/// Waits for `av` to end, at most `limit`. An `av` still running then took an address it should have refused and
/// is listening: it is stopped, and the test fails at once rather than waiting forever (found by breaking the
/// address check, 11 December 2026, when this test hung).
fn ended_within(mut child: Child, limit: Duration, to: &str) -> std::process::Output {
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > limit {
            let _ = child.kill();
            let out = child.wait_with_output().unwrap();
            panic!(
                "{to}: av proxy was still running after {limit:?}, so it took the address: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

#[test]
fn an_address_off_this_computer_is_refused_before_anything_is_opened() {
    let (app, state) = (folder("off"), folder("off-state"));
    for to in [
        "http://example.com:8931/mcp",
        "http://10.0.0.5:8931/mcp",
        "https://127.0.0.1:8931/mcp",
        "http://localhost.example.com/mcp",
    ] {
        let child = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
            .args([
                "proxy",
                "--app",
                app.to_str().unwrap(),
                "--to",
                to,
                "--port",
                "0",
            ])
            .env("XDG_STATE_HOME", &state)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = ended_within(child, Duration::from_secs(20), to);
        let (stdout, stderr) = (
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        assert_eq!(out.status.code(), Some(3), "{to}: {stdout}{stderr}");
        assert!(stderr.contains("on this computer only"), "{to}: {stderr}");
        assert!(
            stderr.to_lowercase().contains("nothing was opened"),
            "{to}: {stderr}"
        );
        assert!(
            !stdout.contains("http://127.0.0.1:"),
            "{to}: it printed an address to use: {stdout}"
        );
    }
    // Both forms at once, and --to with no port, are refused.
    for args in [
        &[
            "proxy",
            "--to",
            "http://127.0.0.1:1/mcp",
            "--port",
            "0",
            "--",
            "sh",
        ][..],
        &["proxy", "--to", "http://127.0.0.1:1/mcp"][..],
    ] {
        let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
            .args(args)
            .env("XDG_STATE_HOME", &state)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3), "{args:?}");
    }
    assert_eq!(record_text(&app, &state), "", "nothing was written down");
}

#[test]
fn a_server_that_cannot_be_reached_is_answered_502_and_the_call_written_down_unanswered() {
    let (app, state) = (folder("down"), folder("down-state"));
    // A port that was free a moment ago, and is closed now.
    let closed = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let running = start(&app, &state, &format!("http://127.0.0.1:{closed}/mcp"));
    let answer = post(running.port, "/mcp", "", &call(1, "read_file", "{}"));
    assert!(answer.starts_with("HTTP/1.1 502 Bad Gateway"), "{answer}");
    let calls = calls(&app, &state);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(
        (calls[0].0.as_str(), calls[0].1.as_str()),
        ("read_file", "unanswered")
    );
}

#[test]
fn a_report_says_which_calls_went_over_http_and_how_they_were_answered() {
    let (app, state) = (folder("report"), folder("report-state"));
    let (server, _) = tool_server();
    {
        let running = start(&app, &state, &format!("http://127.0.0.1:{server}/mcp"));
        post(running.port, "/mcp", "", &call(1, "read_file", "{}"));
        post(running.port, "/mcp", "", &call(3, "slow_tool", "{}"));
        post(
            running.port,
            "/mcp/locked",
            "",
            &call(8, "locked_tool", "{}"),
        );
        post(
            running.port,
            "/mcp/strict",
            "",
            &call(10, "strict_tool", "{}"),
        );
    }
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--proxy-record"])
        .env("XDG_STATE_HOME", &state)
        .env("XDG_CONFIG_HOME", &state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("4 calls written down"), "{text}");
    assert!(
        text.contains("1 answered, 1 turned down by the server."),
        "{text}"
    );
    assert!(
        text.contains("4 of them went through av proxy --to, to a tool server on this computer reached at an address."),
        "{text}"
    );
    // The protocol answered the one sent without what its revision asks for: turned down, and said to be (backlog 0812).
    assert!(
        text.contains(
            "1 was turned down by the tool server in an answer whose HTTP status was not a success (such as 400), \
             the protocol's own error in its body: counted as turned down."
        ),
        "{text}"
    );
    assert!(
        text.contains("1 was refused by that address before the tool server's protocol answered"),
        "{text}"
    );
    assert!(
        text.contains("1 was answered some other way that av proxy does not match"),
        "{text}"
    );
    // None is counted as never answered: the one that will be answered some other way is not.
    assert!(
        !text.contains("never answered before av proxy ended"),
        "{text}"
    );
}
