//! The pass-through's record (ADR-159, decision 10; backlog 0716, part 1): one line for each call an agent made to a
//! tool through `av proxy`, and how it was answered. This module reads the lines that pass and makes the record's
//! lines; `av`'s `proxy` does the relaying and starts the server.
//!
//! What a line holds: the time by `av`'s clock; the tool's name; how the call was answered (`ok`, `tool-error`,
//! `refused` with the server's error number, or `unanswered`); a SHA-256 of the arguments and their size; and a
//! summary of the arguments, cut short and with any key cut as the secrets scan cuts one (the owner's choice, 21
//! November 2026: "redacted summary too"). Never an answer's text, and never the arguments whole.
//!
//! The record is kept where the hook record is, outside the app's folder, one file per app named by a hash of its
//! path, readable only by the person, and chained the same way: a tool clearing the app's folder does not take it.

// Every line this file reads was written by something else, so nothing is taken by its position, where a place that is
// not there stops the whole run (backlog 0883).
#![cfg_attr(not(test), deny(clippy::indexing_slicing, clippy::string_slice))]

use crate::proxy_line::{Answered, Event, HTTP, ProxyLine};
use anyhow::Context as _;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The most of a call's arguments a line keeps, in characters.
pub const SUMMARY_CHARS: usize = 200;

/// The most of a tool's name a line keeps.
pub const NAME_CHARS: usize = 80;

/// A line longer than this is relayed and not read: no message of a call's size should be, and reading one is not
/// worth holding it twice.
pub const MAX_LINE: usize = 4 * 1024 * 1024;

/// Where the records are kept: beside the hook records, in `proxy-records`.
pub fn folder() -> Option<PathBuf> {
    crate::hook_record::folder().and_then(|hooks| Some(hooks.parent()?.join("proxy-records")))
}

/// The record of the app at `app` (a full path): one file per app, named by a hash of its path.
pub fn record_of(app: &Path) -> Option<PathBuf> {
    let key = crate::plain::sha256(app.display().to_string().as_bytes());
    let name = key.get(..16)?;
    folder().map(|f| f.join(format!("{name}.jsonl")))
}

/// One call to a tool, as it was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub tool: String,
    pub args_sha256: String,
    pub args_bytes: usize,
    pub summary: String,
}

/// How a call was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The tool ran and gave a result.
    Ok,
    /// The tool ran and said it failed (`isError`).
    ToolError,
    /// The server answered with an error rather than a result: the call was not carried out. `code` is the
    /// server's own number for why.
    Refused { code: i64 },
    /// Over HTTP (backlog 0781): the server's address answered with an HTTP status that is not a success, such as
    /// 401 or 403, before the protocol answered at all. The call was not carried out there.
    RefusedHttp { status: u16 },
    /// Over HTTP (backlog 0812): the server answered with an HTTP status that is not a success, and the body of that
    /// answer is the protocol's own error answering the call. The protocol did answer, so this is a call turned down,
    /// as `Refused` is, with the status it came with kept beside the server's own number.
    RefusedWithStatus { code: i64, status: u16 },
    /// Over HTTP: the server took the call and said its answer would come some other way, as the protocol's oldest
    /// form of HTTP does (`202 Accepted`, the answer on a stream of its own), or answered in a form `av proxy` does
    /// not read. The pass-through relays that answer and does not match it to the call (the owner's word, 11
    /// December 2026): never "unanswered", since it may well have been answered.
    Elsewhere,
}

impl Answer {
    /// The word a line keeps for it.
    pub fn kept(self) -> Answered {
        match self {
            Answer::Ok => Answered::Ok,
            Answer::ToolError => Answered::ToolError,
            Answer::Refused { .. } | Answer::RefusedWithStatus { .. } => Answered::Refused,
            Answer::RefusedHttp { .. } => Answered::RefusedHttp,
            Answer::Elsewhere => Answered::Elsewhere,
        }
    }
}

/// A message's id, as a key: a call and its answer carry the same one.
fn id_of(message: &Value) -> Option<String> {
    match message.get("id")? {
        id @ (Value::String(_) | Value::Number(_)) => Some(id.to_string()),
        // `null`, and anything that is not a text or a number, is no id.
        _ => None,
    }
}

fn parsed(line: &[u8]) -> Option<Value> {
    if line.len() > MAX_LINE {
        return None;
    }
    serde_json::from_slice(line).ok()
}

/// The call a line from the agent makes, with its id, when the line is a call to a tool (`tools/call`): `None` for
/// any other message, and for a line that is not one message.
pub fn call_in(line: &[u8], rules: &sv_check::secrets::SecretRules) -> Option<(String, Call)> {
    call_of(&parsed(line)?, rules)
}

/// The calls to tools in a line, or in a request's body, each with its id: one message, or several sent together
/// as a list, which the protocol allowed for a time. A list was read as no message before 23 December 2026, so a
/// call sent in one was passed on and never written down.
pub fn calls_in(line: &[u8], rules: &sv_check::secrets::SecretRules) -> Vec<(String, Call)> {
    match parsed(line) {
        Some(Value::Array(all)) => all.iter().filter_map(|m| call_of(m, rules)).collect(),
        Some(one) => call_of(&one, rules).into_iter().collect(),
        None => Vec::new(),
    }
}

/// The answers in a line, or in an answer's body: one message, or a list of them.
pub fn answers_in(line: &[u8]) -> Vec<(String, Answer)> {
    match parsed(line) {
        Some(Value::Array(all)) => all.iter().filter_map(answer_of).collect(),
        Some(one) => answer_of(&one).into_iter().collect(),
        None => Vec::new(),
    }
}

fn call_of(message: &Value, rules: &sv_check::secrets::SecretRules) -> Option<(String, Call)> {
    if message.get("method")?.as_str()? != "tools/call" {
        return None;
    }
    let id = id_of(message)?;
    let params = message.get("params")?;
    let tool = params.get("name")?.as_str()?;
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let text = if arguments.is_null() {
        String::new()
    } else {
        arguments.to_string()
    };
    let (redacted, _) = sv_check::secrets::redact_text(rules, &text);
    let one_line: String = redacted
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    Some((
        id,
        Call {
            tool: sv_check::text::cut_with_count(&one_line_of(tool), NAME_CHARS),
            args_sha256: crate::plain::sha256(text.as_bytes()),
            args_bytes: text.len(),
            summary: sv_check::text::cut_with_count(one_line.trim(), SUMMARY_CHARS),
        },
    ))
}

fn one_line_of(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The answer a line from the server gives, with the id of the call it answers: `None` for a line that answers
/// nothing.
pub fn answer_in(line: &[u8]) -> Option<(String, Answer)> {
    answer_of(&parsed(line)?)
}

fn answer_of(message: &Value) -> Option<(String, Answer)> {
    if message.get("method").is_some() {
        // A request or a notice of the server's own, not an answer.
        return None;
    }
    let id = id_of(message)?;
    if let Some(error) = message.get("error") {
        let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
        return Some((id, Answer::Refused { code }));
    }
    let result = message.get("result")?;
    let failed = result.get("isError").and_then(Value::as_bool) == Some(true);
    Some((
        id,
        if failed {
            Answer::ToolError
        } else {
            Answer::Ok
        },
    ))
}

/// A line about `call`, at `at`: what every such line holds.
fn about(at: &str, call: &Call) -> ProxyLine {
    ProxyLine {
        at: Some(at.to_owned()),
        tool: Some(call.tool.clone()),
        args_sha256: Some(call.args_sha256.clone()),
        args_bytes: u64::try_from(call.args_bytes).ok(),
        summary: Some(call.summary.clone()),
        ..ProxyLine::default()
    }
}

/// The record's line for `call`, at `at`: answered as `answer`, or never answered before the pass-through ended.
pub fn line_of(at: &str, call: &Call, answer: Option<Answer>) -> ProxyLine {
    let (code, status) = match answer {
        Some(Answer::Refused { code }) => (Some(code), None),
        Some(Answer::RefusedHttp { status }) => (None, Some(status.into())),
        Some(Answer::RefusedWithStatus { code, status }) => (Some(code), Some(status.into())),
        Some(Answer::Ok | Answer::ToolError | Answer::Elsewhere) | None => (None, None),
    };
    ProxyLine {
        answer: Some(answer.map_or(Answered::Unanswered, Answer::kept)),
        code,
        status,
        ..about(at, call)
    }
}

/// `line`, of a call `av proxy --to` passed on over HTTP (backlog 0781): marked as kept that way, so a report can say
/// so.
pub fn over_http(line: ProxyLine) -> ProxyLine {
    ProxyLine {
        via: Some(HTTP.to_owned()),
        ..line
    }
}

/// The record's line for a call passed on over HTTP: as `line_of`'s, and marked.
pub fn http_line_of(at: &str, call: &Call, answer: Option<Answer>) -> ProxyLine {
    over_http(line_of(at, call, answer))
}

/// The line that says `av proxy` started, at `at` (backlog 0721, part 1): what follows it, up to the next such line,
/// is one run of the pass-through, which is one session of the agent with the tool server. Without it, a report could
/// not tell one session's calls from another's.
pub fn started_line(at: &str) -> ProxyLine {
    ProxyLine {
        at: Some(at.to_owned()),
        event: Some(Event::Started),
        ..ProxyLine::default()
    }
}

/// The line that says a call was asked, written before the call is passed on (23 December 2026). A call was written
/// down only once its answer came, so one being carried out when `av proxy` was stopped, or the computer was, left
/// no line at all. `number` counts the calls of this run of `av proxy`; the line written when the answer comes
/// carries the same one (`numbered`), so a reader can tell a call that was answered from one that was not. A reader
/// from before takes no notice of this line: it has no `answer`.
pub fn asked_line(at: &str, number: u64, call: &Call) -> ProxyLine {
    ProxyLine {
        event: Some(Event::Asked),
        ..numbered(about(at, call), number)
    }
}

/// `line`, a call's line with how it was answered, carrying the number its `asked_line` has.
pub fn numbered(line: ProxyLine, number: u64) -> ProxyLine {
    ProxyLine {
        call: Some(number),
        ..line
    }
}

/// The line that says a line of `bytes` bytes was passed on unread, because it is longer than `MAX_LINE`: `from` is
/// `agent` or `server`. A call or an answer in such a line is not in the record, and before 23 December 2026 nothing
/// said so.
pub fn unread_line(at: &str, from: &str, bytes: usize) -> ProxyLine {
    ProxyLine {
        at: Some(at.to_owned()),
        event: Some(Event::Unread),
        from: Some(from.to_owned()),
        bytes: u64::try_from(bytes).ok(),
        ..ProxyLine::default()
    }
}

/// Which calls of a record's `text` have a line that says how they were answered, each by its run (counted from the
/// record's start lines) and its number in that run: read before the lines are, so an `asked_line` can be told from
/// its place as answered later or not.
pub fn answered_in(text: &str) -> std::collections::HashSet<(usize, u64)> {
    let mut answered = std::collections::HashSet::new();
    let mut run = 0;
    for line in text.lines().filter_map(ProxyLine::parse) {
        if line.event == Some(Event::Started) {
            run += 1;
        } else if line.answer.is_some()
            && let Some(number) = line.call
        {
            answered.insert((run, number));
        }
    }
    answered
}

/// How a reader takes a line that says a call was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Not such a line.
    No,
    /// A later line says how the call was answered, and that line is the call's: this one is passed over.
    Answered,
    /// No line says how it was answered. The line was given `Answered::InFlight`, and is the call's line.
    InFlight,
}

/// Takes `line`, of run `run`, as a reader should when it says a call was asked.
pub fn asked(
    line: &mut ProxyLine,
    run: usize,
    answered: &std::collections::HashSet<(usize, u64)>,
) -> Asked {
    if line.event != Some(Event::Asked) {
        return Asked::No;
    }
    match line.call {
        Some(number) if answered.contains(&(run, number)) => Asked::Answered,
        _ => {
            line.answer = Some(Answered::InFlight);
            Asked::InFlight
        }
    }
}

/// The most calls `av proxy` keeps waiting for an answer at once. A call past it is still written down as asked and
/// passed on; its answer is not matched to it.
pub const MOST_WAITING: usize = 10_000;

/// Appends `line` to the record at `path`, chained to the line before it, as the hook record's lines are.
pub fn append(path: &Path, line: &ProxyLine) -> anyhow::Result<()> {
    crate::hook_record::append(path, line.written().context("the line as JSON")?)
}

#[cfg(test)]
#[path = "passthrough_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "passthrough_edges_tests.rs"]
mod edges_tests;
