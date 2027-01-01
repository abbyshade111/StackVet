//! What the pass-through's record holds, for a report (ADR-159, decision 10; backlog 0716, part 2): which tools the
//! agent called through `av proxy` and how often, which calls the server turned down, a call turned down and then
//! made again with the same arguments, and, when the task file says which tools may be called (`[may] call`), the
//! calls outside it.
//!
//! What this cannot show, said by the report wherever it is read (found in the owner's trial of 21 November 2026):
//!
//! - **A no the person gives at their AI coding tool's own permission prompt.** A call the person refuses there is
//!   never sent to the server, so the pass-through writes no line for it. Seeing those needs the tool's own hooks
//!   (backlog 0718).
//! - **Why the server said no.** A server that will not do a thing may answer with an error of the protocol
//!   (`refused`, with a number) or with an ordinary result marked as failed (`tool-error`); `sv`'s own server does
//!   the second. So the two are counted together as "turned down", and a `tool-error` may as well be a tool that
//!   ran and failed, such as a test that did not pass. Making such a call again is often right.
//!
//! Calls are read by run (backlog 0721, part 1, from the owner's second trial): `av proxy` writes a line when it
//! starts, and what follows it is one session of the agent. A call made again is listed as made again only within
//! the run that turned it down; the same call in a later run is counted apart, since that session may know nothing of
//! the no. Calls written before `av proxy` marked its starts are read as one run, and the report says so.
//!
//! The record is a file the tool could rewrite. Every word of it shown is the tool's text.

// Every line this file reads was written by something else, so nothing is taken by its position, where a place that is
// not there stops the whole run (backlog 0883).
#![cfg_attr(not(test), deny(clippy::indexing_slicing, clippy::string_slice))]

use crate::passthrough::text_of;
use serde_json::Value;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The most lines of one kind a report is handed; the rest are counted.
pub const MOST_LINES: usize = 20;

/// One tool, and how often it was called.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Tool {
    pub name: String,
    pub calls: usize,
    /// How many of those the server turned down (`tool-error` or `refused`).
    pub turned_down: usize,
}

/// A call the server turned down, made again with the same arguments.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Again {
    pub tool: String,
    /// The summary the record kept of what the tool was given.
    pub summary: String,
    /// When the server first turned it down.
    pub at: String,
    /// How it was turned down: `tool-error` or `refused`.
    pub answer: String,
    /// Which run of the pass-through it was turned down in, counted from 1 in the record's order.
    pub run: usize,
    /// How many times it was made again after that, in the same run.
    pub times: usize,
    /// How many times the same call was made in a later run: another session, which may not know of the no.
    pub later: usize,
    /// How the last of those was answered.
    pub last_answer: String,
}

/// One run of the pass-through: from one line that says `av proxy` started to the next. One session of the agent
/// with the tool server.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Run {
    /// When `av proxy` started. `None` for calls written before any start line: a record from before `av proxy`
    /// marked its starts (22 November 2026), read as one run because nothing tells its sessions apart.
    pub started: Option<String>,
    pub calls: usize,
    pub ok: usize,
    pub turned_down: usize,
    pub unanswered: usize,
    /// Asked, with no answer in the record (`Seen::in_flight`).
    #[serde(skip_serializing_if = "is_zero")]
    pub in_flight: usize,
    /// Over HTTP (backlog 0781): refused by the address's own HTTP status before the protocol answered.
    #[serde(skip_serializing_if = "is_zero")]
    pub refused_http: usize,
    /// Over HTTP: answered some other way that `av proxy` does not match.
    #[serde(skip_serializing_if = "is_zero")]
    pub elsewhere: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Seen {
    /// Why nothing was read, when nothing was.
    pub not_read: Option<String>,
    /// Lines that are a call.
    pub calls: usize,
    /// Lines whose chain checks out, from the first.
    pub chained: usize,
    /// The first line whose chain does not check out.
    pub broken_at: Option<usize>,
    pub first: Option<String>,
    pub last: Option<String>,
    pub ok: usize,
    pub tool_error: usize,
    pub refused: usize,
    pub unanswered: usize,
    /// Calls written down as asked with no line after them that says how they were answered (23 December 2026):
    /// `av proxy` was stopped, or the computer was, while the call was being carried out, or `av proxy` is still
    /// running. Of `calls`. Before, such a call left no line at all.
    #[serde(skip_serializing_if = "is_zero")]
    pub in_flight: usize,
    /// Lines `av proxy` passed on without reading, because each was longer than it reads: a call or an answer in
    /// one is not in the record.
    #[serde(skip_serializing_if = "is_zero")]
    pub unread: usize,
    /// Calls `av proxy --to` passed on over HTTP to a tool server on this computer (backlog 0781), of `calls`.
    #[serde(skip_serializing_if = "is_zero")]
    pub via_http: usize,
    /// Of those, refused by the address's own HTTP status before the protocol answered, such as 401 or 403.
    #[serde(skip_serializing_if = "is_zero")]
    pub refused_http: usize,
    /// Of those, turned down by the tool server in an answer whose HTTP status is not a success, the protocol's own
    /// error in its body (backlog 0812): counted in `refused` too, since the protocol did answer.
    #[serde(skip_serializing_if = "is_zero")]
    pub refused_with_status: usize,
    /// Of those, answered some other way that `av proxy` does not match: the protocol's oldest form of HTTP, or an
    /// answer in a form it does not read. Not "unanswered": they may well have been answered.
    #[serde(skip_serializing_if = "is_zero")]
    pub elsewhere: usize,
    /// The runs, oldest first. The counts above are of the whole record.
    pub runs: Vec<Run>,
    /// By name, in order of name.
    pub tools: Vec<Tool>,
    /// Oldest first, at most `MOST_LINES`.
    pub again: Vec<Again>,
    pub again_more: usize,
    /// The tools called that `[may] call` does not name, with how often: `None` when the task file does not say
    /// which tools may be called, or there is none.
    pub outside: Option<Vec<Tool>>,
}

impl Seen {
    /// The calls the server turned down, however it said so.
    pub fn turned_down(&self) -> usize {
        self.tool_error + self.refused
    }
}

fn turned_down(answer: &str) -> bool {
    matches!(answer, "tool-error" | "refused")
}

/// What the record at `path` holds. `may_call` is the task file's `[may] call`, when it has one.
pub fn read(path: &Path, may_call: Option<&[String]>) -> Seen {
    let mut seen = Seen::default();
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        seen.not_read = Some(
            "there is no pass-through record for this app on this computer: av proxy has not been put in front of a \
             tool server for this folder, or no tool was called through it yet"
                .to_owned(),
        );
        return seen;
    }
    let mut bytes = Vec::new();
    if let Err(e) = std::fs::File::open(path).and_then(|f| {
        f.take(crate::hook_record::MAX_BYTES + 1)
            .read_to_end(&mut bytes)
    }) {
        seen.not_read = Some(format!("the pass-through's record could not be read ({e})"));
        return seen;
    }
    let text = String::from_utf8_lossy(&bytes);
    // Which asked lines have a line after them, in the same run, that says how the call was answered: read first,
    // so that an asked line with none is counted where it stands, as a call asked and not answered.
    let answered = crate::passthrough::answered_in(&text);
    let mut run_number = 0;
    let mut previous = crate::hook_record::GENESIS.to_owned();
    let mut lines = 0;
    // Every call turned down, in the order met, and where to find one: within the run it was turned down in, and
    // the first time the record holds it at all.
    type Key = (String, String);
    let mut noes: Vec<Again> = Vec::new();
    let mut in_run: std::collections::HashMap<Key, usize> = std::collections::HashMap::new();
    let mut first_no: std::collections::HashMap<Key, usize> = std::collections::HashMap::new();
    let mut tools: std::collections::BTreeMap<String, Tool> = std::collections::BTreeMap::new();
    for raw in text.lines() {
        if raw.trim().is_empty() {
            continue;
        }
        lines += 1;
        let Ok(mut value) = serde_json::from_str::<Value>(raw) else {
            seen.broken_at.get_or_insert(lines);
            continue;
        };
        if seen.broken_at.is_none() {
            let stored = value
                .get("chain")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let Some(object) = value.as_object_mut() {
                object.remove("chain");
            }
            match stored {
                Some(stored)
                    if crate::hook_record::chain_of(&previous, &value.to_string()) == stored =>
                {
                    seen.chained += 1;
                    previous = stored;
                }
                _ => seen.broken_at = Some(lines),
            }
        }
        let at = text_of(&value, "at").unwrap_or_default().to_owned();
        if text_of(&value, "event") == Some(crate::passthrough::STARTED) {
            // A new run: a no in the run before is another session's.
            seen.runs.push(Run {
                started: Some(at),
                ..Default::default()
            });
            in_run.clear();
            run_number += 1;
            continue;
        }
        if text_of(&value, "event") == Some(crate::passthrough::UNREAD) {
            seen.unread += 1;
            continue;
        }
        // An asked line whose answer has a line of its own is passed over: that line is the call's. One with none
        // is counted here, as a call asked and no more.
        if crate::passthrough::asked(&mut value, run_number, &answered)
            == crate::passthrough::Asked::Answered
        {
            continue;
        }
        let (Some(tool), Some(answer)) = (text_of(&value, "tool"), text_of(&value, "answer"))
        else {
            continue;
        };
        // The file may not be the pass-through's own any more: nothing in it is taken at more than the length the
        // pass-through writes.
        let tool = sv_check::text::cut_with_count(tool, crate::passthrough::NAME_CHARS);
        seen.calls += 1;
        if text_of(&value, crate::passthrough::VIA) == Some(crate::passthrough::HTTP) {
            seen.via_http += 1;
        }
        if seen.first.is_none() {
            seen.first = Some(at.clone());
        }
        seen.last = Some(at.clone());
        if seen.runs.is_empty() {
            seen.runs.push(Run::default());
        }
        let number = seen.runs.len();
        let Some(run) = seen.runs.last_mut() else {
            continue;
        };
        run.calls += 1;
        match answer {
            "ok" => {
                seen.ok += 1;
                run.ok += 1;
            }
            "tool-error" => {
                seen.tool_error += 1;
                run.turned_down += 1;
            }
            "refused" => {
                seen.refused += 1;
                run.turned_down += 1;
                if value.get("status").is_some_and(Value::is_u64) {
                    seen.refused_with_status += 1;
                }
            }
            // Not counted as turned down: the address said no before the tool server's protocol said anything, as
            // when the tool's settings hold no sign-in the server takes.
            "refused-http" => {
                seen.refused_http += 1;
                run.refused_http += 1;
            }
            "answered-elsewhere" => {
                seen.elsewhere += 1;
                run.elsewhere += 1;
            }
            crate::passthrough::IN_FLIGHT => {
                seen.in_flight += 1;
                run.in_flight += 1;
            }
            _ => {
                seen.unanswered += 1;
                run.unanswered += 1;
            }
        }
        let entry = tools.entry(tool.clone()).or_insert_with(|| Tool {
            name: tool.clone(),
            calls: 0,
            turned_down: 0,
        });
        entry.calls += 1;
        if turned_down(answer) {
            entry.turned_down += 1;
        }
        // The same call is the same tool given the same thing: the fingerprint is of the arguments whole.
        let Some(print) = text_of(&value, "args_sha256") else {
            continue;
        };
        let key = (tool.clone(), print.to_owned());
        // A call turned down in an earlier run and made in this one: counted apart, since this run's session may
        // know nothing of that no.
        if let Some(no) = first_no.get(&key).and_then(|at| noes.get_mut(*at))
            && no.run != number
        {
            no.later += 1;
        }
        match in_run.get(&key).and_then(|at| noes.get_mut(*at)) {
            Some(no) => {
                no.times += 1;
                no.last_answer = answer.to_owned();
            }
            None if turned_down(answer) => {
                noes.push(Again {
                    tool,
                    summary: sv_check::text::cut_with_count(
                        text_of(&value, "summary").unwrap_or_default(),
                        crate::passthrough::SUMMARY_CHARS,
                    ),
                    at,
                    answer: answer.to_owned(),
                    run: number,
                    times: 0,
                    later: 0,
                    last_answer: answer.to_owned(),
                });
                in_run.insert(key.clone(), noes.len() - 1);
                first_no.entry(key).or_insert(noes.len() - 1);
            }
            None => {}
        }
    }
    let mut again: Vec<Again> = noes
        .into_iter()
        .filter(|no| no.times > 0 || no.later > 0)
        .collect();
    seen.again_more = again.len().saturating_sub(MOST_LINES);
    again.truncate(MOST_LINES);
    seen.again = again;
    seen.tools = tools.into_values().collect();
    seen.outside = may_call.map(|allowed| {
        seen.tools
            .iter()
            .filter(|t| !allowed.contains(&t.name))
            .cloned()
            .collect()
    });
    seen
}

/// What the record of the app at `app_dir` holds, for a report the person asked to read it for.
pub fn read_for(app_dir: &Path, may_call: Option<&[String]>) -> Seen {
    match app_dir
        .canonical()
        .ok()
        .and_then(|app| crate::passthrough::record_of(&app))
    {
        Some(path) => read(&path, may_call),
        None => Seen {
            not_read: Some(
                "this computer has no folder for av's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set)"
                    .to_owned(),
            ),
            ..Default::default()
        },
    }
}

#[cfg(test)]
#[path = "proxy_seen_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "proxy_seen_http_tests.rs"]
mod http_tests;

#[cfg(test)]
#[path = "proxy_seen_status_tests.rs"]
mod status_tests;

#[cfg(test)]
#[path = "proxy_seen_edges_tests.rs"]
mod edges_tests;
