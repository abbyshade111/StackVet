//! Which commits the hook's record shows a command of the tool's made (backlog 0906; ADR-122, Later, 24 December
//! 2026), so whose commit it was does not rest only on the commit's message, which is the tool's own word.
//!
//! The hook notes the commit the app's folder stands at before a command that commits, and again after it
//! (`hook_record::note_head`). Neither note says what the command did. Set side by side they do: a commit the folder
//! stands at after the command, and did not before, came while the command ran. That is taken as the command's own
//! only when nothing else the command asks of git could have brought it there, which is read from the command the
//! line keeps (`only_commit_moves`), and only when git agrees the commit was made on top of the earlier one or in its
//! place (`sv_check::git::changes::since_with`).
//!
//! What this cannot see, and so can get wrong: a program the command runs that itself moves the branch (a script, a
//! `make` target, one of git's own hooks), and a person who commits in the same folder while the tool's command
//! runs. A record is a file on the person's computer: lines taken out of it make a commit read as it did before
//! (by its message), and nothing here makes a commit read as a person's.

use crate::hook_record;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// What a command may ask of git beside `commit` and still leave the commit as the only way the branch moved: none
/// of these puts the app's folder on a commit somebody else made. Anything not here (`pull`, `merge`, `rebase`,
/// `reset`, `checkout`, `switch`, `cherry-pick`, `revert`, `am`, an alias) is taken as able to.
const LEAVES_THE_BRANCH: [&str; 21] = [
    "add",
    "blame",
    "branch",
    "commit",
    "config",
    "describe",
    "diff",
    "fetch",
    "grep",
    "init",
    "log",
    "ls-files",
    "mv",
    "push",
    "remote",
    "restore",
    "rev-parse",
    "rm",
    "show",
    "status",
    "tag",
];

/// A program that runs commands this reader is not shown: a shell given a script, or `eval`.
const RUNS_WHAT_IS_NOT_SHOWN: [&str; 9] = [
    "bash", "sh", "zsh", "dash", "eval", "source", ".", "xargs", "pwsh",
];

/// Whether the hook cut `command` short when it wrote it (`sv_check::text::cut_with_count`): what was cut could hold
/// anything.
fn was_cut(command: &str) -> bool {
    command.ends_with(" more characters)") && command.contains("… (")
}

/// Whether `commit` is the only thing `command` asks of git that can move the branch the app's folder is on, as far
/// as the line shows. Read as a shell takes it (`crate::shell`). Strict on purpose: `git` anywhere in a part, and
/// not only as its command, is read as git being run, and a word that could not be judged refuses the whole line.
/// Every `git` in a part is read, not only the first: the line keeps a command of several lines on one, so `git
/// add -A`, `git pull`, and `git commit` on three lines reach this as one part (backlog 0942).
pub(crate) fn only_commit_moves(command: &str) -> bool {
    if was_cut(command) {
        return false;
    }
    crate::shell::parts(command).iter().all(|part| {
        let words: Vec<&str> = part.words.iter().map(String::as_str).collect();
        let name =
            |word: &str| -> String { word.rsplit(['/', '\\']).next().unwrap_or(word).to_owned() };
        if words
            .iter()
            .any(|w| RUNS_WHAT_IS_NOT_SHOWN.contains(&name(w).as_str()))
        {
            return false;
        }
        (0..words.len())
            .filter(|at| name(words[*at]) == "git")
            .all(|git| {
                let mut rest = words[git + 1..].iter();
                let verb = loop {
                    match rest.next() {
                        // An option of git's own that takes a value, and its value.
                        Some(&("-C" | "-c")) => {
                            rest.next();
                        }
                        Some(word) if word.starts_with('-') => {}
                        other => break other.copied(),
                    }
                };
                verb.is_some_and(|verb| LEAVES_THE_BRANCH.contains(&verb))
            })
    })
}

/// From a record's bytes: for each commit the app's folder stood at after a command of the tool's that commits, and
/// did not before it, the commit it stood at before. Only for a command that `only_commit_moves`.
pub(crate) fn noted_in(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut noted = BTreeMap::new();
    // The call a line belongs to: the session, the helper, the tool, and the fingerprint of what it was given, as
    // the line before a call and the line after it both hold them.
    let mut begun: BTreeMap<(String, String, String, String), String> = BTreeMap::new();
    for line in String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
    {
        let text = |name: &str| line[name].as_str().unwrap_or_default().to_owned();
        let key = (
            text("session"),
            text(hook_record::HELPER),
            text("tool"),
            text("print"),
        );
        if hook_record::goes_to_commit(&line) {
            // A line with no note takes an earlier call's note away: it is not this call's.
            match hook_record::head_before_of(&line) {
                Some(before) => begun.insert(key, before),
                None => begun.remove(&key),
            };
        } else if hook_record::commits(&line) {
            let before = begun.remove(&key);
            if let (Some(before), Some(after), Some(command)) = (
                before,
                hook_record::head_of(&line),
                line["command"].as_str(),
            ) && before != after
                && !hook_record::left_running_of(&line)
                && only_commit_moves(command)
            {
                noted.insert(after, before);
            }
        }
    }
    noted
}

/// As `noted_in`, for the record of the app at `app_dir`; empty when there is no record. Read only for a report the
/// person asked to read the record for: the consent `hook_record::read_for` is under holds here too.
pub fn noted_for(app_dir: &Path) -> BTreeMap<String, String> {
    hook_record::bytes_for(app_dir)
        .map(|bytes| noted_in(&bytes))
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "whose_commit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "whose_commit_edges_tests.rs"]
mod edges_tests;
