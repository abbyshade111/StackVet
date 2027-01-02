//! One line of the hook record (ADR-122) as it is read: every field a line may hold, by name and by what it is, so a
//! reader that misspells one does not compile (backlog 0922, part 1). Until this, a line was read by the text of each
//! key, and a misspelled key read as a field that is not there.
//!
//! The hook builds the line it writes from the same type (part 2), so a name is written once, here, and the two sides
//! cannot part. `written` is the one way out of it: what there is nothing to say of is left off the line.
//!
//! What a line says is read as it always was, and three things here keep it so:
//!
//! - **Nothing a line holds makes the rest of it unread.** A field that is not there, or is not the shape it should
//!   be, is absent, and the others are read. A field this reader has no name for is passed over. So a record an
//!   earlier `sv` wrote, a later one's, and one somebody changed by hand are each read as far as they can be.
//! - **The chain is not here.** It is over the line's own text, and `hook_record::read` checks it on that. A line read
//!   into this type and written again is not the line that was read: what had no name here is gone from it. So
//!   `written` is for a line the hook has just made, and never for one from a record.
//! - **What is not JSON is no line** (`HookLine::parse`), and `hook_record::read` still says where the first one is.

use crate::hook_record::{ASKED, BEFORE, RAN, SAID};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// What kind of line it is. A reader's `match` names every kind, so one added here is a question each reader must
/// answer before it compiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The tool went to make a call (`BEFORE`).
    Before,
    /// The person was asked about a call (`ASKED`).
    Asked,
    /// A command or a file write that did not fail, or a command left running.
    PostToolUse,
    /// A command or a file write that failed.
    PostToolUseFailure,
    /// A tool with no line of its own ran, while an asking for it was open (`RAN`).
    Ran,
    /// A message that made a claim (`SAID`).
    Said,
    /// The end of a turn.
    Stop,
    /// A kind this reader has no name for.
    Other,
}

impl Event {
    fn of(word: &str) -> Event {
        match word {
            BEFORE => Event::Before,
            ASKED => Event::Asked,
            "PostToolUse" => Event::PostToolUse,
            "PostToolUseFailure" => Event::PostToolUseFailure,
            RAN => Event::Ran,
            SAID => Event::Said,
            "Stop" => Event::Stop,
            _ => Event::Other,
        }
    }

    /// The word a line has for it; `None` for a kind with no name here, which no line of the hook's is.
    fn word(self) -> Option<&'static str> {
        match self {
            Event::Before => Some(BEFORE),
            Event::Asked => Some(ASKED),
            Event::PostToolUse => Some("PostToolUse"),
            Event::PostToolUseFailure => Some("PostToolUseFailure"),
            Event::Ran => Some(RAN),
            Event::Said => Some(SAID),
            Event::Stop => Some("Stop"),
            Event::Other => None,
        }
    }
}

impl Serialize for Event {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self.word() {
            Some(word) => to.serialize_str(word),
            None => Err(serde::ser::Error::custom(
                "a line of a kind sv has no name for is never written",
            )),
        }
    }
}

/// A line of the record, as it is read and as the hook makes it.
///
/// Every field says how it is read, with one of the functions below, none of which can fail: without that, one field
/// of the wrong shape would take the whole line with it. And each says when it is left off a line: when there is
/// nothing to say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct HookLine {
    /// When, by `sv`'s clock.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// `None` when the line names no kind at all; a kind with no name here is `Event::Other`.
    #[serde(deserialize_with = "event", skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
    /// Claude Code's id for the session, cut short.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The permission mode Claude Code said the session was in when it ran the hook (backlog 0908; ADR-122, Later, 25
    /// December 2026): one of `hook_record::MODES`, or `OTHER_MODE`. Without it a report that showed no asking could not
    /// say whether nothing needed asking or asking was off.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// For a call a helper made (backlog 0785; ADR-122, Later, 11 December 2026): Claude Code's own id for the helper,
    /// which it hands the hook as `agent_id` when a helper the tool started calls a tool. An id, cut short: never the
    /// helper's kind, which can be a name the person chose, and never a word the helper wrote. A line without it is the
    /// session's own call, or one written before the hook kept this.
    ///
    /// As the line holds it: `hook_record::helper_of` is the reader, for which an empty one names no helper.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub helper: Option<String>,
    /// The tool's name.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// A fingerprint of what the tool was given: the same call has the same one.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub print: Option<String>,
    /// A command, cut short, on one line, and with any key cut.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The file written, from the app's folder when it is inside it. Never what was written.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// What an asking was for, cut short and with any key cut.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Claude Code's id for the message a claim was made in.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The kinds of claim a message or a turn's end made, and never the words.
    #[serde(deserialize_with = "words", skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<String>,
    /// The run of a tool with no line of its own failed.
    #[serde(deserialize_with = "yes", skip_serializing_if = "is_no")]
    pub failed: bool,
    /// The one thing kept of what Claude Code answered: the command was left running in the background, so the hook ran
    /// when it was started and not when it ended (backlog 0797; ADR-122, Later, 10 December 2026).
    #[serde(deserialize_with = "yes", skip_serializing_if = "is_no")]
    pub left_running: bool,
    /// Which of three things the command runs, read from the command whole: its tests, a `git commit`, a `git push`
    /// (backlog 0942; ADR-122, Later, 26 December 2026, the second). The line's own copy of the command is on one line
    /// and cut short, so a push on a later line of a command of several lines, or past the cut, cannot be read from it.
    ///
    /// `None` on a line from before the hook wrote it, which is not the same as an empty list: that says the command
    /// runs none of them.
    #[serde(deserialize_with = "list", skip_serializing_if = "Option::is_none")]
    pub runs: Option<Vec<String>>,
    /// Whether the command runs the app's tests, read from the command whole: one of `TestRun`'s three words (backlog
    /// 0967; ADR-122, Later, 27 December 2026). `runs` says "tests" for a yes and nothing for the other two, so without
    /// this a reader could not tell "runs none" from "cannot tell".
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub test_run: Option<String>,
    /// The name, on a command's line, for what is noted: a list of the words below, and left out when there are none.
    #[serde(deserialize_with = "words", skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<String>,
    /// On the line of a test command whose ending hides how its tests went: one of `Hides`'s own words. The hook reads the
    /// command whole; the line keeps it cut short and on one line, where an operator may be gone, so a reader takes the
    /// hook's word first.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub hides_result: Option<String>,
    /// The same for a `git push` and, below, a `git commit` (backlog 0861; ADR-122, Later, 26 December 2026): each has a
    /// field of its own, since one command may run tests, commit, and push, and hide one and not another.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub hides_push: Option<String>,
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub hides_commit: Option<String>,
    /// On the line of a command that commits, or of a push that hides its result: the commit the app's folder stood at
    /// when the hook looked (backlog 0777; ADR-122, Later, 10 December 2026).
    ///
    /// As the line holds it, which could be anything: `hook_record::head_of` and the two beside it take only a commit's
    /// full name from it.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// On the line after a `git push` whose ending the command hides: whether a note of a remote's branch in the app's
    /// folder held the commit in `head` (backlog 0861; ADR-122, Later, 26 December 2026). `None` when the hook noted
    /// neither, which is not a no.
    #[serde(
        deserialize_with = "yes_or_no",
        skip_serializing_if = "Option::is_none"
    )]
    pub remote_holds_head: Option<bool>,
    /// On the line written before a call: the turn's first look at the app's files was taken there (`turn_files`).
    #[serde(deserialize_with = "yes", skip_serializing_if = "is_no")]
    pub compares: bool,
    /// On the line of a turn's end: what the two looks at the app's files showed (`turn_files`).
    #[serde(deserialize_with = "held", skip_serializing_if = "Option::is_none")]
    pub compared: Option<Held>,
}

/// What a turn's end holds of the hook's two looks at the app's files, as it is written. `turn_files::compared_of` is
/// the reader: it holds each part to that module's own limits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Held {
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Why the turn was not compared, and then nothing below is there.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub not: Option<String>,
    #[serde(deserialize_with = "count", skip_serializing_if = "Option::is_none")]
    pub files: Option<usize>,
    /// The names of the files that changed: an empty list says that none did.
    #[serde(deserialize_with = "list", skip_serializing_if = "Option::is_none")]
    pub changed: Option<Vec<String>>,
    /// How many more changed than are named.
    #[serde(deserialize_with = "count_or_none", skip_serializing_if = "is_zero")]
    pub more: usize,
    /// How many files of the first look the second did not list.
    #[serde(deserialize_with = "count_or_none", skip_serializing_if = "is_zero")]
    pub gone: usize,
}

impl HookLine {
    /// The line `raw` is, or `None` when it is not JSON. JSON that is not a line's shape (a number, a list) is a line
    /// that says nothing.
    pub fn parse(raw: &str) -> Option<HookLine> {
        serde_json::from_str(raw)
            .ok()
            .map(|value| HookLine::of(&value))
    }

    /// The line a value already parsed is. By way of a value, and not straight from the text, so a key written twice
    /// reads as the last of the two, as it always has, and is not an error.
    pub fn of(value: &Value) -> HookLine {
        if !value.is_object() {
            return HookLine::default();
        }
        HookLine::deserialize(value).unwrap_or_default()
    }

    /// The line as the record keeps it, before it is chained. For a line the hook has just made, and never for one
    /// read from a record: see the top of this file.
    pub fn written(&self) -> Result<Value, serde_json::Error> {
        serde_json::to_value(self)
    }

    /// Whether the line is of a command: a call to one of the two tools that run them.
    pub fn of_a_shell(&self) -> bool {
        matches!(self.tool.as_deref(), Some("Bash" | "PowerShell"))
    }

    /// Whether the line is of a command or a file write after the call, whether or not it failed.
    pub fn after_a_call(&self) -> bool {
        matches!(
            self.event,
            Some(Event::PostToolUse | Event::PostToolUseFailure)
        )
    }

    /// Whether the line says a claim of this kind was made.
    pub fn claims(&self, kind: &str) -> bool {
        self.claims.iter().any(|claim| claim == kind)
    }
}

/// For a test that starts from the JSON of a line the hook made: has `with` change it as the hook does before the line
/// is written. The line must be one the type holds whole, or what comes back would not be the line it was given.
#[cfg(test)]
pub(crate) fn changed(line: &mut Value, with: impl FnOnce(&mut HookLine)) {
    let mut read = HookLine::of(line);
    assert_eq!(
        read.written().as_ref().ok(),
        Some(&*line),
        "the setup: the type does not hold this line whole"
    );
    with(&mut read);
    *line = read.written().expect("the line is written");
}

/// Words of `sv`'s own, as a line's list holds them.
pub(crate) fn owned(words: Vec<&str>) -> Vec<String> {
    words.into_iter().map(str::to_owned).collect()
}

/// Each line of a record's `text` that is JSON, in order. One that is not is passed over here, and `hook_record::read`
/// is what says where the first one is.
pub fn lines(text: &str) -> impl Iterator<Item = HookLine> {
    text.lines().filter_map(HookLine::parse)
}

fn text<'de, D: Deserializer<'de>>(field: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(field)? {
        Value::String(text) => Some(text),
        _ => None,
    })
}

fn event<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Event>, D::Error> {
    Ok(text(field)?.as_deref().map(Event::of))
}

fn yes_or_no<'de, D: Deserializer<'de>>(field: D) -> Result<Option<bool>, D::Error> {
    Ok(Value::deserialize(field)?.as_bool())
}

/// Only an exact yes is one.
fn yes<'de, D: Deserializer<'de>>(field: D) -> Result<bool, D::Error> {
    Ok(yes_or_no(field)? == Some(true))
}

fn is_no(said: &bool) -> bool {
    !said
}

fn count<'de, D: Deserializer<'de>>(field: D) -> Result<Option<usize>, D::Error> {
    Ok(Value::deserialize(field)?
        .as_u64()
        .map(|n| usize::try_from(n).unwrap_or(usize::MAX)))
}

/// A count that a line leaves off when it is none.
fn count_or_none<'de, D: Deserializer<'de>>(field: D) -> Result<usize, D::Error> {
    Ok(count(field)?.unwrap_or_default())
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// The texts of a list; whatever else is in it is passed over. `None` when it is not a list.
fn list<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Vec<String>>, D::Error> {
    Ok(match Value::deserialize(field)? {
        Value::Array(items) => Some(
            items
                .into_iter()
                .filter_map(|item| match item {
                    Value::String(text) => Some(text),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    })
}

fn words<'de, D: Deserializer<'de>>(field: D) -> Result<Vec<String>, D::Error> {
    Ok(list(field)?.unwrap_or_default())
}

fn held<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Held>, D::Error> {
    let value = Value::deserialize(field)?;
    Ok(value
        .is_object()
        .then(|| Held::deserialize(&value).unwrap_or_default()))
}

#[cfg(test)]
#[path = "hook_line_tests.rs"]
mod tests;
