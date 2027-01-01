//! A key committed and later taken out, still in git's history (backlog 0890; ADR-172).
//!
//! `secrets.rs` reads the app's files as they are now, and `config.secrets-file-committed` asks whether a file whose
//! job is to hold keys was ever committed. A key pasted into `settings.py`, committed, and taken out in the next commit
//! is in neither, and everyone with a copy of the repository can still read it. This runs the same credential rules
//! over the lines each commit added.
//!
//! It only ever reports. A clean result names no requirement, so none is credited by it: what it does not read (lines a
//! merge added, a key in a shape no rule knows, a history kept elsewhere) would make that credit say more than was seen.

use crate::config::ConfigReport;
use crate::finding::{Finding, Location, Reported, Severity};
use crate::git::history::{Added, LIMITS, Limits, Read, added_lines};
use crate::secrets::{SecretRules, scan_placed};
use std::collections::{HashMap, HashSet};
use sv_scan::ecosystems::{EDITOR_DIRS, SKIP_DIRS};
use sv_scan::files::Listing;

pub const RULE: &str = "config.key-in-history";

/// A credential a commit added, and where: the oldest place it was seen.
struct Seen {
    /// What the credential rule says of it. The value itself is the key of the map this is in, and leaves this module
    /// only as the finding's masked form (`Secret::redact`).
    finding: Finding,
    commit: String,
    file: String,
    line: usize,
    /// Where it stands among the lines the commit added to the file, which puts two on one line in order.
    at: usize,
}

/// Where the same value stands in the app's files now.
enum Now {
    /// In a file git tracks, where the scan of the app's files reports it already.
    Reported,
    /// In this file, which git does not track or the scan does not report it in: a key moved, and not changed.
    In(String),
}

pub(crate) fn check(listing: &Listing, rules: &SecretRules, report: &mut ConfigReport) {
    check_within(listing, rules, LIMITS, report);
}

fn check_within(listing: &Listing, rules: &SecretRules, limits: Limits, report: &mut ConfigReport) {
    let app_dir = listing.root.as_path();
    let mut not_assessed = |why: &str| {
        report.not_assessed.skip(
            RULE,
            format!("{why} So `sv` cannot say whether a key was committed and later taken out."),
        );
    };
    if crate::config::repository_root(app_dir).is_none() {
        return not_assessed(
            "This folder is not a git repository, so there is no history to read.",
        );
    }
    if rules.is_empty() {
        return not_assessed("`sv`'s own rules for finding credentials could not be read.");
    }
    let mut seen: HashMap<String, Seen> = HashMap::new();
    let read = added_lines(
        app_dir,
        limits,
        &|file| is_read(listing, file),
        &mut |added| look(rules, added, &mut seen),
    );
    let now = where_now(listing, rules, &seen);
    let short = match read {
        None => Some(match crate::git::not_asked(app_dir) {
            Some(why) => format!("This repository's history was not read: {why}."),
            None => "git could not read this repository's whole history.".to_owned(),
        }),
        Some(Read { cut: true, commits }) => Some(format!(
            "Only the newest {commits} commit(s) were read, as this history is longer than `sv` reads in one run."
        )),
        Some(_) if crate::git::is_shallow(app_dir) != Some(false) => Some(
            "This repository holds only its most recent commits (a shallow copy); `git fetch --unshallow` brings the \
             rest."
                .to_owned(),
        ),
        Some(_) => None,
    };
    let mut all: Vec<(&String, &Seen)> = seen.iter().collect();
    all.sort_by(|(_, a), (_, b)| {
        (&a.file, a.line, &a.commit, a.at).cmp(&(&b.file, b.line, &b.commit, b.at))
    });
    // Two of one kind on one line would read the same, and a finding here is known by its title: answering for one of
    // them would answer for both. Numbered among all that were seen, so that one put right leaves the other's as it is.
    let mut on_line: HashMap<(&str, &str, usize, &str), usize> = HashMap::new();
    let mut held: Vec<(&Seen, usize, Option<&str>)> = Vec::new();
    for (value, seen) in all {
        let title = seen.finding.title.as_str();
        let number = on_line
            .entry((&seen.commit, &seen.file, seen.line, title))
            .or_default();
        *number += 1;
        match now.get(value.as_str()) {
            Some(Now::Reported) => {}
            Some(Now::In(file)) => held.push((seen, *number, Some(file.as_str()))),
            None => held.push((seen, *number, None)),
        }
    }
    held.sort_by_key(|(seen, ..)| seen.finding.severity);
    if held.is_empty() {
        match (short, read) {
            (Some(why), _) => not_assessed(&why),
            (None, Some(Read { commits, .. })) if commits > 0 => {
                report.passed.push(crate::Verified::new(
                    RULE,
                    &[],
                    format!(
                        "the lines added in {commits} commit(s), on every branch and tag: no credential in them that is \
                         gone from the app's files, in the shapes `sv` knows"
                    ),
                ));
            }
            _ => not_assessed(
                "Nothing in this folder has been committed yet, so there is no history to read.",
            ),
        }
        return;
    }
    for (seen, number, now) in held {
        report
            .findings
            .push(finding(rules, seen, number, now, short.as_deref()));
    }
}

/// Whether the lines a commit added to `file` are this check's to read: not a file whose whole job is holding keys,
/// which `config.secrets-file-committed` answers for, and not installed or built code, which no check here reads.
fn is_read(listing: &Listing, file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let installed = file
        .split('/')
        .any(|part| SKIP_DIRS.contains(&part) && !EDITOR_DIRS.contains(&part));
    !installed
        && !crate::config::is_secret_file(name)
        && !listing
            .skipped
            .iter()
            .any(|(folder, _)| file.starts_with(&format!("{folder}/")))
}

/// Puts each credential in `added` into `seen`. Commits come newest first, so a value met again is given the older
/// place: the commit it arrived in.
fn look(rules: &SecretRules, added: &Added, seen: &mut HashMap<String, Seen>) {
    for (finding, value) in scan_placed(rules, &added.file, &added.text) {
        // A stock password in an old commit says nothing of the one in use, and a sentence under a password's name is
        // most often a message; neither is worth sending somebody into the history for.
        if finding.severity >= Severity::Low
            || rules.only_reports(&finding.rule_id)
            || finding.is_test_information()
        {
            continue;
        }
        let line = added.numbers.get(finding.location.line.saturating_sub(1));
        seen.insert(
            added.text[value.clone()].to_owned(),
            Seen {
                commit: added.commit.clone(),
                file: added.file.clone(),
                line: line.copied().unwrap_or(0),
                at: value.start,
                finding,
            },
        );
    }
}

/// Which of the values in `seen` the app's files hold now.
fn where_now<'v>(
    listing: &Listing,
    rules: &SecretRules,
    seen: &'v HashMap<String, Seen>,
) -> HashMap<&'v str, Now> {
    let mut now = HashMap::new();
    if seen.is_empty() {
        return now;
    }
    let tracked: HashSet<String> = crate::git::ls_files(&listing.root)
        .unwrap_or_default()
        .into_iter()
        .collect();
    for entry in &listing.files {
        let relative = entry.relative.as_str();
        let text = entry.read_text();
        let held: Vec<&str> = seen
            .keys()
            .map(String::as_str)
            .filter(|value| match &text {
                Ok(text) => text.contains(value),
                Err(_) => entry.mentions(value).unwrap_or(false),
            })
            .collect();
        // Scanned only where one of them stands, which is in few of an app's files.
        let reported: HashSet<&str> = match &text {
            Ok(text) if !held.is_empty() && tracked.contains(relative) => {
                scan_placed(rules, relative, text)
                    .into_iter()
                    .map(|(_, value)| &text[value])
                    .collect()
            }
            _ => HashSet::new(),
        };
        for value in held {
            if reported.contains(value) {
                now.insert(value, Now::Reported);
            } else {
                now.entry(value)
                    .or_insert_with(|| Now::In(relative.to_owned()));
            }
        }
    }
    now
}

#[track_caller]
fn finding(
    rules: &SecretRules,
    seen: &Seen,
    number: usize,
    now: Option<&str>,
    short: Option<&str>,
) -> Finding {
    let quote = |text: &str| crate::ai_tool::quote(rules, text);
    let commit = &seen.commit[..seen.commit.len().min(8)];
    let (file, line) = (quote(&seen.file), seen.line);
    let which = match number {
        1 => String::new(),
        _ => format!(", number {number} on it"),
    };
    let whether_changed = match now {
        Some(now) => format!(
            "The same value is in `{}` now, so it looks as if it was moved and never changed.",
            quote(now)
        ),
        None => {
            "It is in none of the app's files `sv` read now, and `sv` cannot tell whether it has been changed."
                .to_owned()
        }
    };
    let short = short
        .map(|why| format!(" {why} There may be others `sv` did not reach."))
        .unwrap_or_default();
    let mut finding = crate::finding::found(Reported {
        rule_id: RULE.into(),
        title: format!(
            "Still in git's history, from commit {commit}: {} (`{file}`, line {line}{which})",
            seen.finding.title
        ),
        severity: seen.finding.severity,
        confidence: seen.finding.confidence,
        // The history, and not the file: the line is the file's as the commit left it, and a report that showed that
        // line of the file as it is now would show something else.
        location: Location {
            file: ".git".to_owned(),
            line: 1,
        },
        secret: seen.finding.secret.clone(),
        requirement_ids: vec!["V13.3.1".into()],
        cwe: vec!["CWE-540".into(), "CWE-798".into()],
        description: format!(
            "Commit {commit} added it to line {line} of `{file}`. {whether_changed} Every commit that held it still \
             does, in this folder and in every copy of the repository.{short}"
        ),
        impact: "Anyone who has, or ever had, a copy of the repository (a clone, a fork, a backup, the hosting \
                 service) can read it there and use it, for as long as it works. Taking it out of the file did not \
                 take it out of the commits."
            .into(),
        fix: format!(
            "Change the credential, if you have not since: that is what protects you, and it is enough on its own. \
             {} If you have changed it, record that with `sv review`. Taking it out of the history as well means \
             rewriting the history, which every copy of the repository then has to take up; only do that with \
             someone experienced, and never instead of changing the credential.",
            seen.finding.fix
        ),
    });
    finding.marked_test_code = seen.finding.in_test_code();
    finding
}

#[cfg(test)]
#[path = "key_in_history_tests.rs"]
mod tests;
