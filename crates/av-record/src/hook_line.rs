//! One line of the hook record (ADR-122) as it is read: every field a line may hold, by name and by what it is, so a
//! reader that misspells one does not compile (backlog 0922, part 1). Until this, a line was read by the text of each
//! key, and a misspelled key read as a field that is not there.
//!
//! What a line says is read as it always was, and three things here keep it so:
//!
//! - **Nothing a line holds makes the rest of it unread.** A field that is not there, or is not the shape it should
//!   be, is absent, and the others are read. A field this reader has no name for is passed over. So a record an
//!   earlier `sv` wrote, a later one's, and one somebody changed by hand are each read as far as they can be.
//! - **The chain is not here.** It is over the line's own bytes, and `hook_record::read` checks it on those. A
//!   `HookLine` cannot be written back, so nothing can hash one in a line's place.
//! - **What is not JSON is no line** (`HookLine::parse`), and `hook_record::read` still says where the first one is.
//!
//! The hook that writes the line still builds it key by key; a test holds that every key it writes has a field here.

use crate::hook_record::{ASKED, BEFORE, RAN, SAID};
use serde::{Deserialize, Deserializer};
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
}

/// A line of the record. What each field holds is said where the hook writes it: `hook_record::line_of`, and the
/// constant of the field's name where it has one (`HELPER`, `RUNS`, `COMPARED`, and the others).
///
/// Every field says how it is read, with one of the functions below, none of which can fail: without that, one field
/// of the wrong shape would take the whole line with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HookLine {
    #[serde(deserialize_with = "text")]
    pub at: Option<String>,
    /// `None` when the line names no kind at all; a kind with no name here is `Event::Other`.
    #[serde(deserialize_with = "event")]
    pub event: Option<Event>,
    #[serde(deserialize_with = "text")]
    pub session: Option<String>,
    #[serde(deserialize_with = "text")]
    pub mode: Option<String>,
    /// As the line holds it. `hook_record::helper_of` is the reader: an empty one names no helper.
    #[serde(deserialize_with = "text")]
    pub helper: Option<String>,
    #[serde(deserialize_with = "text")]
    pub tool: Option<String>,
    #[serde(deserialize_with = "text")]
    pub print: Option<String>,
    #[serde(deserialize_with = "text")]
    pub command: Option<String>,
    #[serde(deserialize_with = "text")]
    pub file: Option<String>,
    #[serde(deserialize_with = "text")]
    pub summary: Option<String>,
    #[serde(deserialize_with = "text")]
    pub message: Option<String>,
    /// The kinds of claim a message or a turn's end made.
    #[serde(deserialize_with = "words")]
    pub claims: Vec<String>,
    #[serde(deserialize_with = "yes")]
    pub failed: bool,
    #[serde(deserialize_with = "yes")]
    pub left_running: bool,
    /// What the command runs, by the hook's own word. `None` on a line from before the hook wrote it, which is not
    /// the same as an empty list: that says the command runs none of them.
    #[serde(deserialize_with = "list")]
    pub runs: Option<Vec<String>>,
    #[serde(deserialize_with = "text")]
    pub test_run: Option<String>,
    #[serde(deserialize_with = "words")]
    pub aside: Vec<String>,
    #[serde(deserialize_with = "text")]
    pub hides_result: Option<String>,
    #[serde(deserialize_with = "text")]
    pub hides_push: Option<String>,
    #[serde(deserialize_with = "text")]
    pub hides_commit: Option<String>,
    /// As the line holds it, which could be anything: `hook_record::head_of` and the two beside it take only a
    /// commit's full name from it.
    #[serde(deserialize_with = "text")]
    pub head: Option<String>,
    /// `None` when the hook noted neither, which is not a no.
    #[serde(deserialize_with = "yes_or_no")]
    pub remote_holds_head: Option<bool>,
    /// The turn's first look at the app's files was taken at this line.
    #[serde(deserialize_with = "yes")]
    pub compares: bool,
    #[serde(deserialize_with = "held")]
    pub compared: Option<Held>,
}

/// What a turn's end holds of the hook's two looks at the app's files, as it is written. `turn_files::compared_of` is
/// the reader: it holds each part to that module's own limits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Held {
    #[serde(deserialize_with = "text")]
    pub since: Option<String>,
    #[serde(deserialize_with = "text")]
    pub not: Option<String>,
    #[serde(deserialize_with = "count")]
    pub files: usize,
    #[serde(deserialize_with = "words")]
    pub changed: Vec<String>,
    #[serde(deserialize_with = "count")]
    pub more: usize,
    #[serde(deserialize_with = "count")]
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

fn count<'de, D: Deserializer<'de>>(field: D) -> Result<usize, D::Error> {
    Ok(Value::deserialize(field)?
        .as_u64()
        .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX)))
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
