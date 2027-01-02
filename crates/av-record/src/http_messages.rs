//! How `av proxy --to` reads the HTTP messages it passes on (ADR-159; backlog 0781): a message's head, and the answers
//! to calls in an answer's body. Nothing here opens a connection or sends anything; `av`'s `proxy_http` does, and had
//! this inside it until 1 January 2027 (backlog 1096), where no fuzzing target could call it.

// Every byte this file reads was written by something else, so nothing is taken by its position, where a place that is
// not there stops the whole run (backlog 0883).
#![cfg_attr(not(test), deny(clippy::indexing_slicing, clippy::string_slice))]

use crate::passthrough::{self, Answer};
use std::io::Read;

/// The most a request's or an answer's head may hold, its first line and headers together.
pub const MAX_HEAD: usize = 64 * 1024;

/// A request's or an answer's head: its first line, and each header as written, with its name in lower case.
pub struct Head {
    pub first: Vec<u8>,
    headers: Vec<(String, Vec<u8>)>,
}

impl Head {
    /// Each value the head gives for `name`, which is in lower case, as it was written.
    pub fn all(&self, name: &str) -> Vec<&[u8]> {
        self.headers
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, line)| value_of(line))
            .collect()
    }

    /// The first value the head gives for `name`, without the spaces around it.
    pub fn one(&self, name: &str) -> Option<String> {
        self.all(name)
            .first()
            .map(|v| String::from_utf8_lossy(v).trim().to_owned())
    }

    /// An answer's status: 0 when its first line gives none.
    pub fn status(&self) -> u16 {
        String::from_utf8_lossy(&self.first)
            .split(' ')
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    /// Whether the body is of this kind, which is in lower case.
    pub fn holds(&self, kind: &str) -> bool {
        self.one("content-type")
            .is_some_and(|t| t.to_ascii_lowercase().starts_with(kind))
    }

    /// The head as it goes on: `Host` set to `host` when one is given, `Connection` to `close`, every other header
    /// as it came.
    pub fn written(&self, host: Option<&str>) -> Vec<u8> {
        let mut out = self.first.clone();
        out.extend_from_slice(b"\r\n");
        for (name, line) in &self.headers {
            match (name.as_str(), host) {
                ("connection", _) => continue,
                ("host", Some(host)) => {
                    out.extend_from_slice(b"Host: ");
                    out.extend_from_slice(host.as_bytes());
                }
                _ => out.extend_from_slice(line),
            }
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"Connection: close\r\n\r\n");
        out
    }
}

fn value_of(line: &[u8]) -> &[u8] {
    let mut parts = line.splitn(2, |b| *b == b':');
    parts.nth(1).unwrap_or_default()
}

/// Why no head was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadNotRead {
    /// It is larger than `MAX_HEAD`.
    TooLarge,
    /// The connection ended first.
    Ended,
}

/// Reads a head from `from`, after the bytes `got` already read of it, and gives what came after the head in the
/// same reads. `Err` when the connection ended first or the head is larger than `MAX_HEAD`, saying which.
pub fn read_head(mut got: Vec<u8>, from: &mut impl Read) -> Result<(Head, Vec<u8>), HeadNotRead> {
    let mut buf = [0u8; 8192];
    // How much is known to hold no end, so a head that comes a few bytes at a time is not looked through again each time.
    let mut looked = 0;
    let end = loop {
        let new = got.get(looked..).unwrap_or_default();
        if let Some(at) = new.windows(4).position(|w| w == b"\r\n\r\n") {
            break looked + at;
        }
        looked = got.len().saturating_sub(3);
        if got.len() > MAX_HEAD {
            return Err(HeadNotRead::TooLarge);
        }
        match from.read(&mut buf) {
            Ok(0) | Err(_) => return Err(HeadNotRead::Ended),
            Ok(n) => got.extend(buf.iter().take(n)),
        }
    };
    if end > MAX_HEAD {
        return Err(HeadNotRead::TooLarge);
    }
    let rest = got.split_off(end + 4);
    got.truncate(end);
    let mut lines = got
        .split(|b| *b == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    let first = lines.next().unwrap_or_default().to_vec();
    let headers = lines
        .filter(|l| !l.is_empty())
        .map(|l| {
            // A line with no colon gives no name.
            let at = l.iter().position(|b| *b == b':').unwrap_or(0);
            let name = String::from_utf8_lossy(l.get(..at).unwrap_or_default())
                .trim()
                .to_ascii_lowercase();
            (name, l.to_vec())
        })
        .collect();
    Ok((Head { first, headers }, rest))
}

/// The most a line that gives a chunk's size, or a trailer after the last chunk, may be before `av` stops reading
/// the answer (the bytes still go on). Neither is ever near this; with no limit, a server that sent no line end
/// had `av` hold all it sent (23 December 2026).
const MAX_CHUNK_LINE: usize = 8 * 1024;

/// The most answers read from one answer's body. A stream that never ends must not grow the list without end.
const MOST_ANSWERS: usize = 10_000;

/// How an answer's body is framed, as far as reading it goes; the bytes go on as they came whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    Length(usize),
    Chunked,
    ToTheEnd,
}

impl Framing {
    /// How the body after `head` is framed, in the answer with `status` to a request by `method`.
    pub fn of(head: &Head, method: &str, status: u16) -> Framing {
        if head
            .one("transfer-encoding")
            .is_some_and(|t| t.to_ascii_lowercase().contains("chunked"))
        {
            Framing::Chunked
        } else if let Some(n) = head.one("content-length").and_then(|n| n.parse().ok()) {
            Framing::Length(n)
        } else if method == "HEAD" || status == 204 || status == 304 || (100..200).contains(&status)
        {
            Framing::Length(0)
        } else {
            Framing::ToTheEnd
        }
    }
}

/// Reads an answer's body as it passes: undoes chunking for reading, and finds the answers to calls in it, from one
/// JSON message or batch, or from a stream of events.
pub struct Reading {
    framing: Framing,
    events: bool,
    /// Chunking, undone: what is left of the chunk being read, and the line being read between chunks.
    chunk_left: usize,
    chunk_line: Vec<u8>,
    chunk_state: ChunkState,
    /// Of the body read so far: the JSON, or the event stream's line and event in hand.
    json: Vec<u8>,
    line: Vec<u8>,
    /// The line being read is longer than `av` reads, and the rest of it is passed over.
    line_too_long: bool,
    event: Vec<u8>,
    seen: usize,
    done: bool,
    too_long: bool,
    /// The event being read has more data than `av` reads: the rest of it is passed over.
    event_too_long: bool,
    /// An event was passed over for that reason, or because `MOST_ANSWERS` were read, so an answer may have gone by
    /// unread.
    unread: bool,
    pub answers: Vec<(String, Answer)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChunkState {
    Size,
    Data,
    DataEnd,
    Trailer,
}

impl Reading {
    pub fn new(framing: Framing, events: bool) -> Reading {
        Reading {
            framing,
            events,
            chunk_left: 0,
            chunk_line: Vec::new(),
            chunk_state: ChunkState::Size,
            json: Vec::new(),
            line: Vec::new(),
            line_too_long: false,
            event: Vec::new(),
            seen: 0,
            done: matches!(framing, Framing::Length(0)),
            too_long: false,
            event_too_long: false,
            unread: false,
            answers: Vec::new(),
        }
    }

    /// Whether some of the body went on without `av` reading it, so an answer may be in what it did not read.
    pub fn not_read_whole(&self) -> bool {
        self.too_long || self.unread
    }

    /// Whether the body has ended by its own framing.
    pub fn done(&self) -> bool {
        self.done
    }

    /// Takes in the next bytes of the body, as they came.
    pub fn take(&mut self, bytes: &[u8]) {
        match self.framing {
            Framing::Length(length) => {
                let room = length.saturating_sub(self.seen);
                let used = bytes.get(..room).unwrap_or(bytes);
                self.seen += used.len();
                self.body(used);
                if self.seen >= length {
                    self.done = true;
                }
            }
            Framing::ToTheEnd => self.body(bytes),
            Framing::Chunked => self.dechunk(bytes),
        }
    }

    fn dechunk(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() && !self.done {
            match self.chunk_state {
                ChunkState::Size | ChunkState::Trailer => {
                    let (piece, rest) = to_line_end(bytes);
                    if self.chunk_line.len() + piece.len() > MAX_CHUNK_LINE {
                        // Not chunking av can read: the bytes still go on, and nothing more is read of them.
                        self.chunk_line = Vec::new();
                        self.framing = Framing::ToTheEnd;
                        self.too_long = true;
                        return;
                    }
                    self.chunk_line.extend_from_slice(piece);
                    let Some(rest) = rest else { return };
                    bytes = rest;
                    let line = std::mem::take(&mut self.chunk_line);
                    let line = line.strip_suffix(b"\r").unwrap_or(&line);
                    if self.chunk_state == ChunkState::Trailer {
                        if line.is_empty() {
                            self.done = true;
                        }
                        continue;
                    }
                    let size = String::from_utf8_lossy(line);
                    let size = size.split(';').next().unwrap_or_default().trim();
                    match usize::from_str_radix(size, 16) {
                        Ok(0) => self.chunk_state = ChunkState::Trailer,
                        Ok(n) => {
                            self.chunk_left = n;
                            self.chunk_state = ChunkState::Data;
                        }
                        // Not chunking av can read: the bytes still go on, and nothing more is read of them.
                        Err(_) => {
                            self.framing = Framing::ToTheEnd;
                            self.too_long = true;
                            return;
                        }
                    }
                }
                ChunkState::Data => {
                    let n = bytes.len().min(self.chunk_left);
                    let (data, rest) = bytes.split_at(n);
                    self.body(data);
                    self.chunk_left -= n;
                    bytes = rest;
                    if self.chunk_left == 0 {
                        self.chunk_state = ChunkState::DataEnd;
                    }
                }
                ChunkState::DataEnd => {
                    let (_, Some(rest)) = to_line_end(bytes) else {
                        return;
                    };
                    bytes = rest;
                    self.chunk_state = ChunkState::Size;
                }
            }
        }
    }

    /// The body's own bytes, chunking undone.
    fn body(&mut self, bytes: &[u8]) {
        if self.too_long {
            return;
        }
        if !self.events {
            if self.json.len() + bytes.len() > passthrough::MAX_LINE {
                self.too_long = true;
                self.json.clear();
            } else {
                self.json.extend_from_slice(bytes);
            }
            return;
        }
        for &b in bytes {
            if b != b'\n' {
                if self.line.len() < passthrough::MAX_LINE {
                    self.line.push(b);
                } else {
                    self.line_too_long = true;
                }
                continue;
            }
            let line = std::mem::take(&mut self.line);
            let cut = std::mem::take(&mut self.line_too_long);
            let line = line.strip_suffix(b"\r").unwrap_or(&line);
            if line.is_empty() {
                // An event ends at a blank line: its data is one message.
                let event = std::mem::take(&mut self.event);
                if std::mem::take(&mut self.event_too_long) {
                    self.unread = true;
                } else if self.answers.len() < MOST_ANSWERS {
                    self.answers.extend(passthrough::answers_in(&event));
                } else {
                    self.unread = true;
                }
            } else if let Some(data) = line.strip_prefix(b"data:") {
                // One event's data is one message, and no message `av` reads is longer than a line may be: an
                // event of many lines was held whole however long it grew.
                if cut
                    || self.event_too_long
                    || self.event.len() + data.len() > passthrough::MAX_LINE
                {
                    self.event_too_long = true;
                    self.event = Vec::new();
                    continue;
                }
                if !self.event.is_empty() {
                    self.event.push(b'\n');
                }
                self.event
                    .extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
            }
        }
    }

    /// The body has ended: reads a JSON body whole.
    pub fn end(&mut self) {
        if self.events || self.too_long {
            return;
        }
        self.answers.extend(passthrough::answers_in(&self.json));
    }
}

/// The bytes before the first line end, and those after it if there is one.
fn to_line_end(bytes: &[u8]) -> (&[u8], Option<&[u8]>) {
    let mut parts = bytes.splitn(2, |b| *b == b'\n');
    (parts.next().unwrap_or_default(), parts.next())
}

#[cfg(test)]
#[path = "http_messages_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "http_messages_limits_tests.rs"]
mod limits_tests;
