//! Keys in what the next commit would add, looked for before it is made (backlog 1095; ADR-195).
//!
//! `key_in_history` runs the credential rules over the lines each commit added, once it is too late to keep a key out of
//! the history. This runs them over the lines the next commit would add, for a git hook to stop on. It is no check of the
//! app: it goes in no report and credits no requirement, since a hook is skipped with one option.

use crate::ai_tool::quote;
use crate::config::{
    CREDENTIAL_WHEN_A_LINE_SAYS, credential_line, is_secret_file, repository_root,
};
use crate::finding::Severity;
use crate::git::history::{Added, LIMITS, Limits, Read, staged_lines};
use crate::secrets::{SecretRules, scan_placed};
use std::path::Path;
use sv_scan::ecosystems::{EDITOR_DIRS, SKIP_DIRS};

/// A key the commit would add, in words: nothing here holds the key itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The file, named from the repository's top, with any key in its name cut and on one line.
    pub file: String,
    /// The line, in the version that would be committed. `None` for a file whose whole job is holding keys.
    pub line: Option<usize>,
    /// What it is, and the key's first characters and length.
    pub what: String,
}

/// What came of looking.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Staged {
    pub found: Vec<Found>,
    /// Files with lines added that were read.
    pub files: usize,
    /// Keys the last commit already holds in the same file, so this commit does not add them.
    pub held_before: usize,
    /// What was not looked at, or not whole, each as a file or a folder and why.
    pub not_read: Vec<String>,
}

/// Looks for keys in what the next commit of the repository `app_dir` is in would add. `Err` says why nothing, or not
/// all, could be looked at, when that is not about one file.
pub fn look(app_dir: &Path, rules: &SecretRules) -> Result<Staged, String> {
    look_within(app_dir, rules, LIMITS)
}

fn look_within(app_dir: &Path, rules: &SecretRules, limits: Limits) -> Result<Staged, String> {
    if repository_root(app_dir).is_none() {
        return Err("this folder is not in a git repository".to_owned());
    }
    if rules.is_empty() {
        return Err("`sv`'s own rules for finding credentials could not be read".to_owned());
    }
    let mut staged = Staged::default();
    // Keys found, each with the value, which goes no further than the question whether the last commit holds it.
    let mut held: Vec<(String, Found, String)> = Vec::new();
    let read = staged_lines(app_dir, limits, &|_| true, &mut |added| {
        of_file(app_dir, rules, added, &mut staged, &mut held);
    });
    for (file, found, value) in held {
        let before = crate::git::in_last_commit(app_dir, &file);
        if before.is_some_and(|before| String::from_utf8_lossy(&before).contains(&value)) {
            staged.held_before += 1;
        } else {
            staged.found.push(found);
        }
    }
    match read {
        None => match crate::git::not_asked(app_dir) {
            Some(why) => Err(why),
            None => Err("git could not say what the commit would add".to_owned()),
        },
        Some(Read { cut: true, .. }) => {
            staged.not_read.push(
                "the rest of this commit, which adds more than `sv` reads in one run".to_owned(),
            );
            Ok(staged)
        }
        Some(_) => Ok(staged),
    }
}

fn of_file(
    app_dir: &Path,
    rules: &SecretRules,
    added: &Added,
    staged: &mut Staged,
    held: &mut Vec<(String, Found, String)>,
) {
    let shown = quote(rules, &added.file);
    let installed = added
        .file
        .split('/')
        .position(|part| SKIP_DIRS.contains(&part) && !EDITOR_DIRS.contains(&part));
    if let Some(at) = installed {
        let folder: Vec<&str> = added.file.split('/').take(at + 1).collect();
        let said = format!(
            "`{}/`: installed or built code, which `sv` does not read",
            quote(rules, &folder.join("/"))
        );
        if !staged.not_read.contains(&said) {
            staged.not_read.push(said);
        }
        return;
    }
    if added.passed_over > 0 {
        staged.not_read.push(format!(
            "`{shown}`: it holds something other than text, or a line too long to read"
        ));
    }
    if !added.text.is_empty() {
        staged.files += 1;
    }
    let name = added.file.rsplit('/').next().unwrap_or(&added.file);
    if is_secret_file(name) {
        let when_a_line_says = CREDENTIAL_WHEN_A_LINE_SAYS.contains(&name);
        let holds_one = !when_a_line_says || credential_line(name, &added.text).is_some();
        // One the last commit has is `config.secrets-file-committed`'s to report; a key new in it is found below.
        if holds_one && crate::git::in_last_commit(app_dir, &added.file).is_none() {
            staged.found.push(Found {
                file: shown,
                line: None,
                what: "a file for holding keys and passwords".to_owned(),
            });
            return;
        }
    }
    for (finding, value) in scan_placed(rules, &added.file, &added.text) {
        // The same are left out as in the history: a stock password, a sentence under a password's name, and made-up
        // words in a test.
        if finding.severity >= Severity::Low
            || rules.only_reports(&finding.rule_id)
            || finding.is_test_information()
        {
            continue;
        }
        let line = added.numbers.get(finding.location.line.saturating_sub(1));
        let secret = match &finding.secret {
            Some(secret) => format!(": {}", secret.as_str()),
            None => String::new(),
        };
        held.push((
            added.file.clone(),
            Found {
                file: shown.clone(),
                line: line.copied(),
                what: format!("{}{secret}", quote(rules, &finding.title)),
            },
            added.text[value].to_owned(),
        ));
    }
}

#[cfg(test)]
#[path = "staged_tests.rs"]
mod tests;
