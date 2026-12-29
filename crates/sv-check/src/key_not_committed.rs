//! A key in a file git ignores and no commit holds: still a finding, in words that are true of it (backlog 0994).
//!
//! `secrets.rs` says of every key that it is "kept in the app's code, where anyone who can read the code, or its history,
//! can use it", and the go-live checklist says to take it out of the code. Of a signing key in a folder `.gitignore`
//! names, never committed, neither is true, and there was no honest way to do what the line asked. The finding stays, as
//! bad as it was and against the same requirements: V13.3.1 asks for a place made to keep secrets, and a file beside the
//! app is not one. Only its words change.
//!
//! The words are the milder ones, so they are used only when git shows both halves. No repository, one git could not
//! read, a shallow copy, a file git tracks or would add next, and a file any commit holds each keep the words there were.
//! What is shown is about the file: a key that was committed in another file first is `key_in_history`'s to report.

use crate::finding::{Finding, KEY_ONLY_ON_THIS_COMPUTER, Severity};
use crate::secrets::SecretRules;
use std::collections::HashSet;
use std::path::Path;

/// How many files git is asked about at once, so that their names fit on one command line.
const AT_ONCE: usize = 100;

/// Puts the true words on each finding of a key whose file git ignores and no commit holds.
pub fn say_so(app_dir: &Path, rules: &SecretRules, findings: &mut [Finding]) {
    // A stock password, a sentence under a password's name, and a test's own value each have words of their own, which
    // claim less.
    let is_a_key = |f: &Finding| {
        f.rule_id.starts_with("secrets.")
            && f.severity < Severity::Low
            && !rules.only_reports(&f.rule_id)
            && !f.is_test_information()
    };
    let mut files: Vec<String> = findings
        .iter()
        .filter(|f| is_a_key(f))
        .map(|f| f.location.file.clone())
        .collect();
    files.sort();
    files.dedup();
    if files.is_empty() || crate::config::repository_root(app_dir).is_none() {
        return;
    }
    let here = only_here(app_dir, &files);
    for f in findings.iter_mut() {
        if is_a_key(f) && here.contains(&f.location.file) {
            reword(f);
        }
    }
}

/// Which of `files` git ignores and no commit holds. One that git could not be asked about is not among them.
fn only_here(app_dir: &Path, files: &[String]) -> HashSet<String> {
    let mut here = HashSet::new();
    for some in files.chunks(AT_ONCE) {
        let ignored = crate::git::ignored(app_dir, some).unwrap_or_default();
        if ignored.is_empty() {
            continue;
        }
        if crate::git::is_shallow(app_dir) != Some(false) {
            return HashSet::new();
        }
        let Some(committed) = crate::git::in_some_commit(app_dir, &ignored) else {
            continue;
        };
        here.extend(ignored.into_iter().filter(|f| !committed.contains(f)));
    }
    here
}

fn reword(f: &mut Finding) {
    let what = f
        .description
        .split_inclusive(". ")
        .next()
        .unwrap_or_default()
        .trim_end()
        .replace("in the code itself", "in this file");
    f.description = format!(
        "{what} git ignores this file, and no commit here holds it, so the key is on this computer and in no copy of \
         the repository: a clone, and a check that runs on one, do not see it. It still matters. Anything that runs as \
         you can read it, and a copy of the folder, a backup, or a container image built from it takes it along."
    );
    f.fix = format!(
        "{KEY_ONLY_ON_THIS_COMPUTER}: git ignores it and no commit here holds it, so the repository does not carry it, \
         but a copied folder, a backup, or a container image can. Name it in `.dockerignore` if you build images, and let \
         only your own account read it. If this is not the one file where the app keeps its keys, move the key there. If \
         the key was ever committed in another file, sent to anyone, or pasted anywhere, replace it as well: {}",
        f.fix
    );
}

#[cfg(test)]
#[path = "key_not_committed_tests.rs"]
mod tests;
