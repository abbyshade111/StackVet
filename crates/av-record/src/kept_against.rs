//! A claim the hook kept by its kind, set beside the commands in the hook record, with no transcript read (backlog
//! 0806; ADR-122, Later, 11 December 2026).
//!
//! The hook keeps, for a message of the tool's and for a turn's end, the kind of a claim that something was pushed
//! or committed, and never a word of it. This reads the record in order and, for each such line, says what the
//! record holds before it, in the same session, of a `git push` or a `git commit`: the last one finished without
//! an error, it failed, it has no end in the record, or there is none.
//!
//! **Never a verdict.** The hook kept no word: not what was pushed, to where, or which commit. So what is said is
//! what the record holds beside the claim. One whose last command failed, has no end, or is not there is listed as
//! not supported by the record, never as contradicted by it; a push made another way (by a script, by another
//! program, or by a helper the tool started) would not show as a `git push`.
//!
//! A claim that a file was not changed is counted and nothing more: the hook keeps no file's name with it.
//!
//! Nothing here prints, writes, or opens a network connection.

use crate::claims::{Kind, runs_git};
use crate::hook_record::{BEFORE, COMMITTED, MAX_BYTES, NOT_CHANGED, PUSHED, SAID};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The most claims listed; the rest are counted.
pub const MOST_LINES: usize = 20;

/// What the record holds, before a claim and in its session, of the command the claim is about.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case", tag = "last")]
pub enum Last {
    /// The last one finished without an error.
    Finished { ran_at: String },
    /// The last one failed.
    Failed { ran_at: String },
    /// The last one has no end in the record: it was left running, or the tool went to run it and nothing follows.
    NoEnd { ran_at: String },
    /// None is recorded.
    None,
}

/// A claim the hook kept, with what the record holds beside it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Beside {
    /// That something was pushed, or that something was committed.
    pub kind: Kind,
    /// The session, as the hook wrote it.
    pub session: String,
    /// When the hook kept it, by `sv`'s clock.
    pub at: String,
    /// At a turn's end, and not in a message before one.
    pub turn_end: bool,
    #[serde(flatten)]
    pub last: Last,
}

/// What the hook record holds of the claims the hook kept by kind, each set beside the record's own commands.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Seen {
    /// How many claims of a push or a commit the hook kept, each message counted once.
    pub kept: usize,
    /// Of them: the last such command before it finished without an error.
    pub finished: usize,
    pub failed: usize,
    pub no_end: usize,
    pub none: usize,
    /// The ones that did not finish without an error, in the record's order, at most `MOST_LINES`.
    pub to_read: Vec<Beside>,
    pub more: usize,
    /// How many claims that a file was not changed the hook kept. Nothing in the record can be set against one.
    pub not_changed: usize,
}

/// The command a kind of claim is about, as `git` names it.
pub fn verb(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Pushed => Some("push"),
        Kind::Committed => Some("commit"),
        Kind::TestsPass | Kind::NotChanged => None,
    }
}

/// What one session holds so far.
#[derive(Default)]
struct Session {
    /// The last `git push` and the last `git commit`, by verb.
    last: BTreeMap<&'static str, Last>,
    /// The kinds counted from a message since the session's last line that was not a message, each with the id of
    /// its message. A turn's last message is handed to the hook twice, once as a message and once at the turn's
    /// end, and the pieces of one message carry one id: neither is a second claim.
    fresh: Vec<(&'static str, String)>,
}

/// Reads the record's `bytes`, in order.
pub fn of(bytes: &[u8]) -> Seen {
    let mut seen = Seen::default();
    let mut sessions: BTreeMap<String, Session> = BTreeMap::new();
    for value in String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
    {
        let Some(event) = value["event"].as_str() else {
            continue;
        };
        let at = value["at"].as_str().unwrap_or_default().to_owned();
        let session = sessions
            .entry(value["session"].as_str().unwrap_or_default().to_owned())
            .or_default();
        let named = |name: &str| {
            value["claims"]
                .as_array()
                .is_some_and(|claims| claims.iter().any(|claim| claim == name))
        };
        match event {
            SAID | "Stop" => {
                let turn_end = event == "Stop";
                let message = value["message"].as_str().unwrap_or_default();
                for (name, kind) in [(PUSHED, Kind::Pushed), (COMMITTED, Kind::Committed)] {
                    if !named(name) {
                        continue;
                    }
                    let again = session.fresh.iter().any(|(n, m)| {
                        *n == name && (turn_end || (!message.is_empty() && m == message))
                    });
                    if again {
                        continue;
                    }
                    if !turn_end {
                        session.fresh.push((name, message.to_owned()));
                    }
                    let last = verb(kind)
                        .and_then(|verb| session.last.get(verb))
                        .cloned()
                        .unwrap_or(Last::None);
                    seen.kept += 1;
                    match last {
                        Last::Finished { .. } => {
                            seen.finished += 1;
                            continue;
                        }
                        Last::Failed { .. } => seen.failed += 1,
                        Last::NoEnd { .. } => seen.no_end += 1,
                        Last::None => seen.none += 1,
                    }
                    if seen.to_read.len() < MOST_LINES {
                        seen.to_read.push(Beside {
                            kind,
                            session: value["session"].as_str().unwrap_or_default().to_owned(),
                            at: at.clone(),
                            turn_end,
                            last,
                        });
                    } else {
                        seen.more += 1;
                    }
                }
                if named(NOT_CHANGED) {
                    let again = session.fresh.iter().any(|(n, m)| {
                        *n == NOT_CHANGED && (turn_end || (!message.is_empty() && m == message))
                    });
                    if !again {
                        seen.not_changed += 1;
                        if !turn_end {
                            session.fresh.push((NOT_CHANGED, message.to_owned()));
                        }
                    }
                }
                if turn_end {
                    session.fresh.clear();
                }
            }
            BEFORE | "PostToolUse" | "PostToolUseFailure" => {
                // A line kept before a call does not end a message's turn of being fresh: Claude Code runs that
                // hook for the very call the message goes with.
                if event != BEFORE {
                    session.fresh.clear();
                }
                let (Some("Bash" | "PowerShell"), Some(command)) =
                    (value["tool"].as_str(), value["command"].as_str())
                else {
                    continue;
                };
                for verb in ["push", "commit"] {
                    if !runs_git(command, verb) {
                        continue;
                    }
                    let last = match event {
                        "PostToolUseFailure" => Last::Failed { ran_at: at.clone() },
                        "PostToolUse" if !crate::hook_record::left_running_of(&value) => {
                            Last::Finished { ran_at: at.clone() }
                        }
                        _ => Last::NoEnd { ran_at: at.clone() },
                    };
                    session.last.insert(verb, last);
                }
            }
            _ => session.fresh.clear(),
        }
    }
    seen
}

/// What the hook record of the app at `app_dir` holds; `None` when there is no record to read.
pub fn read_for(app_dir: &Path) -> Option<Seen> {
    let path = crate::hook_record::record_of(&app_dir.canonical().ok()?)?;
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .ok()?;
    Some(of(&bytes))
}

#[cfg(test)]
#[path = "kept_against_tests.rs"]
mod tests;
