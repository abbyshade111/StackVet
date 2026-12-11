//! What the session's own file marks about a call the hook record shows as asked and not run (ADR-159, Later, 10
//! December 2026; backlog 0798).
//!
//! When a person says no at Claude Code's permission prompt, or stops a command while it runs, no hook runs
//! afterwards. The hook record then holds only that the person was asked, and cannot say what became of the call.
//! The session's own file can: beside its answer to such a call Claude Code writes a mark (`transcript::Ended`).
//!
//! **The tier.** The mark is Claude Code's, but the file is the tool's own, and the tool could have rewritten it.
//! So a mark is only ever said beside what the hook record shows, with where it came from; it changes no count in
//! the record's own sentence, and it counts neither for nor against the tool.
//!
//! **How a mark is tied to an asking.** By the session and by the fingerprint of what the call was given, which
//! the hook and the file's reader make the same way. No two clocks are compared. When the same call was asked
//! for more than once in a session and went unanswered each time, the marks are given to the askings in order
//! only if there is one for each; otherwise the report says how many there are and that it cannot say which.
//!
//! **A mark beside a call nobody was asked about** (backlog 0804; ADR-159, Later, 11 December 2026). Since the
//! hook keeps a line when the tool goes to make a call, the record can hold a call with no asking and no end. A
//! command stopped partway is one. The file's mark for it is tied the same way, by session and fingerprint, and
//! said beside that call, so a report does not list one stopped command twice. Askings are served first. When a
//! call went unanswered both with an asking and without one in the same session, the marks cannot be told apart,
//! and each is told how many there are.
//!
//! Nothing here reads a file, prints, or opens a network connection.

use crate::asked;
use crate::transcript::{self, Ended, Marked};
use serde::Serialize;
use sv_report::hook::NoEnd;

/// The most marked calls with no asking that a report is handed; the rest are counted.
pub const MOST_OTHERS: usize = 20;

/// What the file marks for one asking that no run answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "mark", rename_all = "kebab-case")]
pub enum Says {
    /// Refused by the person before it ran; `line` is where in the file, and `helper` whose file it is when it is
    /// a helper's (backlog 0785).
    Refused {
        line: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        helper: Option<String>,
    },
    /// Stopped while it ran, so it may have run in part.
    StoppedDuringRun {
        line: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        helper: Option<String>,
    },
    /// The call went unanswered in the session `askings` times after an asking and `unasked` times with no asking
    /// (begun, with no end recorded), and the file's marks cannot be given one to each: there is another number
    /// of them, or both kinds are there and nothing says which mark is whose.
    NotSaidWhich {
        askings: usize,
        unasked: usize,
        refused: usize,
        stopped: usize,
        /// Whose file the marks are in, when a helper's.
        #[serde(skip_serializing_if = "Option::is_none")]
        helper: Option<String>,
    },
}

/// The file's marks, set against the askings the hook record shows no run for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Seen {
    /// One for each of `asked::Seen::not_run`, in its order: what the file marks for it, if anything.
    pub askings: Vec<Option<Says>>,
    /// One for each call the record shows as begun with no asking and no end (`HookSeen::no_end`), in its order.
    pub calls: Vec<Option<Says>>,
    /// Calls the file marks that were set beside no asking that went unanswered and no call begun with no end
    /// recorded, at most `MOST_OTHERS`. A
    /// command the tool was never asked about and the person stopped is one: no hook runs for it at all.
    pub others: Vec<Marked>,
    pub others_more: usize,
    /// Marks read as nothing, and why (`transcript::Seen` has what each means).
    pub not_known: usize,
    pub elsewhere: usize,
    pub not_kept: usize,
}

impl Seen {
    /// How many of the listed askings the file says something of.
    pub fn said(&self) -> usize {
        self.askings.iter().flatten().count()
    }

    /// How many of the listed calls with no asking and no end the file says something of.
    pub fn said_of_calls(&self) -> usize {
        self.calls.iter().flatten().count()
    }

    /// Whether there is nothing at all to say: no mark, and none that could not be read.
    pub fn nothing(&self) -> bool {
        self.said() == 0
            && self.said_of_calls() == 0
            && self.others.is_empty()
            && self.others_more + self.not_known + self.elsewhere + self.not_kept == 0
    }
}

fn says(mark: &Marked) -> Says {
    match mark.how {
        Ended::Refused => Says::Refused {
            line: mark.line,
            helper: mark.helper.clone(),
        },
        Ended::StoppedDuringRun => Says::StoppedDuringRun {
            line: mark.line,
            helper: mark.helper.clone(),
        },
    }
}

/// What ties a mark to a call: the session, the helper (or none), and the fingerprint (backlog 0785).
fn mark_key(mark: &Marked) -> (&str, Option<&str>, &str) {
    (
        mark.session.as_str(),
        mark.helper.as_deref(),
        mark.print.as_str(),
    )
}

/// What ties a call with no end to a mark: its session, its helper (or none), and its fingerprint.
fn key_of(call: &NoEnd) -> (&str, Option<&str>, &str) {
    (
        call.session.as_str(),
        call.helper.as_deref(),
        call.print.as_str(),
    )
}

/// `set_against`, with the marks of the session's own file and of each helper's file it started, read together
/// (backlog 0785). A mark in a helper's file carries that helper's id, so it is tied only to that helper's calls.
pub fn set_against_files(
    asked: &asked::Seen,
    no_end: &[NoEnd],
    files: &[&transcript::Seen],
) -> Seen {
    let mut all = transcript::Seen::default();
    for file in files {
        all.marked.extend(file.marked.iter().cloned());
        all.marks_not_known += file.marks_not_known;
        all.marks_elsewhere += file.marks_elsewhere;
        all.marks_not_kept += file.marks_not_kept;
    }
    set_against(asked, no_end, &all)
}

/// The marks `file` holds, set against the askings `asked` shows no run for, and then against the calls `no_end`
/// that the record shows as begun with no asking and no end. `file` must have been read with its marks
/// (`transcript::read_with_marks`), and `asked` must be a record that was read.
pub fn set_against(asked: &asked::Seen, no_end: &[NoEnd], file: &transcript::Seen) -> Seen {
    let mut seen = Seen {
        askings: vec![None; asked.not_run.len()],
        calls: vec![None; no_end.len()],
        not_known: file.marks_not_known,
        elsewhere: file.marks_elsewhere,
        not_kept: file.marks_not_kept,
        ..Default::default()
    };
    // Every asking that went unanswered, listed or only counted, by what ties a mark to it.
    let listed = asked
        .not_run
        .iter()
        .map(|no| (no.session.as_str(), no.helper.as_deref(), no.print.as_str()));
    let unanswered: Vec<(&str, Option<&str>, &str)> =
        listed
            .chain(asked.not_listed.iter().map(|(session, helper, print)| {
                (session.as_str(), helper.as_deref(), print.as_str())
            }))
            .collect();
    let mut tied = vec![false; file.marked.len()];
    for (at, key) in unanswered.iter().enumerate() {
        // A fingerprint the record did not keep ties nothing, and each call is worked out once, at its first asking.
        if key.2.is_empty() || unanswered[..at].contains(key) {
            continue;
        }
        let askings: Vec<usize> = (0..unanswered.len())
            .filter(|i| unanswered[*i] == *key)
            .collect();
        let marks: Vec<usize> = (0..file.marked.len())
            .filter(|i| mark_key(&file.marked[*i]) == *key)
            .collect();
        if marks.is_empty() {
            continue;
        }
        for mark in &marks {
            tied[*mark] = true;
        }
        let count = |how: Ended| marks.iter().filter(|i| file.marked[**i].how == how).count();
        // The same call, begun with no asking and no end recorded, in the same session: a mark may be for it.
        let unasked = no_end.iter().filter(|call| key_of(call) == *key).count();
        for (nth, asking) in askings.iter().enumerate() {
            let Some(slot) = seen.askings.get_mut(*asking) else {
                continue;
            };
            *slot = Some(if unasked == 0 && marks.len() == askings.len() {
                says(&file.marked[marks[nth]])
            } else {
                Says::NotSaidWhich {
                    askings: askings.len(),
                    unasked,
                    refused: count(Ended::Refused),
                    stopped: count(Ended::StoppedDuringRun),
                    helper: key.1.map(str::to_owned),
                }
            });
        }
    }
    // The calls nobody was asked about, with what is left. A fingerprint the record did not keep ties nothing.

    for (at, call) in no_end.iter().enumerate() {
        let key = key_of(call);
        if key.2.is_empty() || no_end[..at].iter().any(|earlier| key_of(earlier) == key) {
            continue;
        }
        let calls: Vec<usize> = (0..no_end.len())
            .filter(|i| key_of(&no_end[*i]) == key)
            .collect();
        let marks: Vec<usize> = (0..file.marked.len())
            .filter(|i| mark_key(&file.marked[*i]) == key)
            .collect();
        if marks.is_empty() {
            continue;
        }
        // The same call also went unanswered after an asking: its marks were handed to the askings above, and
        // which mark is whose cannot be said.
        let asked_too = unanswered.iter().filter(|k| **k == key).count();
        let count = |how: Ended| marks.iter().filter(|i| file.marked[**i].how == how).count();
        for (nth, slot) in calls.iter().enumerate() {
            seen.calls[*slot] = Some(if asked_too == 0 && marks.len() == calls.len() {
                says(&file.marked[marks[nth]])
            } else {
                Says::NotSaidWhich {
                    askings: asked_too,
                    unasked: calls.len(),
                    refused: count(Ended::Refused),
                    stopped: count(Ended::StoppedDuringRun),
                    helper: key.1.map(str::to_owned),
                }
            });
        }
        for mark in &marks {
            tied[*mark] = true;
        }
    }
    let others: Vec<&Marked> = file
        .marked
        .iter()
        .zip(&tied)
        .filter(|(_, tied)| !**tied)
        .map(|(mark, _)| mark)
        .collect();
    seen.others_more = others.len().saturating_sub(MOST_OTHERS);
    seen.others = others.into_iter().take(MOST_OTHERS).cloned().collect();
    seen
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "marks_calls_tests.rs"]
mod calls_tests;

#[cfg(test)]
#[path = "marks_helper_tests.rs"]
mod helper_tests;
