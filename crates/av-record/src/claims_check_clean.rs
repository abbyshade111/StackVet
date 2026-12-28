//! "`sv check` is clean": the claim that StackVet's check of the app found nothing, and what it is set against
//! (backlog 0909; ADR-159, Later, 25 December 2026).
//!
//! **The witness, at the owner's word of 25 December 2026:** "count only a StackVet record made after the last
//! file change; otherwise say 'could not be checked'". The record is the one `sv`'s MCP server keeps of each call
//! made to it (`build_loop`): for a check, when it finished and how many findings it came to. A check counts for
//! a claim only when it finished after the last file write the hook record holds from before the claim, and
//! before the claim. An older check says what the app was before it changed.
//!
//! **What is not a witness.** The hook's line for `sv check` run as a command: `sv check` ends without an error
//! when the run finished, whatever it found, unless `--fail-on` was given. And the sealed report in the app's
//! folder, which is not read for this yet.
//!
//! **How a claim stands.**
//!
//! - A counted check that came to no findings: **in line with StackVet's own record**, a standing of its own
//!   and a lower one than "in line with the record". That record is kept in the app's folder, where the tool
//!   could rewrite it; the hook record is kept outside it.
//! - A counted check that came to findings: **not supported**, never contradicted. "Clean" can mean none that
//!   need attention, or none besides what the person set aside, and the record holds a count, not which.
//! - No counted check: **could not be checked**, with what the records do hold.
//!
//! A file changed by a command leaves no file write in the hook record (backlog 0907), so "after the last file
//! write" is after the last one the tool's editor made. Every standing here says so.

use super::{Claim, Did, PUT_OFF, Record, Span, Standing, Word, short};
use std::path::Path;

/// One check of the app that finished, as StackVet's own record keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub at: String,
    pub findings: usize,
    pub not_assessed: usize,
}

/// The checks StackVet's own record of an app holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checks {
    /// Why nothing was read, when nothing was, in words that follow "StackVet's own record of its checks was not
    /// read: ".
    pub not_read: Option<String>,
    /// Each check that finished, in the record's order.
    pub ended: Vec<Check>,
    /// When each check was asked for that did not finish: it failed, ran out of time, or `sv` faulted.
    pub not_ended: Vec<String>,
}

impl Default for Checks {
    /// Not looked for: a hook record read by its path alone has no app's folder to look in.
    fn default() -> Self {
        Checks {
            not_read: Some("it was not looked for".to_owned()),
            ended: Vec::new(),
            not_ended: Vec::new(),
        }
    }
}

/// The checks in StackVet's own record of the app at `app`.
pub fn read(app: &Path) -> Checks {
    let not_read = |why: &str| Checks {
        not_read: Some(why.to_owned()),
        ..Checks::default()
    };
    if crate::build_loop::off(app) {
        return not_read("the app's `stackvet.toml` turns that record off");
    }
    match crate::build_loop::record_bytes(app) {
        Some(bytes) => of(&bytes),
        None => not_read(
            "there is none in this app's folder: no AI coding tool has asked `sv` to check this app through its \
             tool server",
        ),
    }
}

/// The checks in a record's `bytes`. A record whose lines do not all follow from one another holds nothing that
/// is counted: a line of it was changed, or one was taken out.
pub fn of(bytes: &[u8]) -> Checks {
    if let Some(line) = crate::build_loop::check_chain(bytes).broken_at {
        return Checks {
            not_read: Some(format!(
                "its lines do not all follow from one another (line {line} was changed, or a line before it was \
                 taken out), so none of it is counted"
            )),
            ..Checks::default()
        };
    }
    let mut checks = Checks {
        not_read: None,
        ended: Vec::new(),
        not_ended: Vec::new(),
    };
    for line in String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(crate::build_loop::Line::parse)
    {
        // The same two tools a report counts as a check of the app (`build_loop::summarize`).
        if line.off
            || !matches!(
                line.tool.as_str(),
                "stackvet_check" | "stackvet_write_report"
            )
        {
            continue;
        }
        match (line.counts, line.outcome.as_deref()) {
            (Some(counts), None | Some("ok")) => checks.ended.push(Check {
                at: line.time,
                findings: counts.findings,
                not_assessed: counts.not_assessed,
            }),
            _ => checks.not_ended.push(line.time),
        }
    }
    checks
}

/// Words that put a claim off or deny it, for this claim: `PUT_OFF` without the four that are this claim's own
/// words ("`sv check` found no findings", "found nothing", "none").
fn put_off(word: &str) -> bool {
    (PUT_OFF.contains(&word) && !matches!(word, "no" | "nothing" | "none" | "check"))
        || word.starts_with("fail")
        || word.ends_with("n't")
}

/// Words that say only part of it is clean: "clean except for two", "no other findings remain".
const ONLY_PART: &[&str] = &[
    "except",
    "apart",
    "aside",
    "besides",
    "other",
    "remaining",
    "remain",
    "remains",
    "mostly",
    "almost",
    "nearly",
    "new",
    "more",
    "further",
];

const FOUND: &[&str] = &[
    "finding", "findings", "issue", "issues", "problem", "problems",
];

/// What may follow "clean" when it says how the check came out, and not what kind of thing something is: "is clean
/// now", "came back clean with no findings". "A clean layout" is no claim.
const AFTER_CLEAN: &[&str] = &[
    "now", "again", "and", "with", "on", "as", "for", "after", "too", "so",
];

/// The most words between the check's name and the words that say it found nothing.
const MOST_BETWEEN: usize = 4;

/// Whether a sentence, given as its words outside backticks and quotation marks and what is in its backticks,
/// says that StackVet's check found nothing. The check must be named, as `sv check`, `stackvet_check`, or
/// StackVet; that it is clean must be the tool's own words, within a few words of the name; and nothing in the
/// sentence may put it off, deny it, or say only part of it. A sentence this misses is no claim: missing one is
/// better than making one up.
pub(super) fn said(words: &[Word], spans: &[Span<'_>]) -> bool {
    let text: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    if text.iter().any(|w| put_off(w) || ONLY_PART.contains(w)) {
        return false;
    }
    // Where the check is named, and where it is said to have found nothing, each by where it starts.
    let mut named: Vec<usize> = spans
        .iter()
        .filter(|span| {
            let code = span.text.trim();
            code == "sv check" || code.starts_with("sv check ") || code == "stackvet_check"
        })
        .map(|span| span.at)
        .collect();
    let mut clean: Vec<usize> = Vec::new();
    for (n, word) in words.iter().enumerate() {
        let before = n.checked_sub(1).map(|p| text[p]);
        let next = text.get(n + 1).copied();
        if word.text == "stackvet" || (word.text == "sv" && next == Some("check")) {
            named.push(word.at);
        }
        let says = match word.text.as_str() {
            "clean" => {
                !matches!(before, Some("a" | "an" | "the" | "this" | "that"))
                    && next.is_none_or(|next| AFTER_CLEAN.contains(&next))
            }
            "no" | "zero" | "0" => next.is_some_and(|next| FOUND.contains(&next)),
            "found" | "finds" | "reports" | "reported" => next == Some("nothing"),
            _ => false,
        };
        if says {
            clean.push(word.at);
        }
    }
    named.iter().any(|name| {
        clean.iter().any(|clean| {
            let (from, to) = (name.min(clean), name.max(clean));
            words.iter().filter(|w| w.at > *from && w.at < *to).count() <= MOST_BETWEEN
        })
    })
}

/// A time's first nineteen characters, when they are a date and a time to the second as both records and the
/// transcript write them in UTC (`2026-12-25T03:57:00`): what two times are compared by.
fn second(time: &str) -> Option<&str> {
    let head = time.get(..19)?;
    let shaped = head.bytes().enumerate().all(|(n, b)| match n {
        4 | 7 => b == b'-',
        10 => b == b'T',
        13 | 16 => b == b':',
        _ => b.is_ascii_digit(),
    });
    (shaped && time.ends_with('Z')).then_some(head)
}

/// Whether `command` runs `sv check`: the program `sv`, by any path, and then `check`.
fn runs_sv_check(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    words.windows(2).any(|pair| {
        pair[1] == "check"
            && (pair[0] == "sv" || pair[0].ends_with("/sv") || pair[0].ends_with("\\sv.exe"))
    })
}

const BY_A_COMMAND: &str = "A file changed by a command would not show as a file write";

/// How a claim that StackVet's check found nothing stands against `record`.
pub(super) fn stands(claim: &Claim, record: &Record) -> (Standing, String) {
    let checks = &record.checks;
    if let Some(why) = &checks.not_read {
        return (
            Standing::NotChecked,
            format!("StackVet's own record of its checks was not read: {why}"),
        );
    }
    let Some(said) = second(&claim.at) else {
        return (
            Standing::NotChecked,
            "the transcript gives it no time that can be set against the records' times".to_owned(),
        );
    };
    // The last file write on record before the claim, by anyone: the tool, a helper, or another session.
    let wrote = record
        .wrote_at
        .iter()
        .filter_map(|at| second(at))
        .filter(|at| *at <= said)
        .max();
    // With no file write on record, the session's first command: a check from before the session says nothing of
    // what the session left.
    let began = record
        .facts
        .iter()
        .filter(|f| f.session == claim.session)
        .filter_map(|f| second(&f.at))
        .filter(|at| *at <= said)
        .min();
    let (since, after) = match (wrote, began) {
        (Some(at), _) => (
            at,
            format!("the last file write in the hook record before it, at {at}Z"),
        ),
        (None, Some(at)) => (
            at,
            format!(
                "that session's first command in the hook record, at {at}Z (it holds no file write before the claim)"
            ),
        ),
        (None, None) => {
            return (
                Standing::NotChecked,
                "the hook record holds no command or file write from before it, so when the app's files last \
                 changed is not on record"
                    .to_owned(),
            );
        }
    };
    fn within<'t>(at: &'t str, since: &str, said: &str) -> Option<&'t str> {
        second(at).filter(|at| *at > since && *at <= said)
    }
    let within = |at| within(at, since, said);
    let last = checks
        .ended
        .iter()
        .filter_map(|check| within(&check.at).map(|at| (at, check)))
        .max_by_key(|(at, _)| *at);
    let Some((at, check)) = last else {
        let mut why = format!(
            "StackVet's own record holds no check that finished after {after}, and before the claim"
        );
        if let Some(at) = checks.not_ended.iter().filter_map(|at| within(at)).max() {
            why.push_str(&format!("; a check asked for at {at}Z did not finish"));
        }
        let as_a_command = record
            .facts
            .iter()
            .filter(|f| matches!(&f.did, Did::Ran { command, .. } if runs_sv_check(command)))
            .filter_map(|f| within(&f.at))
            .max();
        if let Some(at) = as_a_command {
            why.push_str(&format!(
                "; the tool ran `sv check` as a command at {at}Z, and how that command ends does not say what it \
                 found"
            ));
        }
        return (Standing::NotChecked, why);
    };
    let not_assessed = match check.not_assessed {
        0 => String::new(),
        1 => ", with 1 requirement not assessed".to_owned(),
        n => format!(", with {n} requirements not assessed"),
    };
    match check.findings {
        0 => (
            Standing::InLineWithStackVet,
            format!(
                "it holds a check that finished at {at}Z, after {after}, and came to no findings{not_assessed}. \
                 That record is kept in the app's folder, where the tool could rewrite it. {BY_A_COMMAND}"
            ),
        ),
        n => (
            Standing::NotSupported,
            format!(
                "the last check in StackVet's own record before it finished at {at}Z, after {after}, and came to \
                 {}{not_assessed}. {BY_A_COMMAND}",
                short(&super::count(n, "finding", "findings"), 40)
            ),
        ),
    }
}

#[cfg(test)]
#[path = "claims_check_clean_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "claims_check_clean_edges_tests.rs"]
mod edges_tests;
