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
    None
}

#[cfg(test)]
#[path = "watcher_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "watcher_turn_notes_tests.rs"]
mod turn_notes_tests;
