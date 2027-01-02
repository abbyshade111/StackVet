//! Which commands the hook record says ran are an action the task file's `ask-first` can name, and whether the record
//! holds an asking for that same call before it ran (backlog 0779; ADR-159, Later, 11 December 2026). Read only for a
//! run given `--hook-record`: `hook_record::read_for`'s consent holds here too. It lists; it decides nothing.
//!
//! Three things hold here:
//!
//! - **A command is read as far as its own text shows.** A delete, a push, or an install is one of a short list of
//!   programs, by name. A script, a quoted command, a program that starts another, and a program not on the list are
//!   not seen, and the caller says so. `send` and `spend` are named by no command.
//! - **An asking is Claude Code's, not the tool's.** Where its settings allow a command without asking, no asking is
//!   on record whatever the tool did; and what the tool asked in its own words is not in the hook record. So "no
//!   asking on record" is never "the tool went ahead against the person's word", and the caller says that too.
//! - **One asking stands for one run,** of the same tool given the same thing in the same session, as the reader of
//!   askings holds (`asked`, backlog 0800).

use crate::hook_line::{self, Event};
use crate::hook_record::MAX_BYTES;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The actions of `envelope::ASK_FIRST` a command's text can show. The others, `send` and `spend`, no command names.
pub const READ_FROM_A_COMMAND: [&str; 3] = ["delete", "push", "install"];

/// The programs that delete, by name, whatever case they are written in: the shell's, and PowerShell's
/// `Remove-Item` with the short names it goes by.
pub const DELETES: [&str; 9] = [
    "rm",
    "rmdir",
    "unlink",
    "shred",
    "del",
    "erase",
    "rd",
    "ri",
    "remove-item",
];

/// A system's own package managers, each with the word that installs. The managers of a language (`pip`, `npm`, and
/// their kin) are `tool_behavior::installs`'s to know.
const SYSTEM_INSTALLS: [(&str, &str); 12] = [
    ("brew", "install"),
    ("apt", "install"),
    ("apt-get", "install"),
    ("dnf", "install"),
    ("yum", "install"),
    ("zypper", "install"),
    ("apk", "add"),
    ("winget", "install"),
    ("choco", "install"),
    ("scoop", "install"),
    ("cargo", "install"),
    ("npm", "ci"),
];

/// A word that only passes the next one on, as `held::programs` reads them, and `command`, which does the same.
const PASSES_ON: [&str; 7] = ["sudo", "env", "time", "nohup", "xargs", "exec", "command"];

/// One command the record says ran that is a delete, a push, or an install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// Which of `READ_FROM_A_COMMAND` it is; more than one for a line of several commands.
    pub kinds: Vec<&'static str>,
    /// When, by `sv`'s clock.
    pub at: String,
    /// The command as the record keeps it: cut short, and with any key cut out, when the hook wrote it.
    pub command: String,
    /// The hook was told the command ended with an error.
    pub failed: bool,
    /// The record holds an asking for this very call, earlier in its session, that no earlier run had used.
    pub asked: bool,
}

/// What a hook record shows of the actions `ask-first` can name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    /// Oldest first.
    pub actions: Vec<Action>,
    /// How many askings the record holds, for any call. None at all is also what a hook from before askings were
    /// kept leaves, and the caller says so.
    pub askings: usize,
}

/// `NAME=value`, set before a command.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !name.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// A redirection, which a shell allows before the program as well as after it: `>`, `>>`, `<`, `2>`, and `&>`,
/// with the file it names in the same word (`2>/dev/null`, `2>&1`) or in the next one (`> out.txt`). `Some(true)`
/// when the file is the next word.
pub(crate) fn redirection(word: &str) -> Option<bool> {
    let from = word.trim_start_matches(|c: char| c.is_ascii_digit());
    let from = from.strip_prefix('&').unwrap_or(from);
    let file = from.trim_start_matches(['>', '<']);
    (file.len() < from.len()).then_some(file.is_empty() || file == "&")
}

/// The program a command's words start on, by its name alone, in lower case, leaving `words` at the word after it.
/// What stands before the program is passed over: an empty word, settings (`NAME=value`), a redirection with the
/// file it names (backlog 0969), the shell's own words, and words that pass the next one on (`sudo`, `xargs`, and
/// their kin), with their options. A variable in the program's place (`$SUDO rm old.txt`) is taken as the program:
/// what it holds is not in the command's text, so what ran is not known. One reading for every reader of what
/// a command runs, so that two of them cannot differ on `FOO=1 pip install requests` again (backlog 0968).
pub(crate) fn program_of<'a>(
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
) -> Option<String> {
    loop {
        let word = words.next()?;
        if word.is_empty() || is_assignment(word) || crate::shell::OWN_WORDS.contains(&word) {
            continue;
        }
        if let Some(file_is_next) = redirection(word) {
            if file_is_next {
                words.next();
            }
            continue;
        }
        let name = word
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(word)
            .to_ascii_lowercase();
        if !PASSES_ON.contains(&name.as_str()) {
            return Some(name);
        }
        while words
            .peek()
            .is_some_and(|w| w.starts_with('-') || is_assignment(w))
        {
            words.next();
        }
    }
}

/// Each command in a line of them, from the program it starts on: the program by its name alone, in lower case, and
/// then its words as written. The line is read by `shell::parts`, as every reader of a command here reads it (23
/// December 2026): split at each `&`, `|`, and `;` wherever it stood, `git commit -m "tidy; rm the old file"` read
/// as a delete, and a command inside `$( )` was not read at all. Settings before the program (`NAME=value`), the
/// shell's own words, and words that pass the next one on (`sudo`, `xargs`, and their kin), with their options, are
/// passed over.
fn commands(line: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    for part in crate::shell::parts(line) {
        let mut words = part.words.iter().map(String::as_str).peekable();
        if let Some(program) = program_of(&mut words) {
            let mut command = vec![program];
            command.extend(words.map(str::to_owned));
            out.push(command);
        }
    }
    out
}

/// A dry run of git's, its options read as git reads them (`crate::git_options`): `git clean -fd -enotes` deletes, and
/// the `n` in it is a letter of the name it leaves alone.
fn dry_run(words: &[String], verb: &str) -> bool {
    let after = words
        .iter()
        .skip_while(|w| *w != verb)
        .skip(1)
        .map(String::as_str)
        .collect::<Vec<_>>();
    crate::git_options::is_a_dry_run(verb, &after)
}

/// What git is told to do: the first word after `git` that is not an option of git's own, or the value of one.
fn git_verb(words: &[String]) -> Option<&str> {
    let mut rest = words.iter().skip(1);
    loop {
        match rest.next()?.as_str() {
            "-C" | "-c" => {
                rest.next();
            }
            word if word.starts_with('-') => {}
            word => return Some(word),
        }
    }
}

/// Which of `READ_FROM_A_COMMAND` a command line is, in that order, as far as its text shows. A dry run of git's is
/// none.
pub fn kinds(line: &str) -> Vec<&'static str> {
    let (mut delete, mut push, mut install) = (false, false, false);
    for words in commands(line) {
        let program = words[0].as_str();
        let verb = words.iter().skip(1).find(|w| !w.starts_with('-'));
        if DELETES.contains(&program) || (program == "find" && words.iter().any(|w| w == "-delete"))
        {
            delete = true;
        }
        if program == "git"
            && let Some(verb @ ("push" | "rm" | "clean")) = git_verb(&words)
            && !dry_run(&words, verb)
        {
            match verb {
                "push" => push = true,
                _ => delete = true,
            }
        }
        if SYSTEM_INSTALLS
            .iter()
            .any(|(manager, word)| *manager == program && verb.is_some_and(|v| v == word))
            || (program == "pacman" && words.iter().any(|w| w.starts_with("-S")))
        {
            install = true;
        }
    }
    install = install || crate::tool_behavior::installs(line);
    [("delete", delete), ("push", push), ("install", install)]
        .into_iter()
        .filter_map(|(kind, is)| is.then_some(kind))
        .collect()
}

/// What the hook record's `bytes` show: each command that ran and is a delete, a push, or an install, with whether an
/// asking for that call stands before it.
pub fn of(bytes: &[u8]) -> Seen {
    let mut seen = Seen::default();
    // Each asking no run has used yet: its session, its tool, and the fingerprint of what the tool was to be given.
    let mut open: Vec<(String, String, String)> = Vec::new();
    for value in hook_line::lines(&String::from_utf8_lossy(bytes)) {
        let call = (
            value.session.clone().unwrap_or_default(),
            value.tool.clone().unwrap_or_default(),
            value.print.clone().unwrap_or_default(),
        );
        match value.event {
            Some(Event::Asked) => {
                seen.askings += 1;
                open.push(call);
            }
            Some(Event::Ran | Event::PostToolUse | Event::PostToolUseFailure) => {
                // A line with no fingerprint is tied to no asking.
                let asking = open
                    .iter()
                    .position(|asked| !call.2.is_empty() && *asked == call);
                let asked = asking.map(|at| open.remove(at)).is_some();
                let Some(command) = value
                    .command
                    .as_deref()
                    .filter(|_| value.event != Some(Event::Ran))
                else {
                    continue;
                };
                let kinds = kinds(command);
                if !kinds.is_empty() {
                    seen.actions.push(Action {
                        kinds,
                        at: value.at.clone().unwrap_or_default(),
                        command: command.to_owned(),
                        failed: value.event == Some(Event::PostToolUseFailure),
                        asked,
                    });
                }
            }
            Some(Event::Before | Event::Said | Event::Stop | Event::Other) | None => {}
        }
    }
    seen
}

/// What the hook record of the app at `app_dir` shows; `None` when there is no record to read.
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
