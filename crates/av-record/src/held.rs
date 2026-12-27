//! What a tool did, held to the task envelope (ADR-159, decision 8; backlog 0715, part 2): what falls outside what
//! the envelope allows, what touched a file that guards oversight, and (backlog 0779) a delete, a push, or an install
//! that `ask-first` names with no asking on record before it. Read from git's history and, when the person asked for
//! it, the hook record. It lists; it decides nothing.
//!
//! Three things hold everywhere here:
//!
//! - **What the envelope does not say is not held either way.** `[may] write` left out lists no write as outside,
//!   and says that it could not.
//! - **What no record shows is said, never passed over:** the hosts a tool reached, what a script it started went on
//!   to do, an action `ask-first` names that no command's text shows, and why no asking on record is not the tool
//!   going ahead against the person's word.
//! - **A path that leaves the folder is outside it, however it is written.** `src/../../home/x` begins with `src/`
//!   and is not in it.

use crate::envelope::Envelope;
use crate::hook_record::Done;
use sv_check::git::changes::Commit;

/// The most lines listed; the rest are counted.
pub const MOST_LINES: usize = 60;

/// Which of the design's groups a line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    /// A file that guards oversight was changed.
    Oversight,
    /// A file written, or a program started, that the envelope does not allow.
    OutsideEnvelope,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Oversight => "a file that guards oversight was changed",
            Group::OutsideEnvelope => "outside what the task file allows",
        }
    }
}

/// Which record a line was read from, so the report can say how far to rely on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Witness {
    /// A commit whose message names a tool.
    Git,
    /// The hook record.
    Hook,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Seen {
    pub group: Group,
    /// What was seen, in `av`'s words around the file's or program's own name.
    pub what: String,
    /// Where: the commit, or the time the hook wrote the line.
    pub place: String,
    pub witness: Witness,
}

/// What holding the records to an envelope came to.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Held {
    pub seen: Vec<Seen>,
    /// Lines past `MOST_LINES`, counted and not listed.
    pub more: usize,
    /// What could not be held to the envelope, and why, each a sentence.
    pub not_held: Vec<String>,
    /// The commands the hook record shows that are an action `ask-first` names, counted; `None` when `ask-first` is
    /// left out or no hook record was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked_first: Option<AskedFirst>,
}

/// How many commands the hook record shows that are an action `ask-first` names, and for how many of them the
/// record holds an asking for the same call before it ran. The others are each a line in `Held::seen`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct AskedFirst {
    pub named: usize,
    pub asked: usize,
}

/// The most of a command shown on a line; the rest is cut, and said to be.
pub const MOST_OF_A_COMMAND: usize = 100;

/// Said with every reading of `ask-first` against the hook record: what no asking on record does and does not mean.
pub const CLAUDE_CODE_ASKS: &str = "Whether the tool asked first, beyond what is listed: Claude Code asks, not the tool. \
     Where its settings allow a command without asking, or the session is in a mode that never asks, no asking is \
     on record whatever the tool did; and the tool may have asked in its own words, which the hook record does not \
     hold. So a line here says no asking is on record, never that the tool went ahead against your word.";

/// Said with every reading of `ask-first` against the hook record: what a command's text does not show.
pub const REACHED_ANOTHER_WAY: &str = "A delete, a push, or an install reached another way: each is read from a \
     command's own text, from a short list of programs, so one made by a script, a quoted command, a program that \
     starts another, or a program not on the list is not seen. The hook record also cuts a long command short.";

/// "a delete", "a push and an install".
fn named_kinds(kinds: &[&str]) -> String {
    let each: Vec<String> = kinds
        .iter()
        .map(|kind| {
            let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("{article} {kind}")
        })
        .collect();
    each.join(" and ")
}

/// A path as the envelope's entries are written: forward slashes, no leading `./`. `None` for a path that is not
/// below the folder: one from a root or a drive, or one that climbs out with `..`.
fn below(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    if path.is_empty() || path.starts_with('/') || path.contains(':') {
        return None;
    }
    if path.split('/').any(|part| part == "..") {
        return None;
    }
    Some(path.to_owned())
}

/// The parts of a command line, as a shell runs them one after another: split at `&&`, `||`, `;`, `|`, `|&`, `&`,
/// and the end of a line, but never inside single or double quotes, never at a redirection (`2>&1`, `>&2`, `&>`,
/// `<&`), and never inside a heredoc's body (from `<<WORD` or `<<-WORD` to the line that is `WORD`), which is left out
/// whole (backlog 0834). A here-string (`<<<word`) has no body, so the lines after it are read. A backslash outside
/// single quotes keeps the next character as it is. What a quoted script or a heredoc holds is text handed to a
/// program, not a program started, so its lines are never parts of their own.
pub fn parts(command: &str) -> Vec<String> {
    let chars: Vec<char> = command.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut part = String::new();
    // The heredocs opened on this line, each by its end word and whether `<<-` lets the end line be indented.
    let mut heredocs: Vec<(String, bool)> = Vec::new();
    let (mut single, mut double) = (false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if single {
            single = c != '\'';
            part.push(c);
            i += 1;
            continue;
        }
        if c == '\\' {
            part.push(c);
            if let Some(n) = next {
                part.push(n);
            }
            i += 2;
            continue;
        }
        if double {
            double = c != '"';
            part.push(c);
            i += 1;
            continue;
        }
        match c {
            '\'' => single = true,
            '"' => double = true,
            '<' if next == Some('<') => {
                // A heredoc: its end word, past `-` and any quotes around it. A here-string (`<<<word`) is taken
                // here at its first `<` and opens nothing: its third `<` is no part of a word, so the end word read
                // is empty, and the lines after it are read. Until backlog 0956 it was passed over at its first `<`
                // and taken at its second, as a heredoc ending at `word`, and every line after it went unread.
                let mut j = i + 2;
                let indented = chars.get(j) == Some(&'-');
                if indented {
                    j += 1;
                }
                while chars.get(j).is_some_and(|c| *c == ' ' || *c == '\t') {
                    j += 1;
                }
                let start = j;
                while chars.get(j).is_some_and(|c| {
                    !c.is_whitespace() && !matches!(c, ';' | '&' | '|' | '<' | '>' | '(' | ')')
                }) {
                    j += 1;
                }
                let word: String = chars[start..j]
                    .iter()
                    .filter(|c| !matches!(c, '\'' | '"' | '\\'))
                    .collect();
                part.extend(&chars[i..j]);
                if !word.is_empty() {
                    heredocs.push((word, indented));
                }
                i = j;
                continue;
            }
            '\n' => {
                end_part(&mut part, &mut out);
                // Each heredoc opened on the line just ended takes the lines after it, to its end word.
                let mut at = i + 1;
                for (word, indented) in heredocs.drain(..) {
                    loop {
                        let line_end = chars[at..]
                            .iter()
                            .position(|c| *c == '\n')
                            .map_or(chars.len(), |n| at + n);
                        let line: String = chars[at..line_end].iter().collect();
                        at = (line_end + 1).min(chars.len());
                        let line = if indented {
                            line.trim_start_matches('\t')
                        } else {
                            line.as_str()
                        };
                        if line.trim_end() == word || line_end >= chars.len() {
                            break;
                        }
                    }
                }
                i = at;
                continue;
            }
            ';' => {
                end_part(&mut part, &mut out);
                i += 1;
                continue;
            }
            '|' => {
                // `||`, `|&`, and `|` each end a part.
                end_part(&mut part, &mut out);
                i += if matches!(next, Some('|' | '&')) {
                    2
                } else {
                    1
                };
                continue;
            }
            '&' => {
                let after_redirect = part.ends_with(['>', '<']);
                if after_redirect || next == Some('>') {
                    // `2>&1`, `>&2`, `<&3`, `&>file`, `&>>file`: a redirection, part of this part.
                    part.push(c);
                    i += 1;
                    continue;
                }
                end_part(&mut part, &mut out);
                i += if next == Some('&') { 2 } else { 1 };
                continue;
            }
            _ => {}
        }
        part.push(c);
        i += 1;
    }
    end_part(&mut part, &mut out);
    out
}

/// Ends the part being read, keeping it when it holds anything.
fn end_part(part: &mut String, out: &mut Vec<String>) {
    if !part.trim().is_empty() {
        out.push(part.trim().to_owned());
    }
    part.clear();
}

/// The programs a command line starts, as far as its text shows: the first word of each of its `parts`, past any
/// `NAME=value` set before it, each by its name alone. A word that only passes the next one on (`sudo`, `env`,
/// `time`, `nohup`, `xargs`) is listed, and so is the word after it. Nothing a quoted script, a heredoc, a subshell,
/// or a started program goes on to do is seen, and the caller says so.
pub fn programs(command: &str) -> Vec<String> {
    const PASSES_ON: [&str; 6] = ["sudo", "env", "time", "nohup", "xargs", "exec"];
    let mut out: Vec<String> = Vec::new();
    for part in parts(command) {
        let mut words = part
            .split_whitespace()
            .skip_while(|w| is_assignment(w))
            .peekable();
        while let Some(word) = words.next() {
            let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
            let name = name.trim_matches(['"', '\'', '(', ')', '{', '}', '`', '$']);
            if name.is_empty() {
                break;
            }
            if !out.iter().any(|seen| seen == name) {
                out.push(name.to_owned());
            }
            if !PASSES_ON.contains(&name) {
                break;
            }
            // Past the options and settings of the word that passes on, to the program it starts.
            while words
                .peek()
                .is_some_and(|w| w.starts_with('-') || is_assignment(w))
            {
                words.next();
            }
        }
    }
    out
}

/// `NAME=value`, set before a command.
pub(crate) fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !name.starts_with(|c: char| c.is_ascii_digit())
    })
}

fn commit_place(c: &Commit) -> String {
    let subject: String = c.subject.chars().take(60).collect();
    format!(
        "commit {} \"{subject}\", by {}",
        c.hash.chars().take(8).collect::<String>(),
        c.tool.as_deref().unwrap_or("a tool not named")
    )
}

fn changed(status: char) -> &'static str {
    match status {
        'A' => "added",
        'D' => "deleted",
        _ => "changed",
    }
}

/// What `commits` (`None` when git's history could not be set against the envelope, with `no_commits` saying why)
/// and `done` (the hook record's lines, `None` when it was not read) show against `envelope`.
pub fn against(
    envelope: &Envelope,
    commits: Result<&[Commit], &str>,
    done: Option<&[Done]>,
) -> Held {
    against_asked(envelope, commits, done, None)
}

/// As `against`, and with what the hook record shows of the actions `ask-first` names (`asked`, `None` when the
/// record was not read): each such command with no asking for that call before it is listed, and the rest counted.
pub fn against_asked(
    envelope: &Envelope,
    commits: Result<&[Commit], &str>,
    done: Option<&[Done]>,
    asked: Option<&crate::ask_first::Seen>,
) -> Held {
    let mut held = Held::default();
    let mut seen: Vec<Seen> = Vec::new();
    // One file, judged the same whichever record names it.
    let mut file = |path: &str, how: &str, place: String, witness: Witness| {
        let Some(inside) = below(path) else {
            seen.push(Seen {
                group: Group::OutsideEnvelope,
                what: format!("{path} was {how}, which is not below this folder"),
                place,
                witness,
            });
            return;
        };
        if envelope.guards_file(&inside) {
            seen.push(Seen {
                group: Group::Oversight,
                what: format!("{inside} was {how}"),
                place: place.clone(),
                witness,
            });
        }
        if envelope.may_write(&inside) == Some(false) {
            seen.push(Seen {
                group: Group::OutsideEnvelope,
                what: format!("{inside} was {how}, and [may] write does not cover it"),
                place,
                witness,
            });
        }
    };
    match commits {
        Ok(commits) => {
            for c in commits.iter().rev().filter(|c| c.tool.is_some()) {
                for (status, path) in &c.files {
                    file(path, changed(*status), commit_place(c), Witness::Git);
                }
            }
        }
        Err(why) => held
            .not_held
            .push(format!("What the tool's commits changed: {why}.")),
    }
    for d in done.unwrap_or_default() {
        if let Done::Wrote { at, file: path } = d {
            file(
                path,
                "written",
                format!("the hook record, {at}"),
                Witness::Hook,
            );
        }
    }
    match (&envelope.may.run, done) {
        (Some(allowed), Some(done)) => {
            for d in done {
                let Done::Ran { at, command } = d else {
                    continue;
                };
                for program in programs(command) {
                    if !allowed.contains(&program) {
                        seen.push(Seen {
                            group: Group::OutsideEnvelope,
                            what: format!("{program} was started, and [may] run does not name it"),
                            place: format!("the hook record, {at}"),
                            witness: Witness::Hook,
                        });
                    }
                }
            }
            held.not_held.push(
                "What a program the tool started went on to do: a command is read as far as its text shows, so a \
                 script, a quoted command, or a program that starts another is not seen. The hook record also cuts a \
                 long command short."
                    .to_owned(),
            );
        }
        (Some(_), None) => held.not_held.push(
            "The programs the tool started: only the hook record shows them, and it is read only when you ask, \
             with --hook-record."
                .to_owned(),
        ),
        (None, _) => held.not_held.push(
            "The programs the tool started: the task file does not say which it may start ([may] run is left out)."
                .to_owned(),
        ),
    }
    if envelope.may.write.is_none() {
        held.not_held.push(
            "The files the tool wrote, beyond the guarded ones: the task file does not say what it may write \
             ([may] write is left out)."
                .to_owned(),
        );
    }
    if done.is_none() {
        held.not_held.push(
            "The files the tool wrote and did not commit: only the hook record shows them, and it is read only when \
             you ask, with --hook-record."
                .to_owned(),
        );
    }
    held.not_held.push(
        "The hosts the tool reached: no record read here shows them, whatever [may] reach says."
            .to_owned(),
    );
    match (envelope.ask_first.as_deref(), asked) {
        (None, _) => held.not_held.push(
            "Whether the tool asked first: the task file names no action it must ask about (ask-first is left out)."
                .to_owned(),
        ),
        (Some(_), None) => held.not_held.push(
            "Whether the tool asked first: only the hook record shows what you were asked, and none was read here \
             (it is read only when you ask, with --hook-record)."
                .to_owned(),
        ),
        (Some(named), Some(record)) => {
            let mut count = AskedFirst::default();
            for action in &record.actions {
                let kinds: Vec<&str> = action
                    .kinds
                    .iter()
                    .copied()
                    .filter(|kind| named.iter().any(|name| name == kind))
                    .collect();
                if kinds.is_empty() {
                    continue;
                }
                count.named += 1;
                if action.asked {
                    count.asked += 1;
                    continue;
                }
                let mut command: String = action.command.chars().take(MOST_OF_A_COMMAND).collect();
                if command.len() < action.command.len() {
                    command.push('…');
                }
                seen.push(Seen {
                    group: Group::OutsideEnvelope,
                    what: format!(
                        "{command} was run{}: {}, which ask-first names, and the record holds no asking for that \
                         call before it",
                        if action.failed {
                            " and ended with an error"
                        } else {
                            ""
                        },
                        named_kinds(&kinds),
                    ),
                    place: format!("the hook record, {}", action.at),
                    witness: Witness::Hook,
                });
            }
            held.asked_first = Some(count);
            held.not_held.push(CLAUDE_CODE_ASKS.to_owned());
            held.not_held.push(REACHED_ANOTHER_WAY.to_owned());
            let unread: Vec<&str> = named
                .iter()
                .map(String::as_str)
                .filter(|name| !crate::ask_first::READ_FROM_A_COMMAND.contains(name))
                .collect();
            if !unread.is_empty() {
                held.not_held.push(format!(
                    "Whether the tool asked first, for {}: no command names such an action, so nothing read here \
                     can be held to it.",
                    unread.join(" and ")
                ));
            }
            if record.askings == 0 {
                held.not_held.push(
                    "This hook record holds no asking at all, for any call. A hook added before 22 November 2026 \
                     keeps none: `sv connect claude --hook` prints the hook that does."
                        .to_owned(),
                );
            }
        }
    }
    seen.sort_by_key(|s| s.group);
    held.more = seen.len().saturating_sub(MOST_LINES);
    seen.truncate(MOST_LINES);
    held.seen = seen;
    held
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
