//! `av proxy` (ADR-159, decision 10; backlog 0716, part 1): the pass-through. It starts the tool server it is given,
//! relays every line the agent sends it and every line it answers, unchanged, and writes down each call to a tool
//! and how it was answered (`av_record::passthrough`).
//!
//! Three things it holds to:
//!
//! - **It changes nothing it relays.** Every byte goes on as it came, whether or not `av` could read it: a line that
//!   is not a message, or is too long to read, is relayed and not recorded.
//! - **It never stops the agent's work.** A record that cannot be written is said on standard error, counted, and
//!   the relaying goes on.
//! - **It opens no connection.** It starts one program, the server named on its command line, and talks to it over
//!   that program's standard input and output. This is the one place `av` starts a program.

use av_record::passthrough::{self, Answer, Call};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

/// The calls asked and not yet answered, and where to write them down. Shared with the pass-through over HTTP
/// (`proxy_http`), which writes its lines the same way.
pub(crate) struct Record {
    pub(crate) path: Option<PathBuf>,
    /// By the message's id: the call, and its number in this run.
    waiting: HashMap<String, (u64, Call)>,
    /// How many calls this run has written down as asked.
    asked: u64,
    /// Lines that could not be written, said once and counted.
    pub(crate) unwritten: usize,
    /// The calls, by number, with a line that could not be written: a call has two, one when it is asked and one
    /// when it is answered, and is one call all the same.
    short: std::collections::BTreeSet<u64>,
    /// When this run of the pass-through began, until the line that says so is written: before the first call's
    /// line, so a run in which no tool was called writes nothing.
    started: Option<String>,
}

impl Record {
    /// A record to write at `path`, for a run of the pass-through that starts now.
    pub(crate) fn new(path: Option<PathBuf>) -> Record {
        Record {
            path,
            waiting: HashMap::new(),
            asked: 0,
            unwritten: 0,
            short: Default::default(),
            started: Some(now()),
        }
    }

    /// Writes that `call` was asked, before it is passed on, and gives its number in this run: the line written
    /// when its answer comes carries the same one. So a call being carried out when `av proxy` is stopped is in the
    /// record all the same.
    pub(crate) fn asked(&mut self, call: &Call, http: bool) -> u64 {
        self.asked += 1;
        let mut line = passthrough::asked_line(&now(), self.asked, call);
        if http {
            line[passthrough::VIA] = serde_json::json!(passthrough::HTTP);
        }
        self.write_line(line);
        self.asked
    }

    /// Writes down that the agent asked `call`, and keeps it until the message with `id` is answered.
    fn ask(&mut self, id: String, call: Call) {
        let number = self.asked(&call, false);
        // Never more kept than `MOST_WAITING`: a server that answers nothing must not grow this without end.
        if self.waiting.len() < passthrough::MOST_WAITING {
            self.waiting.insert(id, (number, call));
        }
    }

    fn write(&mut self, number: u64, call: &Call, answer: Option<Answer>) {
        self.write_line(passthrough::numbered(
            passthrough::line_of(&now(), call, answer),
            number,
        ));
    }

    /// Writes down that a line of `bytes` bytes went on unread, from the `agent` or the `server`.
    fn unread(&mut self, from: &str, bytes: usize) {
        self.write_line(passthrough::unread_line(&now(), from, bytes));
    }

    /// Writes `line`, after the line that says this run began when it is the run's first.
    pub(crate) fn write_line(&mut self, line: serde_json::Value) {
        let number = line[passthrough::CALL].as_u64();
        let Some(path) = &self.path else {
            self.unwritten += 1;
            self.short.extend(number);
            return;
        };
        let start = match self.started.take() {
            Some(at) => passthrough::append(path, passthrough::started_line(&at)),
            None => Ok(()),
        };
        if let Err(why) = start.and_then(|()| passthrough::append(path, line)) {
            if self.unwritten == 0 {
                eprintln!(
                    "av proxy: a call could not be written down ({}); relaying goes on, and the record is short \
                     from here.",
                    sv_report::one_line(&why.to_string())
                );
            }
            self.unwritten += 1;
            self.short.extend(number);
        }
    }

    /// How many calls have a line that could not be written, in words, or `None` when every line was written.
    pub(crate) fn not_written(&self) -> Option<String> {
        (self.unwritten > 0).then(|| match (self.short.len(), self.unwritten) {
            (0, 1) => "1 line was".to_owned(),
            (0, n) => format!("{n} lines were"),
            (1, _) => "1 call was".to_owned(),
            (n, _) => format!("{n} calls were"),
        })
    }
}

pub(crate) fn now() -> String {
    av_record::plain::utc_time(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )
}

/// A line as `relay` hands it on: whole, without its line end, or only how long it was, when it is longer than
/// `av` reads.
pub(crate) enum Line<'a> {
    Whole(&'a [u8]),
    TooLong(usize),
}

/// Reads `from` a line at a time and writes each to `to` as it came, handing each to `seen` first. Ends when `from`
/// ends or `to` is closed. A line longer than `passthrough::MAX_LINE` is passed on as it arrives and never held
/// whole: before 23 December 2026 a line with no end was held until memory ran out.
pub(crate) fn relay(from: impl std::io::Read, mut to: impl Write, mut seen: impl FnMut(Line<'_>)) {
    let mut from = BufReader::new(from);
    let mut line: Vec<u8> = Vec::new();
    // How much of a line too long to read has been passed on already; 0 while the line may still be read.
    let mut passed = 0usize;
    loop {
        let (used, ended) = {
            let part = match from.fill_buf() {
                Ok(part) if !part.is_empty() => part,
                // The end, or a read that failed: what is held of a last line with no line end still goes on.
                _ => break,
            };
            let end = part.iter().position(|b| *b == b'\n');
            let part = &part[..end.map_or(part.len(), |at| at + 1)];
            if passed == 0 && line.len() + part.len() <= passthrough::MAX_LINE + 1 {
                line.extend_from_slice(part);
            } else {
                let held = std::mem::take(&mut line);
                if to
                    .write_all(&held)
                    .and_then(|()| to.write_all(part))
                    .and_then(|()| to.flush())
                    .is_err()
                {
                    return;
                }
                passed += held.len() + part.len();
            }
            (part.len(), end.is_some())
        };
        from.consume(used);
        if !ended {
            continue;
        }
        if passed > 0 {
            seen(Line::TooLong(passed));
            passed = 0;
            continue;
        }
        seen(Line::Whole(line.strip_suffix(b"\n").unwrap_or(&line)));
        if to.write_all(&line).and_then(|()| to.flush()).is_err() {
            return;
        }
        line.clear();
    }
    if passed > 0 {
        seen(Line::TooLong(passed));
    } else if !line.is_empty() {
        seen(Line::Whole(&line));
        let _ = to.write_all(&line).and_then(|()| to.flush());
    }
}

/// Runs `server` with its arguments, relays between this program's standard input and output and the server's, and
/// writes the record for the app at `app`. Gives the server's exit code, or why it could not be started.
pub fn run(app: &Path, server: &[String]) -> Result<u8, String> {
    let (program, arguments) = server
        .split_first()
        .ok_or("av proxy needs the tool server's command after `--`")?;
    let rules = sv_check::secrets::SecretRules::shared()
        .map_err(|why| format!("the rules for cutting keys could not be loaded: {why}"))?;
    let path = passthrough::record_of(app);
    if path.is_none() {
        eprintln!(
            "av proxy: this computer has no folder for av's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set), so \
             nothing is written down; relaying goes on."
        );
    }
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|why| format!("{program} could not be started: {why}"))?;
    let (Some(to_server), Some(from_server)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(format!("{program} was started without a way to talk to it"));
    };
    let record = Arc::new(Mutex::new(Record::new(path)));

    // The agent's lines, to the server: a call to a tool is kept until its answer comes.
    let asked = Arc::clone(&record);
    let agent = std::thread::spawn(move || {
        relay(std::io::stdin().lock(), to_server, |line| {
            let Ok(mut record) = asked.lock() else {
                return;
            };
            match line {
                // Written down as asked before the line goes on to the server.
                Line::Whole(line) => {
                    for (id, call) in passthrough::calls_in(line, rules) {
                        record.ask(id, call);
                    }
                }
                Line::TooLong(bytes) => record.unread("agent", bytes),
            }
        });
        // The agent closed its side: dropping `to_server` here tells the server so.
    });

    // The server's lines, to the agent: an answer is written down with the call it answers.
    let answered = Arc::clone(&record);
    relay(from_server, std::io::stdout().lock(), |line| {
        let Ok(mut record) = answered.lock() else {
            return;
        };
        match line {
            Line::Whole(line) => {
                for (id, answer) in passthrough::answers_in(line) {
                    if let Some((number, call)) = record.waiting.remove(&id) {
                        record.write(number, &call, Some(answer));
                    }
                }
            }
            Line::TooLong(bytes) => record.unread("server", bytes),
        }
    });

    let status = child
        .wait()
        .map_err(|why| format!("waiting for {program}: {why}"))?;
    // The server has ended, so nothing more will be answered; the agent's side may still be open, and is left.
    drop(agent);
    if let Ok(mut record) = record.lock() {
        let mut unanswered: Vec<(u64, Call)> =
            record.waiting.drain().map(|(_, kept)| kept).collect();
        unanswered.sort_by_key(|(number, _)| *number);
        for (number, call) in &unanswered {
            record.write(*number, call, None);
        }
        if let Some(what) = record.not_written() {
            eprintln!("av proxy: {what} not written down.");
        }
    }
    Ok(status
        .code()
        .and_then(|c| u8::try_from(c).ok())
        .unwrap_or(1))
}

#[cfg(test)]
#[path = "proxy_relay_tests.rs"]
mod relay_tests;
