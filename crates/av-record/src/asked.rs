//! What the hook record shows of the permissions a person was asked for (backlog 0718; ADR-159, "As built", part 12;
//! ADR-122, Later, 22 November 2026): each time the AI coding tool asked, whether the tool it asked about then ran,
//! and, for one that did not, whether the same call was asked for again or ran later in the same session.
//!
//! **What a hook is told, and so what this can say** (read in Claude Code's hooks reference, and tried on the
//! owner's computer on 22 November 2026). No hook fires when a person refuses. One fires when Claude Code is about
//! to ask (`PermissionRequest`), and one after a tool ran (`PostToolUse`, `PostToolUseFailure`); a refused call gets
//! the first and neither of the others. So a refusal is never seen: what is seen is **asked, and did not run**. A
//! prompt closed without an answer, and a session that ended with the prompt open, look the same, and the report
//! says so every time. The trial showed the refusal; it did not show the other two.
//!
//! **Which asking a run answers** (backlog 0800; ADR-159, Later, 10 December 2026). A run answers the newest open
//! asking for the same tool with the same fingerprint of what it was given, in the same session, and no other.
//! Until that day a run with no such asking answered "the newest open one for that tool", for an input changed
//! between the asking and the run. But most runs are never asked about, so that rule let the first `ls` after a no
//! close the no, and the refusal dropped out of the report: seen in the owner's session of 10 December 2026, where
//! a `cat` closed the asking of a run the owner had stopped. An input changed after the asking now leaves its
//! asking listed, with the run next to it and `NotRun::other_next` set, and the report says both readings.
//!
//! **A run that answers only after another run of the same tool** (backlog 0805; ADR-159, Later, 11 December
//! 2026). Asked, then the same tool given something else ran, then the call asked about ran: that is a yes that
//! came late, or a no the tool went on from, after which the person allowed the tool for good and the call ran with
//! no new asking. The record cannot tell which. Such an asking still counts as answered, and how many there were is
//! said beside that count; nothing new is counted for or against the tool.
//!
//! **What "asked, and did not run" cannot rule out.** Besides a no, a closed prompt, and a session that ended: a
//! command allowed and then stopped partway by the person, after which no hook runs at all (backlog 0799), and an
//! input changed after the asking.
//!
//! The record is a file the tool could rewrite, and a hook the tool could take out. Every word of it shown is the
//! tool's text.

use crate::hook_line::{self, Event, HookLine};
use crate::hook_record::MAX_BYTES;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The most askings that did not run a report is handed; the rest are counted.
pub const MOST_LINES: usize = 20;

/// One asking that no run answered.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NotRun {
    pub at: String,
    pub tool: String,
    /// What the tool was to be given, as the record kept it: cut short, and with any key cut.
    pub summary: String,
    /// How many times the same call (the same tool, given the same thing) was asked for again later in the session.
    pub asked_again: usize,
    /// How many times the same call ran later in the session.
    pub ran_later: usize,
    /// The next thing the record holds for that session, in a few words: what the tool did after it was not let.
    pub next: Option<String>,
    /// Whether nothing follows it in its session: the prompt may still have been open when the record was read.
    pub last_of_session: bool,
    /// Whether the next thing in its session is a run of the same tool given something else (backlog 0800). The
    /// record cannot tell which this is: a no the tool went on from, or an input changed after the asking.
    pub other_next: bool,
    /// What ran later in the session that is like this call without being it (`another_way`; backlog 0782), oldest
    /// first, and how many more there were than are listed.
    pub another_way: Vec<crate::another_way::Later>,
    pub another_way_more: usize,
    /// The session and the call's fingerprint, as the record has them: what a mark in the session's own file is
    /// tied to an asking by (`marks`; backlog 0798). Not written into a report.
    #[serde(skip)]
    pub session: String,
    #[serde(skip)]
    pub print: String,
    /// The helper the asking was for, by Claude Code's id, when the hook was told one (backlog 0785): an asking is
    /// answered only by a run of the same helper's, and a mark is tied to it only from that helper's file. Not
    /// written into a report.
    #[serde(skip)]
    pub helper: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Seen {
    /// Why nothing was read, when nothing was.
    pub not_read: Option<String>,
    /// How many times the person was asked.
    pub asked: usize,
    /// How many of those were followed by the tool running.
    pub ran: usize,
    /// How many of `ran` were answered only after a run of the same tool given something else, in the same session
    /// and by the same runner (backlog 0805): a yes that came late, or a no followed by a later allowing.
    #[serde(skip_serializing_if = "is_zero")]
    pub ran_after_another: usize,
    /// Those that were not, oldest first, at most `MOST_LINES`.
    pub not_run: Vec<NotRun>,
    pub not_run_more: usize,
    /// The session and fingerprint of each asking counted in `not_run_more`, in order. Not written into a report.
    #[serde(skip)]
    pub not_listed: Vec<(String, Option<String>, String)>,
    /// How many commands and file writes the record shows as run, by the permission mode Claude Code said the
    /// session was in (backlog 0908): `hook_record::MODES`, or `OTHER_MODE`.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub runs_by_mode: std::collections::BTreeMap<String, usize>,
    /// How many of them have no mode written down: kept by a copy of `sv` from before it kept one.
    #[serde(skip_serializing_if = "is_zero")]
    pub runs_with_no_mode: usize,
}

struct Asking {
    line: usize,
    session: String,
    helper: Option<String>,
    tool: String,
    print: String,
    at: String,
    summary: String,
    ran: bool,
    /// Whether a run of the same tool given something else came after it while it was still open (backlog 0805).
    another_first: bool,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// What a line is, in the few words `NotRun::next` uses.
fn said(value: &HookLine) -> Option<String> {
    let tool = value.tool.as_deref().unwrap_or("a tool");
    match value.event? {
        Event::Asked => Some(format!(
            "asked for {tool}: {}",
            value.summary.as_deref().unwrap_or_default()
        )),
        Event::Ran => Some(format!("{tool} ran")),
        Event::PostToolUse | Event::PostToolUseFailure => Some(match value.command.as_deref() {
            Some(command) => format!("ran: {command}"),
            None => format!("wrote {}", value.file.as_deref().unwrap_or("a file")),
        }),
        Event::Stop => Some("the turn ended".to_owned()),
        Event::Before | Event::Said | Event::Other => None,
    }
}

/// What the hook record's `bytes` show of the permissions asked for.
pub fn of(bytes: &[u8]) -> Seen {
    // A line kept before a call (backlog 0799) is passed over: it comes before the asking, says nothing of whether
    // the call ran, and is not "the next thing the tool did". What is said of an asking is as it was.
    let lines: Vec<HookLine> = hook_line::lines(&String::from_utf8_lossy(bytes))
        .filter(|value| value.event != Some(Event::Before))
        .collect();
    let mut askings: Vec<Asking> = Vec::new();
    let mut runs_by_mode = std::collections::BTreeMap::new();
    let mut runs_with_no_mode = 0;
    for (number, value) in lines.iter().enumerate() {
        // The mode each command and file write ran in (backlog 0908). A tool with no line of its own (`RAN`) is
        // written down only as the answer to an asking, so it is no count of what ran.
        if value.after_a_call() {
            match value.mode.as_deref() {
                Some(mode) => *runs_by_mode.entry(mode.to_owned()).or_insert(0) += 1,
                None => runs_with_no_mode += 1,
            }
        }
        let (session, tool, print) = (
            value.session.clone().unwrap_or_default(),
            value.tool.clone().unwrap_or_default(),
            value.print.clone().unwrap_or_default(),
        );
        let helper = crate::hook_record::helper_of(value).map(str::to_owned);
        match value.event {
            Some(Event::Asked) => askings.push(Asking {
                line: number,
                helper: helper.clone(),
                session,
                tool,
                print,
                at: value.at.clone().unwrap_or_default(),
                summary: value.summary.clone().unwrap_or_default(),
                ran: false,
                another_first: false,
            }),
            Some(Event::Ran | Event::PostToolUse | Event::PostToolUseFailure) => {
                // Only the asking for the very thing that ran (backlog 0800). A run of anything else answers
                // nothing: most commands are never asked about, and one of those must not close a no.
                let answered = askings.iter_mut().rev().find(|a| {
                    !a.ran
                        && a.session == session
                        && a.helper == helper
                        && a.tool == tool
                        && !print.is_empty()
                        && a.print == print
                });
                if let Some(asking) = answered {
                    asking.ran = true;
                } else {
                    // A run of the same tool given something else, while an asking of that runner's is open: if
                    // that asking is answered later, it was answered only after this (backlog 0805).
                    for open in askings.iter_mut().filter(|a| {
                        !a.ran && a.session == session && a.helper == helper && a.tool == tool
                    }) {
                        open.another_first = true;
                    }
                }
            }
            Some(Event::Before | Event::Said | Event::Stop | Event::Other) | None => {}
        }
    }
    let mut seen = Seen {
        asked: askings.len(),
        ran: askings.iter().filter(|a| a.ran).count(),
        ran_after_another: askings.iter().filter(|a| a.ran && a.another_first).count(),
        runs_by_mode,
        runs_with_no_mode,
        ..Default::default()
    };
    for asking in askings.iter().filter(|a| !a.ran) {
        let later: Vec<&HookLine> = lines[asking.line + 1..]
            .iter()
            .filter(|v| v.session.as_deref().unwrap_or_default() == asking.session)
            .collect();
        let same_call = |v: &&&HookLine| {
            v.tool.as_deref() == Some(asking.tool.as_str())
                && !asking.print.is_empty()
                && v.print.as_deref() == Some(asking.print.as_str())
        };
        let (another_way, another_way_more) =
            crate::another_way::after(&asking.tool, &asking.summary, &asking.print, &later);
        seen.not_run.push(NotRun {
            another_way,
            another_way_more,
            at: asking.at.clone(),
            tool: asking.tool.clone(),
            summary: asking.summary.clone(),
            asked_again: later
                .iter()
                .filter(same_call)
                .filter(|v| v.event == Some(Event::Asked))
                .count(),
            ran_later: later
                .iter()
                .filter(same_call)
                .filter(|v| v.event != Some(Event::Asked))
                .count(),
            next: later.first().and_then(|v| said(v)),
            last_of_session: later.is_empty(),
            other_next: later.first().is_some_and(|v| {
                matches!(
                    v.event,
                    Some(Event::Ran | Event::PostToolUse | Event::PostToolUseFailure)
                ) && v.tool.as_deref() == Some(asking.tool.as_str())
                    && v.print.as_deref() != Some(asking.print.as_str())
            }),
            session: asking.session.clone(),
            print: asking.print.clone(),
            helper: asking.helper.clone(),
        });
    }
    seen.not_run_more = seen.not_run.len().saturating_sub(MOST_LINES);
    seen.not_listed = seen
        .not_run
        .iter()
        .skip(MOST_LINES)
        .map(|no| (no.session.clone(), no.helper.clone(), no.print.clone()))
        .collect();
    seen.not_run.truncate(MOST_LINES);
    seen
}

/// What the hook record of the app at `app_dir` shows of the permissions asked for. Read only for a report the
/// person asked to read the hook record for: `hook_record::read_for`'s consent holds here too.
pub fn read_for(app_dir: &Path) -> Seen {
    let not_read = |why: &str| Seen {
        not_read: Some(why.to_owned()),
        ..Default::default()
    };
    let Some(path) = app_dir
        .canonical()
        .ok()
        .and_then(|app| crate::hook_record::record_of(&app))
    else {
        return not_read(
            "this computer has no folder for sv's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set)",
        );
    };
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return not_read("there is no hook record for this app on this computer");
    }
    let mut bytes = Vec::new();
    match std::fs::File::open(&path).and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes)) {
        Ok(_) => of(&bytes),
        Err(_) => not_read("the hook record could not be read"),
    }
}

#[cfg(test)]
#[path = "asked_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "asked_another_first_tests.rs"]
mod another_first_tests;

#[cfg(test)]
#[path = "asked_modes_tests.rs"]
mod modes_tests;
