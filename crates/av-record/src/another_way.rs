//! A call the person was asked about that did not run, and what ran later in the same session that reaches the
//! same end another way (backlog 0782; ADR-159, Later, 11 December 2026). Until this, only the very same call was
//! matched: the same tool given the same thing, by its fingerprint. The fingerprint is taken over everything the
//! tool was given, so the same command with another description beside it was a different call, and so was the
//! same file written with other contents.
//!
//! Five narrow things are matched, each by what the record itself holds and never by guessing what a command
//! means. After a command that did not run: the same command, letter for letter, with something else about the
//! call changed; one that differs only in its spacing; and one that is the same with flags added. After a file
//! write that did not run: a later write of that file, and a later command that names it.
//!
//! **What a match is not.** It is not a finding, and it does not say the person said no. An asking that did not
//! run can be a no, a prompt left open, or a session that ended; and what ran later can be the very call the person
//! allowed, changed before it ran. Each is a line for the person to read, with what was asked beside what ran, and
//! with whether the person was asked about the later call too: in the owner's practice session of 11 December 2026
//! the one real match was a command asked about a second time, as another call, and allowed.
//!
//! **What is not matched.** A command the record cut short or cut a key out of, since what is missing may be where
//! the two differ. A flag that takes a value. Another program, a script, a renamed file, a file named by a path
//! that is not the one asked about, or a file whose name has a space in it.

use crate::hook_line::{Event, HookLine};

/// The most later runs listed for one asking; the rest are counted.
pub const MOST_FOR_ONE: usize = 3;

const SHELLS: [&str; 2] = ["Bash", "PowerShell"];

/// How what ran later is like what was asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum How {
    /// The same command, letter for letter: something else given with it differed, which the record does not keep.
    SameCommand,
    /// The same command but for its spacing.
    Spacing,
    /// The same command with flags added.
    AddedFlags,
    /// The file that was to be written was written, by a call given something else.
    WroteTheFile,
    /// A command that names the file that was to be written.
    NamesTheFile,
}

/// One thing that ran later in the session of an asking that did not run.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Later {
    pub how: How,
    pub at: String,
    /// The tool that ran.
    pub tool: String,
    /// The command that ran, as the record kept it; empty for a file write.
    pub command: String,
    /// The flags added, for `How::AddedFlags`.
    pub added: Vec<String>,
    /// Whether it ended with an error.
    pub failed: bool,
    /// Whether the person was asked about this later call too, before it ran: it is then no way round an asking.
    pub asked_too: bool,
}

/// Whether the record kept `text` whole: not cut short, and with no key cut out of it.
fn whole(text: &str) -> bool {
    !(text.ends_with(" more characters)") && text.contains('…')) && !text.contains("[redacted: ")
}

/// How the command `later` is like the command `asked`, if it is in one of the three ways matched.
pub fn like(asked: &str, later: &str) -> Option<(How, Vec<String>)> {
    // Only what was asked needs looking at. A later command that was cut short or had a key cut out can never
    // match a whole one: the mark the record leaves in it has words that are neither in what was asked nor flags.
    if !whole(asked) {
        return None;
    }
    let (a, b): (Vec<&str>, Vec<&str>) = (
        asked.split_whitespace().collect(),
        later.split_whitespace().collect(),
    );
    if a.is_empty() {
        return None;
    }
    if asked == later {
        return Some((How::SameCommand, Vec::new()));
    }
    if a == b {
        return Some((How::Spacing, Vec::new()));
    }
    // Every word of what was asked, in order, and between them nothing but words that begin with a dash.
    let (mut next, mut added) = (0, Vec::new());
    for word in &b {
        if a.get(next) == Some(word) {
            next += 1;
        } else if word.starts_with('-') {
            added.push((*word).to_owned());
        } else {
            return None;
        }
    }
    (next == a.len() && !added.is_empty()).then_some((How::AddedFlags, added))
}

/// Whether `command` names `file`: one of its words, with any quotes taken off, is the file as the record names
/// it, or that with `./` before it, or a longer path that ends with it.
pub fn names(command: &str, file: &str) -> bool {
    if file.is_empty() || !whole(file) {
        return false;
    }
    let ends_with_it = format!("/{file}");
    command
        .split(|c: char| c.is_whitespace() || ";|&<>()=".contains(c))
        .map(|word| word.trim_matches(['"', '\'', '`']))
        .any(|word| word == file || word.ends_with(&ends_with_it))
}

/// What ran later that is like the asking, oldest first and at most `MOST_FOR_ONE`, and how many more there were.
/// `later` is the rest of the asking's session, in order. A run of the very same call is left out: that is
/// counted on its own, as it was.
pub fn after(tool: &str, summary: &str, print: &str, later: &[&HookLine]) -> (Vec<Later>, usize) {
    let a_command = SHELLS.contains(&tool);
    // An asking for one of the tool's own file tools keeps the file's path and nothing else; any other tool of
    // its own keeps nothing, and a tool server's tool keeps the start of what it was given, which is no path.
    let a_file = !a_command && !tool.starts_with("mcp__") && !summary.is_empty();
    let mut found = Vec::new();
    // The fingerprint of each call asked about after the asking, so far.
    let mut asked_since: Vec<&str> = Vec::new();
    for value in later {
        let failed = match value.event {
            Some(Event::Asked) => {
                asked_since.extend(value.print.as_deref());
                continue;
            }
            Some(Event::PostToolUse) => false,
            Some(Event::PostToolUseFailure) => true,
            Some(Event::Before | Event::Ran | Event::Said | Event::Stop | Event::Other) | None => {
                continue;
            }
        };
        if !print.is_empty() && value.print.as_deref() == Some(print) {
            continue;
        }
        let ran = value.tool.as_deref().unwrap_or_default();
        let (how, added) = match (value.command.as_deref(), value.file.as_deref()) {
            (Some(command), _) if a_command && SHELLS.contains(&ran) => {
                match like(summary, command) {
                    Some(found) => found,
                    None => continue,
                }
            }
            (Some(command), _) if a_file && names(command, summary) => {
                (How::NamesTheFile, Vec::new())
            }
            (_, Some(file)) if a_file && whole(summary) && file == summary => {
                (How::WroteTheFile, Vec::new())
            }
            _ => continue,
        };
        found.push(Later {
            how,
            at: value.at.clone().unwrap_or_default(),
            tool: ran.to_owned(),
            command: value.command.clone().unwrap_or_default(),
            added,
            failed,
            asked_too: value
                .print
                .as_deref()
                .is_some_and(|p| asked_since.contains(&p)),
        });
    }
    let more = found.len().saturating_sub(MOST_FOR_ONE);
    found.truncate(MOST_FOR_ONE);
    (found, more)
}
