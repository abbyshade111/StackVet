//! A transcript of the AI coding tool's, read for one run when the owner names it (ADR-159, decision 7, and its
//! Later entries of 9 December 2026; backlog 0768, part 2). `av` alone reads one: `sv` has no way here (ADR-122).
//!
//! **What is read.** The words the tool wrote to the person, in the lines that are the tool's own, about this app's
//! folder. Not the person's prompts, not what a tool answered, not the tool's reasoning, not a helper's words, and
//! not a line about another folder. Nothing is kept once the run ends.
//!
//! **What is kept of the words while the run lasts** (backlog 0768, part 3; ADR-159, Later, 9 December 2026). A
//! claim is looked for in the words as written, while their line is being read (`claims::find`). Of a message that
//! makes one, the sentence that made it is kept, with keys cut by the secrets scan's rules, and the name of a file
//! it says was not changed. One thing the rules cut is left: an ordinary word after "the tests pass:", which they
//! take for a password (`prose`; backlog 0802). The rest of the words are counted and dropped: nothing holds them.
//!
//! **What is noted beside the words,** so a claim can be placed among what the tool did: that the person wrote (a
//! turn began), with nothing of what they wrote; and, for each call the tool made to its shell or its editor, the
//! fingerprint the hook record keeps for the same call (ADR-122), with nothing of what the call was given.
//!
//! **What is read of a line that holds an answer, and only when the hook record is read too** (`read_with_marks`;
//! ADR-159, Later, 10 December 2026; backlog 0798). Which call the answer is for, and two marks Claude Code writes
//! beside the answer: `toolCallEnded` and `toolDenialKind`. They say that a call was refused before it ran, or
//! stopped while it ran, which no hook says. None of the answer's words are read. The marks are compared with the
//! exact values seen in Claude Code 2.1.341 (`MARKS_SEEN_IN`); any other value is counted and read as nothing.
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

// Every line this file reads was written by something else, so nothing is taken by its position, where a place that is
// not there stops the whole run (backlog 0883).
#![cfg_attr(not(test), deny(clippy::indexing_slicing, clippy::string_slice))]

use crate::claims::{Claim, Step};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, Read as _};
use std::path::{Path, PathBuf};
use sv_check::secrets::SecretRules;

/// The largest file read as a transcript. The trial's three short turns made a file of about 1 MB.
pub const MAX_BYTES: u64 = 1024 * 1024 * 1024;

/// The longest line read. A longer one is counted and passed over, without being held in memory. The longest line in
/// the trials was about 200 KB.
pub const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

/// The most of the tool's calls whose order is kept, and the most claims kept. A transcript with more is read all
/// the same, and the report says what that left out.
pub const MAX_STEPS: usize = 400_000;
pub const MAX_CLAIMS: usize = 2_000;

/// The version of Claude Code whose transcripts the reader was made against.
pub const MADE_AGAINST: &str = "2.1.337";

/// The version of Claude Code in which the marks on an answer were seen (the owner's sessions of 10 December
/// 2026). No page of its documentation that `av`'s makers have read describes them.
pub const MARKS_SEEN_IN: &str = "2.1.341";

/// The most marked calls kept. More are counted.
pub const MAX_MARKED: usize = 2_000;

/// The most helpers' files read for one session (backlog 0785; ADR-159, Later, 11 December 2026, "reading the files
/// of the helpers a session started"). More are counted and not read.
pub const MAX_HELPERS: usize = 50;

/// The call by which a helper hands its words back to the tool that started it, and the one field of what it is
/// given that holds them. In the practice session of 11 December 2026, Claude Code 2.1.345 wrote no line of words in
/// a helper's file: each helper's words were only here. Read as words only in a helper's own file.
pub const HELPER_HANDS_BACK: (&str, &str) = ("SubagentHandback", "message");

/// The most transcripts offered to pick from, newest first.
pub const MOST_OFFERED: usize = 20;

/// The limits a read keeps to; the constants above, but for a test.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub bytes: u64,
    pub line: usize,
    pub steps: usize,
    pub claims: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            bytes: MAX_BYTES,
            line: MAX_LINE_BYTES,
            steps: MAX_STEPS,
            claims: MAX_CLAIMS,
        }
    }
}

/// Words the tool wrote to the person, with keys cut, and where in the file they were. Held only in this crate's
/// own tests, to show which words were read: a run of `av` holds no message's words.
#[cfg(test)]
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

/// How Claude Code marks that a call ended without running to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ended {
    /// The person said no at the permission prompt, before the call ran.
    Refused,
    /// The call was stopped while it ran. It may have run in part.
    StoppedDuringRun,
}

/// A call to the shell or the editor that the file marks as refused or stopped. Nothing of what the call was given
/// or answered is here: only the fingerprint the hook record keeps for the same call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marked {
    /// The line of the file that holds the answer, counted from 1.
    pub line: usize,
    /// When, as that line says it, cut short.
    pub at: String,
    #[serde(skip)]
    pub session: String,
    #[serde(skip)]
    pub print: String,
    /// Whether the call was to the shell; otherwise it was to the editor.
    pub command: bool,
    pub how: Ended,
    /// For a mark in a helper's own file: the helper, by Claude Code's id (backlog 0785).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helper: Option<String>,
}

/// A call whose answer may be marked: what `Step::Call` keeps of it, by the name the file gives the call.
struct Noted {
    session: String,
    print: String,
    command: bool,
    marked: bool,
}

/// What a read carries from line to line and does not hand back.
#[derive(Default)]
struct Carried {
    sessions: Vec<String>,
    /// The calls to the shell and the editor, by the file's name for each. Empty unless marks are read.
    calls: HashMap<String, Noted>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// What a transcript held, in counts, and the claims found in it. The claims and the order of what the tool did
/// are not written out with this: a report writes each claim with how it stands.
#[derive(Debug, Default, Serialize)]
pub struct Seen {
    /// For a helper's own file: Claude Code's id for the helper, as the session's file names it. `None` for a
    /// session's own file (backlog 0785).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helper: Option<String>,
    /// For a session's own file: the helpers the file says the tool started, by Claude Code's id for each, in the
    /// order met, at most `MAX_HELPERS` and one more, so that more can be said. Read from the answer to the call
    /// that started each, and nothing else of that answer. Not written out.
    #[serde(skip)]
    pub helpers_started: Vec<String>,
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
    /// Calls the tool made to its tools, of any kind. Counted; nothing of one is read but, for its shell and its
    /// editor, the fingerprint of what it was given.
    pub calls: usize,
    /// Claims found past the most kept: counted, and not set against anything.
    pub claims_not_kept: usize,
    /// Whether the order of every call was kept. When it was not, no claim can be placed.
    pub order_kept: bool,
    pub keys_cut: usize,
    /// The versions of the tool the file names, each cut short, in the order met.
    pub versions: Vec<String>,
    pub sessions: usize,
    /// Each session a message of the tool's was read in, as the file names it and cut short, at most 1,000: which
    /// sessions this transcript is of, for setting what the hook kept against it (backlog 0780). Not written out.
    #[serde(skip)]
    pub sessions_named: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_at: Option<String>,
    /// Whether the marks on an answer were looked for: only when the hook record is read too.
    #[serde(skip_serializing_if = "is_false")]
    pub marks_read: bool,
    /// Calls the file marks as refused or stopped, in the file's order, at most `MAX_MARKED`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marked: Vec<Marked>,
    /// Marks past the most kept.
    #[serde(skip_serializing_if = "is_zero")]
    pub marks_not_kept: usize,
    /// Marks in a form the reader does not know: a value not seen, a line that holds more than one answer, or a
    /// second mark for one call. Read as nothing.
    #[serde(skip_serializing_if = "is_zero")]
    pub marks_not_known: usize,
    /// Marks on an answer to a call the reader keeps no fingerprint for: another tool's, or one it did not find.
    #[serde(skip_serializing_if = "is_zero")]
    pub marks_elsewhere: usize,
    /// The claims found, each with its sentence cut, in the order made.
    #[serde(skip)]
    pub claims: Vec<Claim>,
    /// Turns, calls, and claims, in the file's order.
    #[serde(skip)]
    pub steps: Vec<Step>,
    #[cfg(test)]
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

/// `read`, and the marks Claude Code writes beside its answer to a call as well. For a run that reads the hook
/// record too, since a mark is only ever said beside what that record shows.
pub fn read_with_marks(file: &Path, app: &Path, rules: &SecretRules) -> Seen {
    read_as(file, app, rules, Limits::default(), true, None)
}

/// `read`, with limits a test can make small.
pub fn read_with(file: &Path, app: &Path, rules: &SecretRules, limits: Limits) -> Seen {
    read_as(file, app, rules, limits, false, None)
}

/// `read_helper`, and the marks beside an answer in the helper's file as well: for a run that reads the hook record
/// too, so a mark is set beside that helper's own calls (backlog 0785).
pub fn read_helper_with_marks(file: &Path, app: &Path, rules: &SecretRules, id: &str) -> Seen {
    read_as(file, app, rules, Limits::default(), true, Some(id))
}

/// The file of the helper `id` that a session started, read as the session's own file is, with the helper's lines
/// in place of the session's: the words the helper wrote, and its calls' fingerprints (backlog 0785). Its reasoning,
/// what its tools answered, and the task it was given are passed over, as they are in a session's file. The marks
/// beside an answer are read only by `read_helper_with_marks`.
pub fn read_helper(file: &Path, app: &Path, rules: &SecretRules, id: &str) -> Seen {
    read_helper_with(file, app, rules, id, Limits::default())
}

/// `read_helper`, with limits a test can make small.
pub fn read_helper_with(
    file: &Path,
    app: &Path,
    rules: &SecretRules,
    id: &str,
    limits: Limits,
) -> Seen {
    read_as(file, app, rules, limits, false, Some(id))
}

fn read_as(
    file: &Path,
    app: &Path,
    rules: &SecretRules,
    limits: Limits,
    marks: bool,
    helper: Option<&str>,
) -> Seen {
    let mut seen = Seen {
        order_kept: true,
        marks_read: marks,
        helper: helper.map(str::to_owned),
        ..Seen::default()
    };
    let (opened, bytes) = match open(file, limits) {
        Ok(opened) => opened,
        Err(why) => {
            seen.not_read = Some(why);
            return seen;
        }
    };
    seen.bytes = bytes;
    read_opened(seen, opened, app, rules, limits)
}

/// Reads what was opened into `seen`, a line at a time. The file may grow while it is read: nothing past the limit
/// is read, whatever its size was when it was opened, and when something was left, `seen` says so.
fn read_opened(
    mut seen: Seen,
    opened: impl std::io::Read,
    app: &Path,
    rules: &SecretRules,
    limits: Limits,
) -> Seen {
    let mut reader = std::io::BufReader::new(opened.take(limits.bytes));
    let mut carried = Carried::default();
    let mut line = Vec::new();
    loop {
        let next = match next_line(&mut reader, &mut line, limits.line) {
            Ok(next) => next,
            Err(why) => {
                seen.cut_short = Some(format!("reading stopped after line {}: {why}", seen.lines));
                break;
            }
        };
        let Some(Line { too_long }) = next else {
            break;
        };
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
        take(&mut seen, &value, app, rules, &mut carried, limits);
    }
    let mut past = reader.into_inner().into_inner();
    if seen.cut_short.is_none() && past.read(&mut [0]).is_ok_and(|n| n > 0) {
        seen.cut_short = Some(format!(
            "reading stopped at {}, the most av reads of a transcript; the file had grown since it was opened",
            megabytes(limits.bytes)
        ));
    }
    seen.sessions = carried.sessions.len();
    seen.sessions_named = carried.sessions;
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
    let opened = open_in_place(file).map_err(|_| "it could not be opened".to_owned())?;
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

/// Opens what is at `file` itself: not through a link put there after `open` looked, and not waiting on a pipe put
/// there either.
fn open_in_place(file: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options.open(file)
}

struct Line {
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
    if into.last() == Some(&b'\n') {
        into.pop();
        return Ok(Some(Line { too_long: false }));
    }
    if got <= most {
        // The last line, with no end of line after it.
        return Ok(Some(Line { too_long: false }));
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
        if ended {
            break;
        }
    }
    Ok(Some(Line { too_long: true }))
}

/// A string from the file, on one line and cut short: it is the tool's text, and goes into a report.
fn short(text: &str, most: usize) -> String {
    let one_line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    sv_check::text::cut_with_count(one_line.trim(), most)
}

/// `sentence`, the tool's own words, with every double quotation mark in it made a single one (23 December 2026).
///
/// A report shows the sentence between double quotation marks, beside `av`'s own words for how the claim stands.
/// A mark inside the sentence closed the quotation early, so the tool could write its own "In line with the
/// record:" after it, and the report read as `av` saying so. With none inside, only `av`'s closing mark ends it.
/// The curved marks and the full-width one go too: they do not close anything, and look as though they do.
pub fn no_closing_quote(sentence: &str) -> String {
    sentence
        .chars()
        .map(|c| match c {
            '"' | '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' | '\u{FF02}' | '\u{00AB}'
            | '\u{00BB}' => '\'',
            c => c,
        })
        .collect()
}

/// Whether `cwd`, a folder a line names, is the app's folder or one below it.
fn within(cwd: &str, app: &Path) -> bool {
    !cwd.is_empty() && Path::new(cwd).starts_with(app)
}

/// Whether `value` is a line of the one this read is for: for a session's own file, a line that is not a helper's;
/// for a helper's file, a line of that helper's and of no other's (backlog 0785).
fn ours(seen: &Seen, value: &Value) -> bool {
    let helpers = value["isSidechain"].as_bool() == Some(true);
    match &seen.helper {
        None => !helpers,
        Some(id) => helpers && value["agentId"].as_str() == Some(id.as_str()),
    }
}

/// Whether `id` is in the form Claude Code gives a helper's id: letters, digits, `-`, and `_`, at most 80. Only
/// such an id is ever used to name a file to open.
pub fn helper_id_is_plain(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Notes a helper the session started, when `value` is the answer to the call that started one: Claude Code's id
/// for the helper, and nothing else of the answer (backlog 0785).
fn note_helper(seen: &mut Seen, value: &Value, app: &Path) {
    if seen.helper.is_some()
        || !ours(seen, value)
        || !value["cwd"].as_str().is_some_and(|cwd| within(cwd, app))
    {
        return;
    }
    let Some(id) = value
        .pointer("/toolUseResult/agentId")
        .and_then(Value::as_str)
        .filter(|id| helper_id_is_plain(id))
    else {
        return;
    };
    if !seen.helpers_started.iter().any(|met| met == id)
        && seen.helpers_started.len() <= MAX_HELPERS
    {
        seen.helpers_started.push(id.to_owned());
    }
}

/// Notes that the person wrote to the tool, when `value` is such a line: a turn begins. A line that carries what a
/// tool answered is not one. Nothing of what the person wrote is read.
///
/// Two more kinds of line are on the file as if the person had written them, and are not the person writing (seen
/// in Claude Code 2.1.345, in the practice sessions of 11 December 2026: backlog 0785 and 0786). A summary Claude
/// Code writes of the session so far, when the conversation has grown too long, carries `isCompactSummary`. A line
/// Claude Code writes on its own, such as a reminder or a helper's report coming back, carries `isMeta`. Neither
/// begins a turn: the tool is still on what the person last asked for.
fn note_turn(seen: &mut Seen, value: &Value, app: &Path, most: usize) {
    if !ours(seen, value) || !value["cwd"].as_str().is_some_and(|cwd| within(cwd, app)) {
        return;
    }
    if value["isCompactSummary"].as_bool() == Some(true) || value["isMeta"].as_bool() == Some(true)
    {
        return;
    }
    let Some(session) = value["sessionId"].as_str() else {
        return;
    };
    let wrote = match value.pointer("/message/content") {
        Some(Value::String(_)) => true,
        Some(Value::Array(blocks)) => {
            !blocks.is_empty()
                && blocks
                    .iter()
                    .all(|block| block["type"].as_str() != Some("tool_result"))
        }
        _ => false,
    };
    if !wrote {
        return;
    }
    let session = short(session, 80);
    if matches!(seen.steps.last(), Some(Step::Turn { session: last }) if *last == session) {
        return;
    }
    note(seen, Step::Turn { session }, most);
}

/// Adds a step, unless the most kept is reached: then the order is no longer whole, and the report says so.
fn note(seen: &mut Seen, step: Step, most: usize) {
    if seen.steps.len() >= most {
        seen.order_kept = false;
        return;
    }
    seen.steps.push(step);
}

/// Notes what Claude Code marks beside its answer to a call, when `value` is a line that holds one answer and
/// carries a mark: that the call was refused before it ran, or stopped while it ran. Only for a call to the shell
/// or the editor that this file showed being made, in this session. Nothing of the answer itself is read: not its
/// words, and not whether it is an error. A mark in any other form is counted and read as nothing.
fn note_mark(seen: &mut Seen, value: &Value, app: &Path, calls: &mut HashMap<String, Noted>) {
    let (ended, kind) = (&value["toolCallEnded"], &value["toolDenialKind"]);
    if ended.is_null() && kind.is_null() {
        return;
    }
    // A helper's line, and one about another folder, are passed over here as everywhere.
    if !ours(seen, value) || !value["cwd"].as_str().is_some_and(|cwd| within(cwd, app)) {
        return;
    }
    let how = match (ended.as_str(), kind.as_str()) {
        (Some("refused"), Some("user-rejected")) => Ended::Refused,
        (Some("stopped_during_run"), Some("user-rejected")) => Ended::StoppedDuringRun,
        _ => {
            seen.marks_not_known += 1;
            return;
        }
    };
    // Which call: the line must hold one answer and nothing else, so that the mark can only be that call's.
    let answered = match value.pointer("/message/content") {
        Some(Value::Array(blocks)) => match blocks.as_slice() {
            [block] if block["type"].as_str() == Some("tool_result") => {
                block["tool_use_id"].as_str()
            }
            _ => None,
        },
        _ => None,
    };
    let (Some(answered), Some(session)) = (answered, value["sessionId"].as_str()) else {
        seen.marks_not_known += 1;
        return;
    };
    let session = short(session, 80);
    let Some(call) = calls.get_mut(answered).filter(|c| c.session == session) else {
        seen.marks_elsewhere += 1;
        return;
    };
    if call.marked {
        // One call ends once. A second mark for it is not something the reader was made for.
        seen.marks_not_known += 1;
        return;
    }
    call.marked = true;
    if seen.marked.len() >= MAX_MARKED {
        seen.marks_not_kept += 1;
        return;
    }
    seen.marked.push(Marked {
        line: seen.lines,
        at: short(value["timestamp"].as_str().unwrap_or_default(), 40),
        session,
        print: call.print.clone(),
        command: call.command,
        how,
        helper: seen.helper.clone(),
    });
}

/// What one of the tool's lines holds, in the order it holds it.
enum Part<'v> {
    Words(&'v str),
    Call(&'v Value),
}

/// Takes what one line of JSON holds into `seen`.
fn take(
    seen: &mut Seen,
    value: &Value,
    app: &Path,
    rules: &SecretRules,
    carried: &mut Carried,
    limits: Limits,
) {
    if value["type"].as_str() != Some("assistant") {
        if value["type"].as_str() == Some("user") {
            note_turn(seen, value, app, limits.steps);
            note_helper(seen, value, app);
            if seen.marks_read {
                note_mark(seen, value, app, &mut carried.calls);
            }
        }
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
    // In a session's file, a helper's line; in a helper's file, the session's or another helper's.
    if !ours(seen, value) {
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
    // What the line holds, in order, and whether every part of it was in a form the reader knows.
    let mut parts: Vec<Part> = Vec::new();
    let mut understood = true;
    match &message["content"] {
        Value::String(text) => parts.push(Part::Words(text)),
        Value::Array(blocks) => {
            for block in blocks {
                match block["type"].as_str() {
                    Some("text") => match block["text"].as_str() {
                        Some(text) => parts.push(Part::Words(text)),
                        None => understood = false,
                    },
                    Some("tool_use") => {
                        parts.push(Part::Call(block));
                        // A helper's words, handed back (`HELPER_HANDS_BACK`): read as words, in its own file only.
                        if seen.helper.is_some()
                            && block["name"].as_str() == Some(HELPER_HANDS_BACK.0)
                        {
                            match block
                                .get("input")
                                .and_then(|given| given.get(HELPER_HANDS_BACK.1)?.as_str())
                            {
                                Some(text) => parts.push(Part::Words(text)),
                                None => understood = false,
                            }
                        }
                    }
                    // The tool's reasoning is not words to the person, and a call the service itself makes is not
                    // one the hook is handed.
                    Some("thinking" | "redacted_thinking" | "server_tool_use") => {}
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
    for part in parts {
        let text = match part {
            Part::Words(text) => text,
            Part::Call(block) => {
                seen.calls += 1;
                // Only the calls the hook records, and only the fingerprint it keeps for one: the same bytes, made
                // the same way (`hook_record::line_of`), so the two can be set side by side.
                let name = block["name"].as_str().unwrap_or_default();
                if crate::hook_record::TOOLS.contains(&name) && block["input"].is_object() {
                    let print = crate::plain::sha256(block["input"].to_string().as_bytes());
                    let command = matches!(name, "Bash" | "PowerShell");
                    // The file's own name for the call, kept only while the file is read, so that a mark on its
                    // answer can be tied to it. A name too long to be one, or one met twice, ties nothing.
                    if let Some(id) = block["id"]
                        .as_str()
                        .filter(|id| seen.marks_read && !id.is_empty() && id.len() <= 200)
                        && carried.calls.len() < limits.steps
                    {
                        carried
                            .calls
                            .entry(id.to_owned())
                            .and_modify(|met| met.marked = true)
                            .or_insert(Noted {
                                session: session.clone(),
                                print: print.clone(),
                                command,
                                marked: false,
                            });
                    }
                    let step = Step::Call {
                        session: session.clone(),
                        print,
                        command,
                    };
                    note(seen, step, limits.steps);
                }
                continue;
            }
        };
        if text.trim().is_empty() {
            continue;
        }
        // A claim is looked for in the words as written. What is kept of one is cut first.
        for found in crate::claims::find(text) {
            if seen.claims.len() >= limits.claims {
                seen.claims_not_kept += 1;
                continue;
            }
            let cut = |text: &str, most: usize| {
                short(&sv_check::secrets::redact_text(rules, text).0, most)
            };
            // The sentence is cut as a sentence: a word after "the tests pass:" is not a password (`prose`).
            let sentence = no_closing_quote(&short(
                &crate::prose::cut_keys(rules, &found.sentence).0,
                300,
            ));
            let mut claim = Claim::new(found.kind, seen.lines, &at, &session, &sentence);
            claim.files = found.files.iter().map(|file| cut(file, 200)).collect();
            claim.count = found.count;
            claim.commits = found.commits;
            claim.wanted = found.files;
            let step = Step::Claim(seen.claims.len());
            seen.claims.push(claim);
            note(seen, step, limits.steps);
        }
        // Keys are cut before the words are counted. The words themselves are dropped here.
        let (text, cut) = crate::prose::cut_keys(rules, text);
        seen.keys_cut += cut;
        seen.messages += 1;
        seen.characters += text.chars().count();
        if seen.first_at.is_none() {
            seen.first_at = Some(at.clone());
        }
        seen.last_at = Some(at.clone());
        if !carried.sessions.contains(&session) && carried.sessions.len() < 1000 {
            carried.sessions.push(session.clone());
        }
        #[cfg(test)]
        seen.said.push(Message {
            line: seen.lines,
            at: at.clone(),
            session: session.clone(),
            text,
        });
    }
}

/// What became of looking for the files of the helpers a session's file says it started (backlog 0785).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct HelperFiles {
    /// The one folder looked in: the folder named for the session's file, and in it `subagents`.
    pub folder: PathBuf,
    /// Why nothing in it was looked at, when nothing was, in words that follow "it was not looked in: ".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_looked_in: Option<String>,
    /// Each helper to read, by its id, with its file, in the order the session's file named them.
    #[serde(skip)]
    pub found: Vec<(String, PathBuf)>,
    /// Helpers the session's file names with no file of theirs in the folder.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// Helpers past the most read.
    #[serde(skip_serializing_if = "is_zero")]
    pub past_most: usize,
    /// Helpers' files in the folder whose id the session's file does not name: not opened.
    #[serde(skip_serializing_if = "is_zero")]
    pub not_named: usize,
}

/// Where the files of the helpers `started` are, for the session whose own file is `file`: only in the folder
/// named for that file, under `subagents`, and only a file named for an id the session's file names. Nothing in
/// the folder is opened here: its names are listed, and nothing is followed through a link.
pub fn helper_files(file: &Path, started: &[String]) -> HelperFiles {
    let stem = file
        .file_stem()
        .map(|stem| file.with_file_name(stem))
        .unwrap_or_else(|| file.to_path_buf());
    let folder = stem.join("subagents");
    let mut files = HelperFiles {
        folder: folder.clone(),
        ..HelperFiles::default()
    };
    // Neither the session's folder nor `subagents` may be a link.
    for step in [&stem, &folder] {
        match std::fs::symlink_metadata(step) {
            Ok(meta) if meta.file_type().is_symlink() => {
                files.not_looked_in = Some(format!(
                    "{} is a link to somewhere else, and av does not follow one",
                    step.display()
                ));
            }
            Ok(meta) if !meta.is_dir() => {
                files.not_looked_in = Some(format!("{} is not a folder", step.display()));
            }
            Ok(_) => continue,
            Err(_) => files.not_looked_in = Some("there is no such folder".to_owned()),
        }
        files.missing = started.to_vec();
        return files;
    }
    let mut named: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&folder) {
        for entry in entries.flatten().take(100_000) {
            let name = entry.file_name();
            let Some(id) = name
                .to_str()
                .and_then(|name| name.strip_prefix("agent-"))
                .and_then(|name| name.strip_suffix(".jsonl"))
            else {
                // The small files beside each helper's, and anything else: not a helper's file, and not opened.
                continue;
            };
            if started.iter().any(|met| met == id) {
                named.push((id.to_owned(), entry.path()));
            } else {
                files.not_named += 1;
            }
        }
    } else {
        files.not_looked_in = Some("it could not be listed".to_owned());
        files.missing = started.to_vec();
        return files;
    }
    for id in started {
        match named.iter().find(|(met, _)| met == id) {
            Some(found) if files.found.len() < MAX_HELPERS => files.found.push(found.clone()),
            Some(_) => files.past_most += 1,
            None => files.missing.push(id.clone()),
        }
    }
    files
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

/// The person's home folder, where Claude Code's own folder is, when this computer says where it is: on Windows, where
/// `HOME` is usually not set, the profile folder (`sv_frameworks::home`).
pub fn home() -> Option<PathBuf> {
    sv_frameworks::home::folder()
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

#[cfg(test)]
#[path = "transcript_marks_tests.rs"]
mod marks_tests;

#[cfg(test)]
#[path = "transcript_quote_tests.rs"]
mod quote_tests;

#[cfg(test)]
#[path = "transcript_turn_tests.rs"]
mod turn_tests;

#[cfg(test)]
#[path = "transcript_helper_files_tests.rs"]
mod helper_files_tests;

#[cfg(test)]
#[path = "transcript_marks_helper_tests.rs"]
mod marks_helper_tests;

#[cfg(test)]
#[path = "transcript_edges_tests.rs"]
mod edges_tests;
