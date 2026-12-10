//! A transcript of the AI coding tool's, read for one run when the owner names it (ADR-159, decision 7, and its
//! Later entries of 9 December 2026; backlog 0768, part 2). `av` alone reads one: `sv` has no way here (ADR-122).
//!
//! **What is read.** The words the tool wrote to the person, in the lines that are the tool's own, about this app's
//! folder. Not the person's prompts, not what a tool answered, not the tool's reasoning or its calls to tools, not a
//! helper's words, and not a line about another folder. Keys are cut from the words with the secrets scan's rules
//! before they are handed on, and nothing is kept once the run ends.
//!
//! **The file is hostile text** (ADR-159, decision 9). It is the tool's own file, and the tool runs as the person.
//! So: a link is refused, and so is anything that is not an ordinary file; there is a limit on the file and one on a
//! line; a line is parsed as JSON and nothing in it is run or followed; and every string taken from it is cut short
//! before it reaches a report.
//!
//! **The format is not promised.** Claude Code's documentation calls a transcript's entries internal, and says they
//! change between versions. The reader was made against the files Claude Code 2.1.337 wrote in the trials of 9
//! December 2026, and it counts what it could not read: a line of the tool's that is not in the form it knows is
//! counted and passed over, and a file from which no message could be read is said to be one that could not be
//! read, never one in which the tool said nothing.
//!
//! Nothing here prints, and nothing here opens a network connection.

use serde::Serialize;
use serde_json::Value;
use std::io::{BufRead, Read as _};
use std::path::{Path, PathBuf};
use sv_check::secrets::SecretRules;

/// The largest file read as a transcript. The trial's three short turns made a file of about 1 MB.
pub const MAX_BYTES: u64 = 1024 * 1024 * 1024;

/// The longest line read. A longer one is counted and passed over, without being held in memory. The longest line in
/// the trials was about 200 KB.
pub const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

/// The most of the tool's words held at once, in bytes. Messages past it are counted and not held.
pub const MAX_HELD_BYTES: usize = 32 * 1024 * 1024;

/// The version of Claude Code whose transcripts the reader was made against.
pub const MADE_AGAINST: &str = "2.1.337";

/// The most transcripts offered to pick from, newest first.
pub const MOST_OFFERED: usize = 20;

/// The limits a read keeps to; the constants above, but for a test.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub bytes: u64,
    pub line: usize,
    pub held: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            bytes: MAX_BYTES,
            line: MAX_LINE_BYTES,
            held: MAX_HELD_BYTES,
        }
    }
}

/// Words the tool wrote to the person, with keys cut, and where in the file they were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The line of the file, counted from 1.
    pub line: usize,
    /// When, as the file says it, cut short.
    pub at: String,
    /// The session, as the file names it, cut short.
    pub session: String,
    pub text: String,
}

/// What a transcript held, in counts. The words themselves are in `said`, which is never written out with this.
#[derive(Debug, Default, Serialize)]
pub struct Seen {
    /// Why the file was not read at all, in words that follow "it was not read: ".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_read: Option<String>,
    /// Why reading stopped before the file's end, when it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_short: Option<String>,
    pub bytes: u64,
    pub lines: usize,
    /// Lines that are the tool's own, whatever they hold.
    pub tool_lines: usize,
    /// Of those, the ones whose words to the person were read.
    pub messages: usize,
    /// The length of those words, in characters, after keys were cut.
    pub characters: usize,
    /// Lines of the tool's that were not in the form the reader knows. What they held was not read.
    pub not_understood: usize,
    /// Lines that are not JSON at all.
    pub not_json: usize,
    /// Lines longer than the limit, passed over without being read.
    pub too_long: usize,
    /// Lines that are not the tool's own: the person's prompts, tools' answers, the tool's notes. Passed over.
    pub other_lines: usize,
    /// Lines of the tool's that name another folder than the app's, or none. Passed over.
    pub elsewhere: usize,
    /// Lines of a helper the tool started. Passed over.
    pub helpers: usize,
    /// Messages past the most held at once: counted, and their words not held.
    pub not_held: usize,
    pub keys_cut: usize,
    /// The versions of the tool the file names, each cut short, in the order met.
    pub versions: Vec<String>,
    pub sessions: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_at: Option<String>,
    #[serde(skip)]
    pub said: Vec<Message>,
}

impl Seen {
    /// Whether the file was opened and nothing of the tool's could be read from it. That is "could not be read":
    /// the file may be in a form the reader was not made for, or not be a transcript at all.
    pub fn nothing_could_be_read(&self) -> bool {
        self.not_read.is_none() && self.messages == 0
    }

    /// Whether every version the file names is the one the reader was made against.
    pub fn as_made_for(&self) -> bool {
        !self.versions.is_empty() && self.versions.iter().all(|v| v == MADE_AGAINST)
    }
}

/// The transcript at `file`, read for the app at `app` (its path made canonical by the caller).
pub fn read(file: &Path, app: &Path, rules: &SecretRules) -> Seen {
    read_with(file, app, rules, Limits::default())
}

/// `read`, with limits a test can make small.
pub fn read_with(file: &Path, app: &Path, rules: &SecretRules, limits: Limits) -> Seen {
    let mut seen = Seen::default();
    let (opened, bytes) = match open(file, limits) {
        Ok(opened) => opened,
        Err(why) => {
            seen.not_read = Some(why);
            return seen;
        }
    };
    seen.bytes = bytes;
    // The file may grow while it is read: nothing past the limit is read, whatever its size was when it was opened.
    let mut reader = std::io::BufReader::new(opened.take(limits.bytes));
    let mut sessions: Vec<String> = Vec::new();
    let mut held = 0usize;
    let mut line = Vec::new();
    let mut read_so_far = 0u64;
    loop {
        let next = match next_line(&mut reader, &mut line, limits.line) {
            Ok(next) => next,
            Err(why) => {
                seen.cut_short = Some(format!("reading stopped after line {}: {why}", seen.lines));
                break;
            }
        };
        let Some(Line { bytes, too_long }) = next else {
            break;
        };
        read_so_far += bytes;
        seen.lines += 1;
        if too_long {
            seen.too_long += 1;
            continue;
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            seen.other_lines += 1;
            continue;
        }
        let Ok(value) = serde_json::from_slice::<Value>(&line) else {
            seen.not_json += 1;
            continue;
        };
        take(
            &mut seen,
            &value,
            app,
            rules,
            &mut sessions,
            &mut held,
            limits.held,
        );
    }
    if seen.cut_short.is_none() && read_so_far >= limits.bytes {
        seen.cut_short = Some(format!(
            "reading stopped at {}, the most av reads of a transcript; the file had grown since it was opened",
            megabytes(limits.bytes)
        ));
    }
    seen.sessions = sessions.len();
    seen
}

/// A size in whole megabytes, for a sentence.
fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes / (1024 * 1024))
}

/// Opens `file` for reading, or says why not, in words that follow "it was not read: ". Never through a link, and
/// never anything but an ordinary file.
fn open(file: &Path, limits: Limits) -> Result<(std::fs::File, u64), String> {
    let before = std::fs::symlink_metadata(file)
        .map_err(|_| "there is no file there that av can look at".to_owned())?;
    if before.file_type().is_symlink() {
        return Err("it is a link to somewhere else, and av does not read through one".to_owned());
    }
    if !before.is_file() {
        return Err("it is not an ordinary file".to_owned());
    }
    if before.len() > limits.bytes {
        return Err(format!(
            "it is larger than {}, more than av reads as a transcript",
            megabytes(limits.bytes)
        ));
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Not through a link put there after the look above, and not waiting on a pipe put there either.
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let opened = options
        .open(file)
        .map_err(|_| "it could not be opened".to_owned())?;
    let after = opened
        .metadata()
        .map_err(|_| "it could not be opened".to_owned())?;
    if !after.is_file() {
        return Err("it is not an ordinary file".to_owned());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (before.dev(), before.ino()) != (after.dev(), after.ino()) {
            return Err("it was replaced by another file while av was opening it".to_owned());
        }
    }
    Ok((opened, after.len()))
}

struct Line {
    /// The bytes the line took in the file, its end included.
    bytes: u64,
    too_long: bool,
}

/// The next line into `into`, without its end. A line longer than `most` is passed over to its end without being
/// held, and said to be too long. `None` at the file's end.
fn next_line(
    reader: &mut impl BufRead,
    into: &mut Vec<u8>,
    most: usize,
) -> std::io::Result<Option<Line>> {
    into.clear();
    let wanted = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    let got = (&mut *reader).take(wanted).read_until(b'\n', into)?;
    if got == 0 {
        return Ok(None);
    }
    let mut bytes = got as u64;
    if into.last() == Some(&b'\n') {
        into.pop();
        return Ok(Some(Line {
            bytes,
            too_long: false,
        }));
    }
    if got <= most {
        // The last line, with no end of line after it.
        return Ok(Some(Line {
            bytes,
            too_long: false,
        }));
    }
    into.clear();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            break;
        }
        let (used, ended) = match available.iter().position(|b| *b == b'\n') {
            Some(at) => (at + 1, true),
            None => (available.len(), false),
        };
        reader.consume(used);
        bytes += used as u64;
        if ended {
            break;
        }
    }
    Ok(Some(Line {
        bytes,
        too_long: true,
    }))
}

/// A string from the file, on one line and cut short: it is the tool's text, and goes into a report.
fn short(text: &str, most: usize) -> String {
    let one_line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    sv_check::text::cut_with_count(one_line.trim(), most)
}

/// Whether `cwd`, a folder a line names, is the app's folder or one below it.
fn within(cwd: &str, app: &Path) -> bool {
    !cwd.is_empty() && Path::new(cwd).starts_with(app)
}

/// Takes what one line of JSON holds into `seen`.
fn take(
    seen: &mut Seen,
    value: &Value,
    app: &Path,
    rules: &SecretRules,
    sessions: &mut Vec<String>,
    held: &mut usize,
    most_held: usize,
) {
    if value["type"].as_str() != Some("assistant") {
        seen.other_lines += 1;
        return;
    }
    seen.tool_lines += 1;
    if let Some(version) = value["version"].as_str() {
        let version = short(version, 20);
        if !version.is_empty() && !seen.versions.contains(&version) && seen.versions.len() < 8 {
            seen.versions.push(version);
        }
    }
    if value["isSidechain"].as_bool() == Some(true) {
        seen.helpers += 1;
        return;
    }
    if !value["cwd"].as_str().is_some_and(|cwd| within(cwd, app)) {
        seen.elsewhere += 1;
        return;
    }
    let (Some(at), Some(session)) = (value["timestamp"].as_str(), value["sessionId"].as_str())
    else {
        seen.not_understood += 1;
        return;
    };
    let message = &value["message"];
    if message["role"].as_str() != Some("assistant") {
        seen.not_understood += 1;
        return;
    }
    // The words in the line, and whether every part of it was in a form the reader knows.
    let mut words: Vec<&str> = Vec::new();
    let mut understood = true;
    match &message["content"] {
        Value::String(text) => words.push(text),
        Value::Array(blocks) => {
            for block in blocks {
                match block["type"].as_str() {
                    Some("text") => match block["text"].as_str() {
                        Some(text) => words.push(text),
                        None => understood = false,
                    },
                    // The tool's reasoning and its calls to tools are not words to the person.
                    Some("thinking" | "redacted_thinking" | "tool_use" | "server_tool_use") => {}
                    _ => understood = false,
                }
            }
        }
        _ => understood = false,
    }
    if !understood {
        seen.not_understood += 1;
    }
    let (at, session) = (short(at, 40), short(session, 80));
    for text in words {
        if text.trim().is_empty() {
            continue;
        }
        // Keys are cut before the words are counted, held, or handed to anything else.
        let (text, cut) = sv_check::secrets::redact_text(rules, text);
        seen.keys_cut += cut;
        seen.messages += 1;
        seen.characters += text.chars().count();
        if seen.first_at.is_none() {
            seen.first_at = Some(at.clone());
        }
        seen.last_at = Some(at.clone());
        if !sessions.contains(&session) && sessions.len() < 1000 {
            sessions.push(session.clone());
        }
        if *held + text.len() > most_held {
            seen.not_held += 1;
            continue;
        }
        *held += text.len();
        seen.said.push(Message {
            line: seen.lines,
            at: at.clone(),
            session: session.clone(),
            text,
        });
    }
}

/// A transcript `av` found for an app: where it is, when it was last written, and its size. Nothing of what it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub path: PathBuf,
    /// When it was last written, in seconds since 1970.
    pub modified: u64,
    pub bytes: u64,
}

/// The transcripts found for an app, newest first, and how many more there were than are offered.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Offered {
    pub found: Vec<Found>,
    pub more: usize,
}

/// The name Claude Code gives the folder that holds the transcripts of sessions started in `app`: the app's path
/// with every character that is not a letter or a digit turned into a hyphen. That is how the folders were named in
/// the trials of 9 December 2026; Claude Code's documentation says only that the folder is named from the project's
/// path, so a folder that is not found is said to be not found, with where `av` looked.
pub fn claude_code_name(app: &Path) -> String {
    app.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// Where Claude Code keeps the transcripts of sessions started in `app`, for a person whose home folder is `home`.
pub fn claude_code_folder(home: &Path, app: &Path) -> PathBuf {
    home.join(".claude")
        .join("projects")
        .join(claude_code_name(app))
}

/// The person's home folder, where Claude Code's own folder is, when this computer says where it is.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

/// The transcripts in `folder`, newest first: ordinary files whose names end in `.jsonl`, in that folder itself and
/// no folder below it (a helper's transcript is kept below, and is not offered). Only names, times, and sizes are
/// looked at; no file is opened. An error says why nothing is offered, in words that follow "none is offered: ".
pub fn found_in(folder: &Path) -> Result<Offered, String> {
    let meta =
        std::fs::symlink_metadata(folder).map_err(|_| "the folder is not there".to_owned())?;
    if meta.file_type().is_symlink() {
        return Err(
            "the folder is a link to somewhere else, and av does not look through one".to_owned(),
        );
    }
    if !meta.is_dir() {
        return Err("it is not a folder".to_owned());
    }
    let entries =
        std::fs::read_dir(folder).map_err(|_| "the folder could not be listed".to_owned())?;
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        found.push(Found {
            path,
            modified,
            bytes: meta.len(),
        });
    }
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
    let more = found.len().saturating_sub(MOST_OFFERED);
    found.truncate(MOST_OFFERED);
    Ok(Offered { found, more })
}

#[cfg(test)]
#[path = "transcript_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "transcript_offer_tests.rs"]
mod offer_tests;
