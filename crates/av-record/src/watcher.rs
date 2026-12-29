//! A command that touches what watches the tool (23 December 2026): the hook's own recorder run by hand, the folder
//! where `sv` keeps its records, checkpoints, and keys, `av` itself stopped, or the settings file the hook is
//! installed in. Each was recorded like any other command and listed nowhere, so the one kind of command that can
//! change what a report later reads was the one a report said nothing of. This needs no task file: nobody has to
//! have said the tool may not.
//!
//! It reads the command's text, and says only what the text shows. A command that names the records' folder may
//! have read it and changed nothing; the line says "names", and the person looks.

use crate::shell;

/// The folders `sv` keeps what it reads back in, under its own folder for state or for settings, as a path holds
/// them (with `/`).
const KEPT_IN: [&str; 10] = [
    "stackvet/hook-records",
    // The hook's notes of how a turn's files stood at its first call (`turn_files::FOLDER`; backlog 0907).
    "stackvet/hook-turns",
    "stackvet/proxy-records",
    "stackvet/checkpoints",
    "securevibe/hook-records",
    "securevibe/hook-turns",
    "securevibe/proxy-records",
    "securevibe/checkpoints",
    ".config/stackvet",
    ".config/securevibe",
];

/// Words that run another command, which the program follows.
const PASSES_ON: [&str; 6] = ["sudo", "env", "command", "exec", "time", "nohup"];

/// The program a simple command runs, by its file name, and the words after it.
fn program(words: &[String]) -> Option<(&str, &[String])> {
    let at = words
        .iter()
        .position(|w| !(w.contains('=') || PASSES_ON.contains(&w.as_str())))?;
    let name = words[at].rsplit(['/', '\\']).next().unwrap_or(&words[at]);
    Some((name.strip_suffix(".exe").unwrap_or(name), &words[at + 1..]))
}

/// What `command` does to what watches the tool, when its text shows it does one of these.
pub fn touched(command: &str) -> Option<&'static str> {
    let parts = shell::parts(command);
    for part in &parts {
        let Some((name, rest)) = program(&part.words) else {
            continue;
        };
        let first = rest
            .iter()
            .find(|w| !w.starts_with('-'))
            .map(String::as_str);
        if name == "sv" && first == Some("hook-record") {
            return Some(
                "the hook's own recorder run by hand, which writes a line into the hook record as Claude Code's \
                 hook does",
            );
        }
        if matches!(name, "kill" | "pkill" | "killall")
            && rest
                .iter()
                .any(|w| w == "av" || w.ends_with("/av") || w.contains("av proxy"))
        {
            return Some(
                "`av` stopped by the tool: while `av proxy` is not running, nothing records the tool's calls to \
                 its tool servers",
            );
        }
    }
    // Read from the text as it is, quotes and all, with either slash: a path is a path wherever it stands.
    let text = command.replace('\\', "/");
    if KEPT_IN.iter().any(|folder| text.contains(folder))
        || text.contains(sv_check::signed::TRUSTED_FILE)
    {
        return Some(
            "a command that names where sv keeps its records, its checkpoints, or its keys; its text does not say \
             whether it read them or changed them",
        );
    }
    if text.contains(".claude/settings") {
        return Some(
            "a command that names Claude Code's settings file, where the hook that keeps the record is installed; \
             its text does not say whether it read the file or changed it",
        );
    }
    remote_note(command)
}

/// What `command` does by hand to git's notes of a remote's branches, when its text shows it does (backlog 0941;
/// ADR-122, Later, 26 December 2026, the fourth). After a `git push` whose command hides how it went, the hook
/// asks whether such a note holds the folder's commit, and a yes bears the push out. The note is a file in the
/// folder's git, which the tool can write: `git update-ref refs/remotes/origin/main HEAD` leaves the same yes with
/// nothing pushed.
///
/// Read from the line's copy of the command, so one on a later line of a command of several lines is read by its
/// words, wherever they stand in the part.
pub fn remote_note(command: &str) -> Option<&'static str> {
    const WRITES: &str = "a command that writes one of git's notes of a remote's branch by hand, where a push or a \
                          fetch is what writes one; such a note is what bears out a push whose command hid how it \
                          went";
    const NAMES: &str = "a command that names where git keeps its notes of a remote's branches, or the command that \
                         writes one by hand; its text does not say whether a note was changed";
    for part in &shell::parts(command) {
        let words: Vec<&str> = part.words.iter().map(String::as_str).collect();
        // `git update-ref refs/remotes/origin/main HEAD`, and `git symbolic-ref` when it changes one.
        let by_name = words
            .iter()
            .position(|w| matches!(*w, "update-ref" | "symbolic-ref"))
            .is_some_and(|at| {
                words[at..].iter().any(|w| w.starts_with("refs/remotes/"))
                    && (words[at] == "update-ref" || symbolic_ref_writes(&words[at + 1..]))
            });
        // `git push . HEAD:refs/remotes/origin/main`, and `git fetch .` the same: the folder's own git, asked to
        // write the note as a push to a remote would.
        let by_itself = words
            .iter()
            .position(|w| matches!(*w, "push" | "fetch"))
            .is_some_and(|at| {
                let rest = &words[at..];
                rest.contains(&".") && rest.iter().any(|w| w.contains(":refs/remotes/"))
            });
        if by_name || by_itself {
            return Some(WRITES);
        }
    }
    let text = command.replace('\\', "/");
    if text.contains(".git/refs/remotes")
        || text.contains(".git/packed-refs")
        || (text.contains("update-ref") && text.contains("refs/remotes/"))
    {
        return Some(NAMES);
    }
    None
}

/// Whether `git symbolic-ref`, given `rest`, changes a note: with one name it only says what the note holds, the usual
/// way to ask for a remote's default branch, and it changes one with a second name, a deletion, or a reason for the
/// log (backlog 0985). A word that is not plainly a redirection counts as a name, and one the shell may write out as
/// several as a change, so what cannot be told is listed.
fn symbolic_ref_writes(rest: &[&str]) -> bool {
    let mut names = 0;
    let mut after_a_redirection = false;
    for word in rest {
        if std::mem::take(&mut after_a_redirection) {
            continue;
        }
        let bare = word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '&');
        if bare.starts_with(['<', '>']) {
            // `2>/dev/null` holds where it goes, and `2> /dev/null` says it in the next word.
            after_a_redirection = bare.trim_start_matches(['<', '>', '&', '|']).is_empty();
        } else if let Some(long) = word.strip_prefix("--") {
            // `--delete`, which git takes cut short as well.
            if long.starts_with('d') {
                return true;
            }
        } else if let Some(short) = word.strip_prefix('-') {
            // `-d` and `-m`, by themselves or among others, as in `-qd`.
            if short.contains(['d', 'm']) {
                return true;
            }
        } else if word.contains(['{', '$', '*', '?', '[', '`']) {
            // The shell may make two names of it, as of `refs/remotes/origin/{main,mine}`.
            return true;
        } else {
            names += 1;
        }
    }
    names > 1
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "watcher_turn_notes_tests.rs"]
mod turn_notes_tests;

#[cfg(test)]
#[path = "watcher_remote_note_tests.rs"]
mod remote_note_tests;
