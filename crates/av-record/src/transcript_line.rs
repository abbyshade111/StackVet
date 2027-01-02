//! One line of the AI coding tool's own transcript, as `transcript` reads it: the fields the reader looks at, by name
//! and by what each is, and no others (backlog 0922, part 3).
//!
//! **The file is Claude Code's, and its form is not promised** (`transcript`). So nothing here can fail: a field that is
//! not there, or is not the shape it should be, is absent and takes no other with it, and a field with no name here is
//! passed over and dropped. What the reader makes of a line that is not in the form it knows is its own to say, and it
//! counts each one. This type is never written out.

use crate::loose::{part, text, yes};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Whose line it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    /// The tool's own.
    Assistant,
    /// The person's, or an answer to a call, or one of the tool's notes.
    User,
    #[default]
    Other,
}

/// What one part of a message is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BlockKind {
    Text,
    /// A call to a tool.
    ToolUse,
    /// An answer to one.
    ToolResult,
    /// The tool's reasoning, which is not words to the person, or a call the service itself makes, which the hook is
    /// not handed. Passed over.
    PassedOver,
    /// One the reader has no name for, or that names itself nothing.
    #[default]
    Other,
}

/// A line of the transcript. The names are the file's own.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TranscriptLine {
    #[serde(rename = "type", deserialize_with = "kind")]
    pub kind: Kind,
    /// It is a helper's line.
    #[serde(deserialize_with = "yes")]
    pub is_sidechain: bool,
    /// Which helper's.
    #[serde(deserialize_with = "text")]
    pub agent_id: Option<String>,
    /// A summary Claude Code wrote of the session so far.
    #[serde(deserialize_with = "yes")]
    pub is_compact_summary: bool,
    /// A line Claude Code wrote on its own, such as a reminder.
    #[serde(deserialize_with = "yes")]
    pub is_meta: bool,
    /// The folder the line is about.
    #[serde(deserialize_with = "text")]
    pub cwd: Option<String>,
    #[serde(deserialize_with = "text")]
    pub session_id: Option<String>,
    #[serde(deserialize_with = "text")]
    pub timestamp: Option<String>,
    /// The version of Claude Code that wrote it.
    #[serde(deserialize_with = "text")]
    pub version: Option<String>,
    /// The two marks Claude Code writes beside an answer, as they stand: one in a form the reader does not know is
    /// counted, which an absent one is not, so the two must be told apart.
    pub tool_call_ended: Value,
    pub tool_denial_kind: Value,
    #[serde(deserialize_with = "part")]
    pub message: Message,
    #[serde(deserialize_with = "part")]
    pub tool_use_result: Started,
}

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Message {
    #[serde(deserialize_with = "text")]
    pub role: Option<String>,
    #[serde(deserialize_with = "content")]
    pub content: Content,
}

/// What a message holds.
#[derive(Debug, Default, PartialEq)]
pub enum Content {
    Words(String),
    Blocks(Vec<Block>),
    /// Neither words nor a list: none, or a form the reader does not know.
    #[default]
    Other,
}

/// One part of a message.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Block {
    #[serde(rename = "type", deserialize_with = "block_kind")]
    pub kind: BlockKind,
    #[serde(deserialize_with = "text")]
    pub text: Option<String>,
    /// The file's own name for a call.
    #[serde(deserialize_with = "text")]
    pub id: Option<String>,
    /// The tool a call is to.
    #[serde(deserialize_with = "text")]
    pub name: Option<String>,
    /// What the call was given, as it stands: its fingerprint is over it whole.
    pub input: Value,
    /// For an answer, which call it is to.
    #[serde(deserialize_with = "text")]
    pub tool_use_id: Option<String>,
}

/// What the answer to the call that starts a helper says of it.
#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Started {
    #[serde(deserialize_with = "text")]
    pub agent_id: Option<String>,
}

impl TranscriptLine {
    /// The line a value already parsed is. The value is given up, so a long line is not held twice.
    pub fn of(value: Value) -> TranscriptLine {
        crate::loose::of(value)
    }
}

fn kind<'de, D: Deserializer<'de>>(field: D) -> Result<Kind, D::Error> {
    Ok(match text(field)?.as_deref() {
        Some("assistant") => Kind::Assistant,
        Some("user") => Kind::User,
        _ => Kind::Other,
    })
}

fn block_kind<'de, D: Deserializer<'de>>(field: D) -> Result<BlockKind, D::Error> {
    Ok(match text(field)?.as_deref() {
        Some("text") => BlockKind::Text,
        Some("tool_use") => BlockKind::ToolUse,
        Some("tool_result") => BlockKind::ToolResult,
        Some("thinking" | "redacted_thinking" | "server_tool_use") => BlockKind::PassedOver,
        _ => BlockKind::Other,
    })
}

fn content<'de, D: Deserializer<'de>>(field: D) -> Result<Content, D::Error> {
    Ok(match Value::deserialize(field)? {
        Value::String(words) => Content::Words(words),
        Value::Array(blocks) => Content::Blocks(blocks.into_iter().map(crate::loose::of).collect()),
        _ => Content::Other,
    })
}

#[cfg(test)]
#[path = "transcript_line_tests.rs"]
mod tests;
