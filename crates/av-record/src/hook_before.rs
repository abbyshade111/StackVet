//! The lines the hook keeps before a call, read for a report (backlog 0799; ADR-122, Later, 10 December 2026).
//!
//! **What such a line is.** Claude Code runs a hook when the tool goes to make a call (`PreToolUse`), and `sv
//! hook-record` keeps a line then for a command or a file write: the tool, the fingerprint of what it was given,
//! and the command or the file's path. Seen in the owner's sessions of 9 and 10 December 2026 (Claude Code
//! 2.1.341): that hook runs before the person is asked, 0.05 seconds before the hook for the asking. So the line
//! says the tool went to make the call, and never that the call started.
//!
//! **What a reader can tell from it.** A line after the call (`PostToolUse`, `PostToolUseFailure`), in the same
//! session, for the same tool given the same thing, ends it. A line with no such end means one of these, and the
//! record cannot tell which: the call was stopped partway, after which Claude Code runs no hook at all; it was
//! refused before it ran, by the person, by a setting, or by another hook; the session ended first; what the tool
//! was given was changed before it ran, so the line after it has another fingerprint; or it was still running
//! when the record was read. For a call the person was asked about, the record already said as much ("asked, and
//! did not run"). What is new is a call nobody was asked about: before this, one stopped partway left nothing.
//!
//! A record is a file on the person's computer, and what is in it could be anything: a line counts only when it
//! names one of the tools the hook keeps a line for, a fingerprint, and a command or a file.

use crate::hook_line::{Event, HookLine};
use crate::hook_record::TOOLS;
use std::collections::HashMap;
use sv_report::hook::{HookSeen, NoEnd};

/// The most calls with no end recorded a report is handed, of those nobody was asked about; the rest are counted.
pub const MOST_NO_END: usize = 20;

/// A call the tool went to make, with no line after it yet.
struct Open {
    /// The record's line, counted from 1.
    line: usize,
    /// The line of the asking for it, when the person was asked.
    asked_at: Option<usize>,
    at: String,
    session: String,
    /// The helper that made the call, when one did: a call is ended only by a line of the same helper's.
    helper: Option<String>,
    tool: String,
    print: String,
    what: String,
}

/// The calls of a record, followed line by line.
#[derive(Default)]
pub(crate) struct Calls {
    /// Lines kept before a call, and the time on the first.
    before: usize,
    since: Option<String>,
    /// The calls not yet ended, by session, helper, tool, and fingerprint, oldest first (backlog 0785: two
    /// helpers running the same command are not taken for one another).
    open: HashMap<(String, Option<String>, String, String), Vec<Open>>,
    /// The last line of each session.
    last: HashMap<String, usize>,
}

impl Calls {
    /// Takes in line `number` of the record.
    pub(crate) fn note(&mut self, number: usize, value: &HookLine) {
        let session = value.session.clone().unwrap_or_default();
        self.last.insert(session.clone(), number);
        let (Some(tool), Some(print)) = (
            value.tool.as_deref().filter(|tool| TOOLS.contains(tool)),
            value.print.as_deref().filter(|print| !print.is_empty()),
        ) else {
            return;
        };
        let helper = crate::hook_record::helper_of(value).map(str::to_owned);
        let key = (
            session.clone(),
            helper.clone(),
            tool.to_owned(),
            print.to_owned(),
        );
        match value.event {
            Some(Event::Before) => {
                let Some(what) = value.command.as_deref().or(value.file.as_deref()) else {
                    return;
                };
                self.before += 1;
                self.since
                    .get_or_insert_with(|| value.at.clone().unwrap_or_default());
                self.open.entry(key).or_default().push(Open {
                    line: number,
                    asked_at: None,
                    at: value.at.clone().unwrap_or_default(),
                    session,
                    helper,
                    tool: tool.to_owned(),
                    print: print.to_owned(),
                    what: what.to_owned(),
                });
            }
            // The person was asked about the newest such call that has no asking yet.
            Some(Event::Asked) => {
                if let Some(open) = self
                    .open
                    .get_mut(&key)
                    .and_then(|calls| calls.iter_mut().rev().find(|call| call.asked_at.is_none()))
                {
                    open.asked_at = Some(number);
                }
            }
            // A line after the call ends the newest one open: when a call is stopped and the tool makes it
            // again, the second is the one that ran.
            Some(Event::PostToolUse | Event::PostToolUseFailure) => {
                if let Some(calls) = self.open.get_mut(&key) {
                    calls.pop();
                }
            }
            Some(Event::Ran | Event::Said | Event::Stop | Event::Other) | None => {}
        }
    }

    /// Writes into `seen` what the lines showed.
    pub(crate) fn tell(self, seen: &mut HookSeen) {
        seen.before = self.before;
        seen.before_since = self.since;
        let mut open: Vec<Open> = self.open.into_values().flatten().collect();
        open.sort_by_key(|call| call.line);
        for call in open {
            if call.asked_at.is_some() {
                seen.no_end_asked += 1;
            } else if seen.no_end.len() < MOST_NO_END {
                seen.no_end.push(NoEnd {
                    last_of_session: self.last.get(&call.session) == Some(&call.line),
                    at: call.at,
                    tool: call.tool,
                    what: call.what,
                    session: call.session,
                    print: call.print,
                    helper: call.helper,
                });
            } else {
                seen.no_end_more += 1;
            }
        }
    }
}
