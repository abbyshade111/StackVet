//! Backlog 0625, part 4, ADR-149: a WebSocket handshake that carries messages is written as a client writes one, the
//! frames straight after the headers; a handshake with no messages, and every other request, are written as before.
//! Through the real sidecar, against a real server that does not read what comes with the handshake, the messages go
//! only after its `101`, in each of the sidecar's ways of sending; and a server that stops is told from one that
//! does not.

use super::*;
use sv_check::probes::ProbeRequest;

fn upgrade(body: Option<Vec<u8>>) -> ProbeRequest {
    ProbeRequest {
        id: "ws".into(),
        method: "GET".into(),
        path: "/ws".into(),
        headers: vec![
            ("Upgrade".into(), "websocket".into()),
            ("Connection".into(), "Upgrade".into()),
            (
                "Sec-WebSocket-Key".into(),
                "c3Ytc2lnbmFsaW5nLXByb2Jl".into(),
            ),
            ("Sec-WebSocket-Version".into(), "13".into()),
        ],
        body,
    }
}

#[test]
fn the_frames_follow_the_handshake_with_no_length_and_no_close() {
    let frames = sv_check::signaling::text_frame(b"Hello");
    let raw = request_bytes(&upgrade(Some(frames.clone())), "app").expect("written");
    let head_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a blank line")
        + 4;
    let head = String::from_utf8(raw[..head_end].to_vec()).unwrap();
    assert!(
        head.starts_with("GET /ws HTTP/1.1\r\nHost: app\r\n"),
        "{head}"
    );
    assert!(
        !head.contains("Content-Length") && !head.contains("Connection: close"),
        "{head}"
    );
    assert_eq!(head.matches("Connection:").count(), 1, "{head}");
    assert_eq!(&raw[head_end..], frames.as_slice());
}

#[test]
fn a_handshake_with_no_messages_and_an_ordinary_request_are_as_before() {
    let plain = String::from_utf8(request_bytes(&upgrade(None), "app").unwrap()).unwrap();
    assert!(
        plain.starts_with("GET /ws HTTP/1.0\r\nHost: app\r\nConnection: close\r\n"),
        "{plain}"
    );
    let post = ProbeRequest {
        id: "p".into(),
        method: "POST".into(),
        path: "/notes".into(),
        headers: Vec::new(),
        body: Some(b"a=1".to_vec()),
    };
    let post = String::from_utf8(request_bytes(&post, "app").unwrap()).unwrap();
    assert!(post.contains("Content-Length: 3\r\n\r\na=1"), "{post}");
}

/// A signaling server in Node, with a WebSocket reader of its own (not `sv`'s): it answers `{"type":"ping"}` with
/// `{"type":"pong"}` and drops what it cannot read. Like aiohttp, it does not read bytes that came with the handshake,
/// so a client that sends its messages before the `101` is never answered. With `FRAGILE=1` it stops altogether on a
/// message it cannot read, as a signaling server without a guard does. A handshake to any other path is refused, and
/// anything sent after the refusal is told back.
const SERVER: &str = r#"
const http = require('http'), crypto = require('crypto');
const fragile = process.env.FRAGILE === '1';
const s = http.createServer((q, r) => { r.writeHead(404); r.end('not here'); });
s.on('upgrade', (req, sock, head) => {
  if (req.url !== '/ws') {
    // Refused: anything sent after the refusal is told back, and the connection ends a moment later.
    sock.write('HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n');
    sock.on('data', () => sock.write('sent-after-the-refusal'));
    setTimeout(() => sock.end(), 1500);
    return;
  }
  const accept = crypto.createHash('sha1')
    .update(req.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  sock.write('HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n' +
    'Sec-WebSocket-Accept: ' + accept + '\r\n\r\n');
  let buf = Buffer.alloc(0);
  sock.on('data', d => {
    buf = Buffer.concat([buf, d]);
    for (;;) {
      if (buf.length < 2) return;
      const op = buf[0] & 15; let len = buf[1] & 127, at = 2;
      if (len === 126) { if (buf.length < 4) return; len = buf.readUInt16BE(2); at = 4; }
      else if (len === 127) { if (buf.length < 10) return; len = Number(buf.readBigUInt64BE(2)); at = 10; }
      if (buf.length < at + 4 + len) return;
      const mask = buf.subarray(at, at + 4);
      const p = Buffer.from(buf.subarray(at + 4, at + 4 + len)).map((b, i) => b ^ mask[i % 4]);
      buf = buf.subarray(at + 4 + len);
      if (op === 8) { sock.end(Buffer.from([0x88, 0])); return; }
      if (op !== 1) continue;
      try {
        if (JSON.parse(p.toString()).type === 'ping') {
          const o = Buffer.from('{"type":"pong"}');
          sock.write(Buffer.concat([Buffer.from([0x81, o.length]), o]));
        }
      } catch (e) { if (fragile) process.exit(1); }
    }
  });
});
s.listen(8080);
"#;

fn signaling() -> sv_manifest::Signaling {
    sv_manifest::Signaling {
        path: "/ws".into(),
        message: "{\"type\":\"ping\"}".into(),
        answer: "pong".into(),
    }
}

/// What one server gave: the three connections through the session, the first through an exec of its own, and the
/// first sent the old way, whole.
struct Seen {
    in_session: Vec<Option<sv_check::probes::ProbeResponse>>,
    on_its_own: Option<sv_check::probes::ProbeResponse>,
    took: std::time::Duration,
    refused: Option<sv_check::probes::ProbeResponse>,
    whole: String,
    sessions: usize,
}

#[test]
fn through_the_real_sidecar_the_messages_wait_for_the_101_and_a_server_that_stops_is_told_from_one_that_does_not()
 {
    let backend = DockerBackend::new();
    if backend.available().is_err() {
        println!("no container backend here; this needs one");
        sv_check::test_support::backend_may_be_absent();
        return;
    }
    let network = format!("sv-ws-{}-{}", std::process::id(), crate::random_hex(3));
    let sturdy = format!("{network}-sturdy");
    let fragile = format!("{network}-fragile");
    let sidecar = format!("{network}-probe");
    let _ = backend.docker(&["network", "create", "--internal", &network]);
    let start = |name: &str, how: &str| {
        backend.docker(&[
            "run",
            "-d",
            "--rm",
            "--name",
            name,
            "--network",
            &network,
            "-e",
            how,
            PROVIDER_IMAGE,
            "node",
            "-e",
            SERVER,
        ])
    };
    let started = [start(&sturdy, "FRAGILE=0"), start(&fragile, "FRAGILE=1")];
    let probe_started = backend.docker(&[
        "run",
        "-d",
        "--rm",
        "--name",
        &sidecar,
        "--network",
        &network,
        "--tmpfs",
        PROBE_TMPFS,
        PROBE_IMAGE,
        "sleep",
        "300",
    ]);
    let up = started.iter().all(|s| matches!(s, Ok((0, _)))) && matches!(probe_started, Ok((0, _)));
    let asked = sv_check::signaling::requests(Some(&signaling()));
    let seen = up.then(|| {
        let ping = sv_check::probes::ProbeRequest {
            id: "up".into(),
            ..asked[0].clone()
        };
        let plain = sv_check::probes::ProbeRequest {
            id: "up".into(),
            method: "GET".into(),
            path: "/".into(),
            headers: Vec::new(),
            body: None,
        };
        // Each server answers before anything is judged: at most 20 seconds, the old way, so no session starts yet.
        for server in [&sturdy, &fragile] {
            let answered = (0..20).any(|_| {
                let answered = backend
                    .probe(&Via::FreshContainer(&network), server, 8080, &plain)
                    .is_some_and(|r| r.status == 404);
                if !answered {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                answered
            });
            assert!(answered, "the test server {server} never answered");
        }
        let via = Via::Sidecar(&sidecar);
        let mut seen = Vec::new();
        for server in [&sturdy, &fragile] {
            // The old way: the handshake and the message as one write. The server never reads the message.
            let raw = request_bytes(&ping, server).expect("written");
            let whole = backend
                .inside_fence_with_input(&via, &["sh", "-c", &exchange_script(server, 8080)], &raw)
                .map(|(_, out)| out)
                .unwrap_or_default();
            // Sent at the same moment, the messages could not wait: none goes that way.
            let together = backend.probe_together(&via, server, 8080, &asked[..1]);
            assert!(together.is_none(), "{together:?}");
            // The one-off exec, as when no session will start.
            let began = std::time::Instant::now();
            let on_its_own = backend.probe(&Via::FreshContainer(&network), server, 8080, &asked[0]);
            let took = began.elapsed();
            // A handshake the server refuses: its messages are never sent.
            let elsewhere = sv_check::probes::ProbeRequest {
                id: "elsewhere".into(),
                path: "/elsewhere".into(),
                ..asked[0].clone()
            };
            let refused = backend.probe(&via, server, 8080, &elsewhere);
            // The run's own way: the three connections in turn, in one batch with an ordinary request either side.
            let mut batch = vec![plain.clone()];
            batch.extend(asked.iter().cloned());
            batch.push(plain.clone());
            let answers = backend
                .probe_in_turn(&via, server, 8080, &batch)
                .expect("sent");
            seen.push(Seen {
                in_session: answers[1..4].to_vec(),
                on_its_own,
                took,
                refused,
                whole,
                sessions: backend
                    .sessions_started
                    .load(std::sync::atomic::Ordering::Relaxed),
            });
        }
        seen
    });
    let _ = backend.docker(&["rm", "-f", &sturdy, &fragile, &sidecar]);
    let _ = backend.docker(&["network", "rm", &network]);
    let seen = seen.unwrap_or_else(|| {
        panic!("the test containers did not start: {started:?} {probe_started:?}")
    });
    let (sturdy, fragile) = (&seen[0], &seen[1]);

    // The setup: the server is one that the old way fails against, so the test can tell waiting from not.
    assert!(sturdy.whole.starts_with("HTTP/1.1 101"), "{}", sturdy.whole);
    assert!(
        !sturdy.whole.contains("pong"),
        "sent whole, the message is never read: {}",
        sturdy.whole
    );
    // Waiting for the 101, through an exec of its own and through the session the batch used.
    let first = sturdy.on_its_own.as_ref().expect("answered on its own");
    assert!(
        first.status == 101 && first.body.contains("pong"),
        "{first:?}"
    );
    // Ended by the goodbye two seconds after the messages, not by the 15-second limit.
    assert!(
        sturdy.took < std::time::Duration::from_secs(10),
        "{:?}",
        sturdy.took
    );
    let refused = sturdy.refused.as_ref().expect("the refusal was read");
    assert_eq!(refused.status, 403, "{refused:?}");
    assert!(
        !refused.body.contains("sent-after"),
        "messages follow only a 101: {refused:?}"
    );
    assert!(
        sturdy.sessions >= 1,
        "the batch's WebSocket requests went through the session"
    );
    let ids: Vec<_> = sturdy
        .in_session
        .iter()
        .map(|r| r.as_ref().map(|r| r.id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            Some("signaling-before"),
            Some("signaling-malformed"),
            Some("signaling-after")
        ]
    );
    let responses: Vec<_> = sturdy.in_session.iter().flatten().cloned().collect();
    assert!(responses[2].body.contains("pong"), "{:?}", responses[2]);
    let (findings, verified, not_assessed) =
        sv_check::signaling::evaluate(&responses, Some(&signaling()), &[], None);
    assert!(
        findings.is_empty() && not_assessed.is_empty(),
        "{findings:?} {not_assessed:?}"
    );
    assert_eq!(verified.len(), 1, "the sturdy server is credited in part");

    // The fragile server answered before, and nothing after the malformed messages stopped it.
    let fragile_responses: Vec<_> = fragile.in_session.iter().flatten().cloned().collect();
    assert!(
        fragile_responses
            .first()
            .is_some_and(|r| r.id == "signaling-before" && r.body.contains("pong")),
        "{fragile_responses:?}"
    );
    let (findings, verified, _) =
        sv_check::signaling::evaluate(&fragile_responses, Some(&signaling()), &[], None);
    assert_eq!(findings.len(), 1, "{fragile_responses:?}");
    assert!(verified.is_empty());
}
