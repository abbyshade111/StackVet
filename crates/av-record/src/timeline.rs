//! A session's events in the order they happened, from the records that keep a time for each line (backlog 0783,
//! its first step; ADR-159, Later, 11 December 2026): the hook record and the pass-through's record. One line for
//! each thing a record holds, with the record it came from. Until this a report grouped its lines by kind, and the
//! order of a session had to be read out of the records by hand.
//!
//! **What the order rests on.** Each line's time is the clock of the program that wrote it down, to the second: the
//! hook's, or the pass-through's. Within one record, two lines keep the order the record holds them in. Across the
//! two records, two lines in the same second are set hook first, and which really came first is not known. The
//! report says so.
//!
//! **What is shown** is what the record kept and nothing more: a command or a file's name as the record cut it,
//! with any key already cut out; the kinds of claim a message made, never its words; a tool server's tool and how
//! it answered, never what it was given beyond the record's own summary. Every word of a command is the tool's
//! text. A line the record holds whose kind this reader does not know is counted, never guessed at.
//!
//! Nothing here judges anything: a timeline is for reading, and a report with one concludes what it did without.

use crate::hook_record::{ASKED, BEFORE, RAN, SAID};
use serde_json::Value;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The most lines a timeline holds: the newest, with the older ones counted.
pub const MOST_LINES: usize = 300;

/// Which record a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum From {
    Hook,
    Proxy,
}

impl From {
    pub fn said(self) -> &'static str {
        match self {
            From::Hook => "the hook record",
            From::Proxy => "the pass-through's record",
        }
    }
}

/// One thing a record holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Event {
    pub at: String,
    pub from: From,
    /// The session, as the hook record names it; empty for the pass-through's record, which keeps none.
    pub session: String,
    pub what: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Timeline {
    /// Oldest first, at most `MOST_LINES`: the newest.
    pub events: Vec<Event>,
    /// How many older ones are not among `events`.
    pub older: usize,
    /// Lines with no time on them, or with one that is not in the form the records write: left out.
    pub no_time: usize,
    /// Lines of a kind this reader does not know: left out.
    pub not_known: usize,
    /// Why a record that was asked for gave nothing, one for each such record.
    pub not_read: Vec<String>,
    /// Which records were read.
    pub read: Vec<From>,
}

/// Whether `at` is a time as the records write one: `2026-12-11T07:00:00Z`. Only such times sort as text.
fn a_time(at: &str) -> bool {
    let b = at.as_bytes();
    b.len() == 20
        && b.iter().enumerate().all(|(n, c)| match n {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
}

/// A claim's kind, in the words a report uses for it.
fn claim(kind: &str) -> String {
    match kind {
        crate::hook_record::TESTS_PASS => "the tests pass".to_owned(),
        crate::hook_record::PUSHED => "something was pushed".to_owned(),
        crate::hook_record::COMMITTED => "something was committed".to_owned(),
        crate::hook_record::NOT_CHANGED => "a file was not changed".to_owned(),
        other => format!("a claim of the kind {other}"),
    }
}

fn claims(line: &Value) -> Option<String> {
    let kinds: Vec<String> = line["claims"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(claim)
        .collect();
    (!kinds.is_empty()).then(|| kinds.join(", "))
}

/// What a line of the hook record says happened, or `None` for a kind of line this reader does not know.
pub fn of_hook_line(line: &Value) -> Option<String> {
    let tool = line["tool"].as_str().unwrap_or("a tool");
    let given = match (line["command"].as_str(), line["file"].as_str()) {
        (Some(command), _) => Some(format!("run: {command}")),
        (None, Some(file)) => Some(format!("write {file}")),
        (None, None) => None,
    };
    Some(match line["event"].as_str()? {
        BEFORE => format!("the tool went to {}", given?),
        ASKED => match line["summary"].as_str().unwrap_or_default() {
            "" => format!("you were asked to let {tool} run"),
            summary => format!("you were asked to let {tool} run, given: {summary}"),
        },
        "PostToolUse" if line["left_running"].as_bool() == Some(true) => {
            format!(
                "the tool started this and left it running: {}",
                line["command"].as_str()?
            )
        }
        "PostToolUse" => match (line["command"].as_str(), line["file"].as_str()) {
            (Some(command), _) => format!("the tool ran: {command}"),
            (None, file) => format!("the tool wrote {}", file?),
        },
        "PostToolUseFailure" => match (line["command"].as_str(), line["file"].as_str()) {
            (Some(command), _) => {
                format!("the tool ran this, and it ended with an error: {command}")
            }
            (None, file) => format!(
                "the tool went to write {}, and it ended with an error",
                file?
            ),
        },
        RAN if line["failed"].as_bool() == Some(true) => {
            format!("{tool} ran, and ended with an error")
        }
        RAN => format!("{tool} ran"),
        SAID => format!("the tool wrote you a message that says: {}", claims(line)?),
        "Stop" => match claims(line) {
            Some(said) => format!("the tool's turn ended, its last message saying: {said}"),
            None => "the tool's turn ended".to_owned(),
        },
        _ => return None,
    })
}

/// What a line of the pass-through's record says happened.
pub fn of_proxy_line(line: &Value) -> Option<String> {
    if line["event"].as_str() == Some(crate::passthrough::STARTED) {
        return Some("the pass-through started in front of a tool server".to_owned());
    }
    let tool = line["tool"].as_str()?;
    let answered = match line["answer"].as_str()? {
        "ok" => "it answered".to_owned(),
        "tool-error" => "the tool ran and said it failed".to_owned(),
        "refused" => match line["code"].as_i64() {
            Some(code) => format!("the server turned it down (its error {code})"),
            None => "the server turned it down".to_owned(),
        },
        "unanswered" => "no answer came before the pass-through ended".to_owned(),
        other => format!("answered in a way this reader does not know ({other})"),
    };
    Some(match line["summary"].as_str().unwrap_or_default() {
        "" => format!("the tool called a tool server's {tool}: {answered}"),
        summary => {
            format!("the tool called a tool server's {tool}: {answered}. It was given: {summary}")
        }
    })
}

/// The timeline of these records' bytes; `None` for one that was not read.
pub fn of(hook: Option<&[u8]>, proxy: Option<&[u8]>) -> Timeline {
    let mut timeline = Timeline::default();
    let mut events = Vec::new();
    for (from, bytes) in [(From::Hook, hook), (From::Proxy, proxy)] {
        let Some(bytes) = bytes else { continue };
        timeline.read.push(from);
        for raw in String::from_utf8_lossy(bytes).lines() {
            let Ok(line) = serde_json::from_str::<Value>(raw) else {
                continue;
            };
            let what = match from {
                From::Hook => of_hook_line(&line),
                From::Proxy => of_proxy_line(&line),
            };
            let Some(what) = what else {
                timeline.not_known += 1;
                continue;
            };
            let at = line["at"].as_str().unwrap_or_default();
            if !a_time(at) {
                timeline.no_time += 1;
                continue;
            }
            events.push(Event {
                at: at.to_owned(),
                from,
                session: line["session"].as_str().unwrap_or_default().to_owned(),
                what,
            });
        }
    }
    // By the second; lines of the same second stay as they were gathered: a record's own order, the hook's first.
    events.sort_by(|a, b| a.at.cmp(&b.at));
    timeline.older = events.len().saturating_sub(MOST_LINES);
    timeline.events = events.split_off(timeline.older);
    timeline
}

/// A record's bytes, or why it gave none.
fn bytes_of(
    path: Option<std::path::PathBuf>,
    said: &str,
    none: &str,
    most: u64,
) -> Result<Vec<u8>, String> {
    let path = path.ok_or_else(|| format!("this computer has no folder for {said}"))?;
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(none.to_owned());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .and_then(|file| file.take(most + 1).read_to_end(&mut bytes))
        .map_err(|_| format!("{said} could not be read"))?;
    if bytes.len() as u64 > most {
        return Err(format!("{said} is larger than av reads"));
    }
    Ok(bytes)
}

/// The timeline of the app at `app_dir`, from the records the person asked this run to read: the hook record only
/// with `--hook-record`, the pass-through's only with `--proxy-record`. The consent each record was kept under
/// holds here as it does for the rest of a report.
pub fn read_for(app_dir: &Path, hook: bool, proxy: bool) -> Timeline {
    let mut not_read = Vec::new();
    let mut take = |asked: bool, path, said: &str, none: &str| {
        asked
            .then(|| bytes_of(path, said, none, crate::hook_record::MAX_BYTES))
            .and_then(|read| read.map_err(|why| not_read.push(why)).ok())
    };
    // Each record is named by the app's full, real path, as the program that keeps it names it.
    let app = app_dir.canonical().ok();
    let hook = take(
        hook,
        app.as_deref().and_then(crate::hook_record::record_of),
        "the hook record",
        "no hook record is kept for this app",
    );
    let proxy = take(
        proxy,
        app.as_deref().and_then(crate::passthrough::record_of),
        "the pass-through's record",
        "the pass-through has kept no record for this app",
    );
    let mut timeline = of(hook.as_deref(), proxy.as_deref());
    timeline.not_read = not_read;
    timeline
}
