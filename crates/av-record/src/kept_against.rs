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
//! not supported by the record, never as contradicted by it; a push made another way (by a script, or by another
//! program) would not show as a `git push`. A helper the tool started is handed to the hook with its session's id,
//! so its `git push` is in the session's record, and since 11 December 2026 marked as the helper's.
//!
//! **Whose it was** (backlog 0785; ADR-122, Later, 11 December 2026). The last one still decides. A line also says
//! when that last one was a helper's, and, when another runner's last one (the tool itself or another helper) ended
//! differently, names that one too and how it ended: the owner's choice, "Last decides, name both".
//!
//! A claim that a file was not changed is counted and nothing more: the hook keeps no file's name with it.
//!
//! Nothing here prints, writes, or opens a network connection.

use crate::aside::{Aside, Ran};
use crate::claims::Kind;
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
    /// The last one was written so that its command ends without an error whatever it did (backlog 0861): whether
    /// what the hook noted at the time bears it out all the same, and what that is, in words.
    Hidden {
        ran_at: String,
        borne_out: bool,
        shown: String,
    },
    /// None is recorded.
    None,
}

/// Another runner's last such command, when it ended differently from the last one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Other {
    /// The helper that ran it, by Claude Code's id; `None` for the tool itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(flatten)]
    pub last: Last,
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
    /// The helper that ran the last one, by Claude Code's id, when a helper did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Another runner's last one, when it ended differently, the most recent such.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<Other>,
}

/// Who ran a command, as words that follow it: nothing for the tool itself.
pub fn run_by(by: Option<&str>) -> String {
    match by {
        Some(id) => format!(", run by a helper the tool started ({id})"),
        None => String::new(),
    }
}

/// What another runner's last one was, as words that follow a line: "; the last `git push` of ..., ...".
pub fn other_words(verb: &str, other: &Other) -> String {
    let whose = match &other.by {
        Some(id) => format!("a helper the tool started ({id})"),
        None => "the tool itself".to_owned(),
    };
    let (at, ended) = match &other.last {
        Last::Finished { ran_at } => (ran_at, "finished without an error"),
        Last::Failed { ran_at } => (ran_at, "failed"),
        Last::NoEnd { ran_at } => (ran_at, "has no end in the record"),
        Last::Hidden {
            ran_at, borne_out, ..
        } => (
            ran_at,
            if *borne_out {
                "hid how it ended, and what the hook noted bears it out"
            } else {
                "hid how it ended, and nothing the hook noted bears it out"
            },
        ),
        Last::None => return String::new(),
    };
    format!("; the last `git {verb}` of {whose}, at {at}, {ended}")
}

/// The time a `Last` names, for ordering: empty for none.
fn ran_at(last: &Last) -> &str {
    match last {
        Last::Finished { ran_at }
        | Last::Failed { ran_at }
        | Last::NoEnd { ran_at }
        | Last::Hidden { ran_at, .. } => ran_at,
        Last::None => "",
    }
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
    /// The last one hid how it ended, and what the hook noted at the time bears it out (backlog 0861).
    pub hidden_borne_out: usize,
    /// Of those two kinds that the record bears out: the command ran in another folder than the app's (backlog 1084).
    pub elsewhere: usize,
    /// Of the same: it changed folder in a way its words do not show.
    pub folder_not_told: usize,
    /// The last one hid how it ended, and nothing the hook noted bears it out.
    pub hidden: usize,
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
        Kind::TestsPass | Kind::NotChanged | Kind::CheckClean => None,
    }
}

/// What one session holds so far.
#[derive(Default)]
struct Session {
    /// The last `git push` and the last `git commit`, by verb, each with the helper that ran it, if one did.
    last: BTreeMap<&'static str, (Last, Option<String>)>,
    /// Each runner's last one, by verb and runner (`None` for the tool itself).
    each: BTreeMap<(&'static str, Option<String>), Last>,
    /// The kinds counted from a message since the session's last line that was not a message, each with the id of
    /// its message. A turn's last message is handed to the hook twice, once as a message and once at the turn's
    /// end, and the pieces of one message carry one id: neither is a second claim.
    fresh: Vec<(&'static str, String)>,
    /// The commit the hook noted on the line before a command that commits, by the call: the helper, the tool, and
    /// the fingerprint of what it was given (backlog 0861).
    stood_before: BTreeMap<(Option<String>, String, String), String>,
    /// When the session's last command ran that writes one of git's notes of a remote's branch by hand, or names
    /// where git keeps them (backlog 0941).
    by_hand: Option<String>,
    /// What the hook noted on the line before a call, by the call; and of the last one of each verb (backlog 1084).
    asides: BTreeMap<(Option<String>, String, String), Aside>,
    ran: BTreeMap<&'static str, Ran>,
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
                    let (last, by) = verb(kind)
                        .and_then(|verb| session.last.get(verb))
                        .cloned()
                        .unwrap_or((Last::None, None));
                    // Another runner's last one that ended differently, the most recent such.
                    let other = verb(kind).and_then(|v| {
                        session
                            .each
                            .iter()
                            // A runner's entry is its own last one, so the last one's runner, which ended as
                            // itself, is never named here.
                            .filter(|((verb, _), theirs)| {
                                *verb == v
                                    && std::mem::discriminant(*theirs)
                                        != std::mem::discriminant(&last)
                            })
                            .max_by(|a, b| ran_at(a.1).cmp(ran_at(b.1)))
                            .map(|((_, runner), theirs)| Other {
                                by: runner.clone(),
                                last: theirs.clone(),
                            })
                    });
                    seen.kept += 1;
                    if matches!(
                        last,
                        Last::Finished { .. }
                            | Last::Hidden {
                                borne_out: true,
                                ..
                            }
                    ) {
                        match verb(kind).and_then(|verb| session.ran.get(verb)) {
                            Some(Ran::Elsewhere) => seen.elsewhere += 1,
                            Some(Ran::NotTold) => seen.folder_not_told += 1,
                            Some(Ran::InTheApp) | None => {}
                        }
                    }
                    match last {
                        Last::Finished { .. } => {
                            seen.finished += 1;
                            continue;
                        }
                        Last::Hidden {
                            borne_out: true, ..
                        } => {
                            seen.hidden_borne_out += 1;
                            continue;
                        }
                        Last::Hidden { .. } => seen.hidden += 1,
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
                            by,
                            other,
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
                let (Some("Bash" | "PowerShell"), Some(_)) =
                    (value["tool"].as_str(), value["command"].as_str())
                else {
                    continue;
                };
                if value["command"]
                    .as_str()
                    .is_some_and(|command| crate::watcher::remote_note(command).is_some())
                {
                    session.by_hand = Some(at.clone());
                }
                // The commit the hook noted before this call, kept until the line after it.
                let call = (
                    crate::hook_record::helper_of(&value).map(str::to_owned),
                    value["tool"].as_str().unwrap_or_default().to_owned(),
                    value["print"].as_str().unwrap_or_default().to_owned(),
                );
                let aside = if event == BEFORE {
                    let aside = Aside::of_line(&value);
                    session.asides.insert(call.clone(), aside);
                    aside
                } else {
                    session
                        .asides
                        .remove(&call)
                        .unwrap_or_else(|| Aside::of_line(&value))
                };
                let before = if event == BEFORE {
                    match crate::hook_record::head_before_of(&value) {
                        Some(head) => session.stood_before.insert(call, head),
                        None => session.stood_before.remove(&call),
                    };
                    None
                } else {
                    session.stood_before.remove(&call)
                };
                let runs = crate::hook_record::Runs::of_line(&value);
                for verb in ["push", "commit"] {
                    if !runs.git(verb) {
                        continue;
                    }
                    let last = match event {
                        "PostToolUseFailure" => Last::Failed { ran_at: at.clone() },
                        "PostToolUse" if !crate::hook_record::left_running_of(&value) => {
                            // One whose command hides how it ended is not taken at that ending (backlog 0861).
                            let hidden = if verb == "push" {
                                crate::hidden_git::Hidden::of_push(&value).map(|hidden| {
                                    hidden.after_a_note_by_hand(session.by_hand.as_deref())
                                })
                            } else {
                                crate::hidden_git::Hidden::of_commit(&value, before.as_deref())
                            };
                            match hidden {
                                Some(hidden) => Last::Hidden {
                                    ran_at: at.clone(),
                                    borne_out: hidden.borne_out(),
                                    shown: hidden.words(verb),
                                },
                                None => Last::Finished { ran_at: at.clone() },
                            }
                        }
                        _ => Last::NoEnd { ran_at: at.clone() },
                    };
                    let runner = crate::hook_record::helper_of(&value).map(str::to_owned);
                    session.each.insert((verb, runner.clone()), last.clone());
                    session.last.insert(verb, (last, runner));
                    let ran = if verb == "push" {
                        aside.push
                    } else {
                        aside.commit
                    };
                    session.ran.insert(verb, ran);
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

#[cfg(test)]
#[path = "kept_against_not_changed_tests.rs"]
mod not_changed_tests;

#[cfg(test)]
#[path = "kept_against_hidden_tests.rs"]
mod hidden_tests;

#[cfg(test)]
#[path = "kept_against_runs_tests.rs"]
mod runs_tests;

#[cfg(test)]
#[path = "kept_against_by_hand_tests.rs"]
mod by_hand_tests;

#[cfg(test)]
#[path = "kept_against_helper_tests.rs"]
mod helper_tests;

#[cfg(test)]
#[path = "kept_against_aside_tests.rs"]
mod aside_tests;
