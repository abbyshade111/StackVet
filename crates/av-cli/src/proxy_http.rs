//! `av proxy --to <address> --port <port>` (backlog 0781; ADR-159, Later, 11 December 2026): the pass-through for a
//! tool server reached over HTTP on this computer. The person starts it at a terminal, leaves it running, and writes
//! the address it prints into the AI coding tool's settings in place of the server's own. It relays each request to
//! the server and each answer back, and writes down each call to a tool as the pass-through for a command does.
//!
//! What it holds to, each as the owner chose on 11 December 2026:
//!
//! - **This computer only.** The address after `--to` must be `http://` to 127.0.0.1 or another address in
//!   127.0.0.0/8, to `[::1]`, or to the name `localhost`, which is taken as 127.0.0.1 with no name server asked.
//!   Anything else is refused before anything is opened. It listens on 127.0.0.1 alone. It makes no request of its
//!   own: each one it sends is one the AI coding tool sent it, and a redirect is handed back as it came.
//! - **It checks who is asking.** A request whose `Host` is not the pass-through's own address, or whose `Origin` is
//!   there and is not an address on this computer, is answered 403 and never sent on: without this, a web page open
//!   in the person's browser could reach the server through it, which the server's own check of `Origin` is there
//!   to stop.
//! - **It changes two headers and nothing else.** `Host` is set to the server's own address, and `Connection` to
//!   `close` each way: one connection carries one request. Every other header and every byte of every body goes on
//!   as it came. No header is ever written down or printed, the one that carries a password or a token included.
//! - **It refuses out loud what it cannot relay.** HTTP/1.1 and 1.0 only, a request body sent with `Content-Length`
//!   only, and a head of at most 64 KiB; anything else is answered with a status that says so, and said once on
//!   standard error.
//! - **It never stops the tool's work.** A record that cannot be written is said once and counted, and the
//!   relaying goes on. A server that cannot be reached is answered 502, and the calls are written down unanswered.
//! - **What it writes down** is what the pass-through for a command writes, marked as kept this way: for each call to
//!   a tool, the time, the tool's name, how it was answered, a fingerprint and the size of what it was given, and a
//!   summary of at most 200 characters with any key cut out. Two answers are its own: refused by the address's HTTP
//!   status before the protocol answered, and answered some other way that it does not match. An answer with a
//!   status that is not a success whose body is the protocol's own error answering the call is a call turned down,
//!   written down with the status beside the server's own number (backlog 0812). A call whose answer is
//!   still on its way when the pass-through is stopped is not written down.
//!
//! This is the one file of `av` that opens a connection (`crates/av-cli/tests/report.rs` holds that).

use crate::proxy::{Record, now};
use av_record::http_messages::{Framing, HeadNotRead, Reading, read_head};
use av_record::passthrough::{self, Answer};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a request has to arrive whole, and the tool server to be reached.
const WAIT: Duration = Duration::from_secs(60);

/// The tool server's address, as `--to` named it and as it was checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Where to connect: always an address on this computer.
    pub addr: SocketAddr,
    /// What the server is told it was asked as, in `Host`: the address's host and port as written.
    pub host: String,
    /// The path the address names, which the person writes after the pass-through's own address.
    pub path: String,
}

const ONLY_HERE: &str = "av proxy --to takes the address of a tool server on this computer only: http:// and \
                         127.0.0.1 (or another address that starts 127.), [::1], or localhost";

/// The checked address of `to`, or why it is refused. Nothing is opened, and no name server is asked.
pub fn target_of(to: &str) -> Result<Target, String> {
    let lower = to.to_ascii_lowercase();
    if lower.starts_with("https://") {
        return Err(format!(
            "{ONLY_HERE}. {to} speaks https, which av proxy does not relay: it would need a library av does not \
             have. Nothing was opened."
        ));
    }
    let Some(rest) = lower
        .strip_prefix("http://")
        .map(|_| &to["http://".len()..])
    else {
        return Err(format!(
            "{ONLY_HERE}. {to} is not an http:// address. Nothing was opened."
        ));
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let path = if path.is_empty() { "/" } else { path };
    let refused = || format!("{ONLY_HERE}. {to} is not one, so nothing was opened.");
    if authority.contains('@') || path.contains('#') {
        return Err(refused());
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (inside, after) = v6.split_once(']').ok_or_else(refused)?;
            let ip: Ipv6Addr = inside.parse().map_err(|_| refused())?;
            (IpAddr::V6(ip), after)
        }
        None => {
            let (name, after) = match authority.find(':') {
                Some(at) => authority.split_at(at),
                None => (authority, ""),
            };
            let ip = if name.eq_ignore_ascii_case("localhost") {
                IpAddr::V4(Ipv4Addr::LOCALHOST)
            } else {
                IpAddr::V4(name.parse::<Ipv4Addr>().map_err(|_| refused())?)
            };
            (ip, after)
        }
    };
    if !host.is_loopback() {
        return Err(refused());
    }
    let port = match port {
        "" => 80,
        p => p
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|p| *p != 0)
            .ok_or_else(refused)?,
    };
    Ok(Target {
        addr: SocketAddr::new(host, port),
        host: authority.to_owned(),
        path: path.to_owned(),
    })
}

/// Whether a request's `Host` names the pass-through's own address, on `port`.
pub fn host_is_ours(host: &str, port: u16) -> bool {
    let host = host.trim().to_ascii_lowercase();
    let (name, given) = match host.rsplit_once(':') {
        Some((name, p)) => (name, p.parse::<u16>().ok()),
        None => (host.as_str(), Some(80)),
    };
    given == Some(port) && matches!(name, "127.0.0.1" | "localhost")
}

/// Whether a request's `Origin` is a page on this computer: http or https, and a host on it. `null`, sent by a page
/// with no address of its own, is not.
pub fn origin_is_here(origin: &str) -> bool {
    let origin = origin.trim().to_ascii_lowercase();
    let Some(rest) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    if rest.contains(['/', '@', '?', '#']) {
        return false;
    }
    let host = match rest.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((inside, after)) if after.is_empty() || port_ok(after) => {
                return inside.parse::<Ipv6Addr>().is_ok_and(|ip| ip.is_loopback());
            }
            _ => return false,
        },
        None => match rest.split_once(':') {
            Some((host, after)) if port_ok(&format!(":{after}")) => host,
            Some(_) => return false,
            None => rest,
        },
    };
    host == "localhost" || host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

fn port_ok(after: &str) -> bool {
    after
        .strip_prefix(':')
        .is_some_and(|p| p.parse::<u16>().is_ok())
}

/// A short answer of the pass-through's own, for a request it does not send on.
fn refuse(to: &mut TcpStream, status: &str, why: &str) {
    let body = format!("av proxy: {why}\n");
    let _ = to.write_all(
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: \
             close\r\n\r\n{body}",
            body.len()
        )
        .as_bytes(),
    );
}

/// What a refusal says on standard error, once for each kind.
struct Said(Mutex<Vec<&'static str>>);

impl Said {
    fn once(&self, what: &'static str) {
        if let Ok(mut said) = self.0.lock()
            && !said.contains(&what)
        {
            said.push(what);
            eprintln!(
                "av proxy: {what} This is said once; each such request is answered the same way."
            );
        }
    }
}

/// Everything one connection shares with the others.
struct Shared {
    target: Target,
    port: u16,
    record: Arc<Mutex<Record>>,
    rules: &'static sv_check::secrets::SecretRules,
    said: Said,
}

/// Runs the pass-through for the app at `app`: checks `to` before anything is opened, listens on 127.0.0.1 and
/// `port` (0 lets the computer pick one), and relays until it is stopped.
pub fn run(app: &Path, to: &str, port: u16) -> Result<u8, String> {
    let target = target_of(to)?;
    let rules = sv_check::secrets::SecretRules::shared()
        .map_err(|why| format!("the rules for cutting keys could not be loaded: {why}"))?;
    let path = passthrough::record_of(app);
    if path.is_none() {
        eprintln!(
            "av proxy: this computer has no folder for av's records (none of HOME, USERPROFILE, and XDG_STATE_HOME \
             is set), so nothing is written down; relaying goes on."
        );
    }
    let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port))
        .map_err(|why| format!("127.0.0.1, port {port}, could not be listened on: {why}"))?;
    let port = listener
        .local_addr()
        .map_err(|why| format!("the port listened on is not known: {why}"))?
        .port();
    println!(
        "av proxy: passing calls on to the tool server at {to}, and writing each call down for {}.",
        app.display()
    );
    println!(
        "In the AI coding tool's settings, write this address in place of the server's own, and leave this running:"
    );
    println!("  http://127.0.0.1:{port}{}", target.path);
    println!(
        "A password or a token written in those settings as a fixed header passes through unchanged and is never \
         written down. Signing in through a browser is not supported through av proxy. Stop it with Ctrl-C."
    );
    let _ = std::io::stdout().flush();
    let shared = Arc::new(Shared {
        target,
        port,
        record: Arc::new(Mutex::new(Record::new(path))),
        rules,
        said: Said(Mutex::new(Vec::new())),
    });
    for client in listener.incoming() {
        let Ok(client) = client else { continue };
        let shared = Arc::clone(&shared);
        std::thread::spawn(move || one(client, &shared));
    }
    Ok(0)
}

/// One connection from the AI coding tool: one request, sent on, and its answer handed back.
fn one(mut client: TcpStream, shared: &Shared) {
    let _ = client.set_read_timeout(Some(WAIT));
    let (head, mut body) = match read_head(Vec::new(), &mut client) {
        Ok(got) => got,
        Err(HeadNotRead::TooLarge) => {
            shared.said.once(
                "A request whose head is larger than 64 KiB was answered 431 and not sent on.",
            );
            return refuse(
                &mut client,
                "431 Request Header Fields Too Large",
                "the request's head is too large",
            );
        }
        Err(HeadNotRead::Ended) => return,
    };
    let first = String::from_utf8_lossy(&head.first).into_owned();
    let mut words = first.split(' ');
    let (method, version) = (
        words.next().unwrap_or_default().to_owned(),
        words.nth(1).unwrap_or_default(),
    );
    if !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        shared.said.once("A request in a version of HTTP other than 1.1 or 1.0 was answered 505 and not sent on.");
        return refuse(
            &mut client,
            "505 HTTP Version Not Supported",
            "only HTTP/1.1 and 1.0 are relayed",
        );
    }
    let hosts = head.all("host");
    if hosts.len() != 1 || !host_is_ours(&String::from_utf8_lossy(hosts[0]), shared.port) {
        shared.said.once(
            "A request whose Host is not this pass-through's own address was refused (403) and not sent on.",
        );
        return refuse(
            &mut client,
            "403 Forbidden",
            "the request's Host is not this pass-through's address",
        );
    }
    if head
        .all("origin")
        .iter()
        .any(|o| !origin_is_here(&String::from_utf8_lossy(o)))
    {
        shared.said.once(
            "A request from a page that is not on this computer (its Origin) was refused (403) and not sent on.",
        );
        return refuse(
            &mut client,
            "403 Forbidden",
            "the request's Origin is not on this computer",
        );
    }
    if !head.all("transfer-encoding").is_empty() {
        shared.said.once(
            "A request whose body was not sent with Content-Length was answered 411 and not sent on: av proxy \
             relays only that kind.",
        );
        return refuse(
            &mut client,
            "411 Length Required",
            "a request body is relayed only with Content-Length",
        );
    }
    let lengths = head.all("content-length");
    let length = match lengths.as_slice() {
        [] => 0,
        [one] => match String::from_utf8_lossy(one).trim().parse::<usize>() {
            Ok(n) if n <= passthrough::MAX_LINE => n,
            Ok(_) => {
                shared
                    .said
                    .once("A request body larger than 4 MiB was answered 413 and not sent on.");
                return refuse(
                    &mut client,
                    "413 Content Too Large",
                    "the request's body is too large",
                );
            }
            Err(_) => {
                return refuse(
                    &mut client,
                    "400 Bad Request",
                    "the request's Content-Length is not a number",
                );
            }
        },
        _ => {
            return refuse(
                &mut client,
                "400 Bad Request",
                "the request has more than one Content-Length",
            );
        }
    };
    let mut buf = [0u8; 16384];
    while body.len() < length {
        match client.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    body.truncate(length);
    let calls = if method == "POST" {
        passthrough::calls_in(&body, shared.rules)
    } else {
        Vec::new()
    };
    // Each call is written down as asked before it is sent on (23 December 2026): an answer may stream for as long
    // as the server keeps it open, and a call was in the record only once its answer had come.
    let numbers: Vec<u64> = match shared.record.lock() {
        Ok(mut record) => calls
            .iter()
            .map(|(_, call)| record.asked(call, true))
            .collect(),
        Err(_) => vec![0; calls.len()],
    };
    let write = |answers: &[(String, Option<Answer>)]| {
        if let Ok(mut record) = shared.record.lock() {
            for (id, answer) in answers {
                if let Some(at) = calls.iter().position(|(i, _)| i == id) {
                    record.write_line(passthrough::numbered(
                        passthrough::http_line_of(&now(), &calls[at].1, *answer),
                        numbers[at],
                    ));
                }
            }
        }
    };
    let all = |answer: Option<Answer>| -> Vec<(String, Option<Answer>)> {
        calls.iter().map(|(id, _)| (id.clone(), answer)).collect()
    };
    // Only ever an address on this computer: `target_of` checked it, and it is checked again here, where the
    // connection is opened.
    let mut server = match shared
        .target
        .addr
        .ip()
        .is_loopback()
        .then(|| TcpStream::connect_timeout(&shared.target.addr, WAIT))
    {
        Some(Ok(server)) => server,
        _ => {
            shared.said.once(
                "The tool server could not be reached: each request is answered 502 until it can.",
            );
            write(&all(None));
            return refuse(
                &mut client,
                "502 Bad Gateway",
                "the tool server could not be reached",
            );
        }
    };
    let mut sent = head.written(Some(&shared.target.host));
    sent.extend_from_slice(&body);
    if server
        .write_all(&sent)
        .and_then(|()| server.flush())
        .is_err()
    {
        write(&all(None));
        return refuse(
            &mut client,
            "502 Bad Gateway",
            "the tool server closed the connection",
        );
    }
    // An interim answer ("100 Continue") is passed over: the request was sent whole, and the answer follows it.
    let mut read_any = Vec::new();
    let (answer_head, first_bytes, status) = loop {
        let (head, rest) = match read_head(std::mem::take(&mut read_any), &mut server) {
            Ok(got) => got,
            Err(_) => {
                write(&all(None));
                return refuse(
                    &mut client,
                    "502 Bad Gateway",
                    "the tool server's answer could not be read",
                );
            }
        };
        let status = head.status();
        if (100..200).contains(&status) && status != 101 {
            read_any = rest;
            continue;
        }
        break (head, rest, status);
    };
    let events = answer_head.holds("text/event-stream");
    let json = answer_head.holds("application/json");
    let framing = Framing::of(&answer_head, &method, status);
    let mut reading = Reading::new(framing, events);
    // The answer may stream for as long as the server keeps it open: no limit on waiting for it.
    let _ = server.set_read_timeout(None);
    let mut handed = client.write_all(&answer_head.written(None)).is_ok();
    let mut next = first_bytes;
    while handed {
        if !next.is_empty() {
            reading.take(&next);
            handed = client
                .write_all(&next)
                .and_then(|()| client.flush())
                .is_ok();
        }
        if !handed || reading.done() {
            break;
        }
        match server.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => next = buf[..n].to_vec(),
        }
    }
    reading.end();
    // How each call was answered, written down before either connection is closed, so that once the tool has the
    // whole answer, its line is in the record.
    let answers: Vec<(String, Option<Answer>)> = match status {
        200..=299 if status == 202 || !(events || json) => all(Some(Answer::Elsewhere)),
        200..=299 => calls
            .iter()
            .map(|(id, _)| {
                let found = reading
                    .answers
                    .iter()
                    .find(|(answered, _)| answered == id)
                    .map(|(_, a)| *a)
                    // An answer too long for `av` to read may hold this call's: not "never answered".
                    .or(reading.not_read_whole().then_some(Answer::Elsewhere));
                (id.clone(), found)
            })
            .collect(),
        // Not a success: refused by the address before the protocol answered, unless the body is the protocol's own
        // error answering the call, which is a call the server turned down, its status kept beside it (backlog 0812).
        status => calls
            .iter()
            .map(|(id, _)| {
                let protocol = (events || json)
                    .then(|| reading.answers.iter().find(|(answered, _)| answered == id))
                    .flatten()
                    .and_then(|(_, a)| match a {
                        Answer::Refused { code } => Some(Answer::RefusedWithStatus {
                            code: *code,
                            status,
                        }),
                        _ => None,
                    });
                (
                    id.clone(),
                    Some(protocol.unwrap_or(Answer::RefusedHttp { status })),
                )
            })
            .collect(),
    };
    write(&answers);
    let _ = client.shutdown(std::net::Shutdown::Both);
    let _ = server.shutdown(std::net::Shutdown::Both);
}

#[cfg(test)]
#[path = "proxy_http_tests.rs"]
mod tests;
