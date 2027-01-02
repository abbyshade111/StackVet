//! One line of the pass-through's record (`passthrough`; ADR-159, decision 10), as it is read and as `av proxy` makes
//! it: every field a line may hold, by name and by what it is (backlog 0922, part 3). `hook_line` says why, and keeps
//! the same rules: nothing a line holds makes the rest of it unread, the chain is over the line's own text and not over
//! this, and `written` is for a line just made and never for one from a record.

use crate::loose::{code, number, text};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// What a line says, when it is not how a call was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// `av proxy` started. What follows, up to the next such line, is one run of it.
    Started,
    /// A call was asked, and is about to be passed on.
    Asked,
    /// A line longer than `av proxy` reads was passed on unread.
    Unread,
    /// A kind this reader has no name for.
    Other,
}

impl Event {
    fn of(word: &str) -> Event {
        match word {
            "started" => Event::Started,
            "asked" => Event::Asked,
            "unread" => Event::Unread,
            _ => Event::Other,
        }
    }

    /// The word a line has for it; `None` for a kind with no name here, which no line of `av proxy`'s is.
    fn word(self) -> Option<&'static str> {
        match self {
            Event::Started => Some("started"),
            Event::Asked => Some("asked"),
            Event::Unread => Some("unread"),
            Event::Other => None,
        }
    }
}

/// How a call was answered, by the word a line has for it. A reader's `match` names every one, so one added here is a
/// question each reader must answer before it compiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answered {
    Ok,
    /// The tool ran and said it failed.
    ToolError,
    /// The tool server's protocol answered with an error.
    Refused,
    /// The server's address answered with an HTTP status before the protocol did.
    RefusedHttp,
    /// Answered some other way, which `av proxy` does not match to the call.
    Elsewhere,
    /// No answer came before `av proxy` ended.
    Unanswered,
    /// Asked, with no line that says how it was answered: `av proxy` was stopped, or is still running, before an answer
    /// came. Never written: a reader says it of an asked line on its own (`passthrough::asked`).
    InFlight,
    /// In a word this reader does not know, kept so a report can show it.
    Other(String),
}

impl Answered {
    fn of(word: String) -> Answered {
        match word.as_str() {
            "ok" => Answered::Ok,
            "tool-error" => Answered::ToolError,
            "refused" => Answered::Refused,
            "refused-http" => Answered::RefusedHttp,
            "answered-elsewhere" => Answered::Elsewhere,
            "unanswered" => Answered::Unanswered,
            "in-flight" => Answered::InFlight,
            _ => Answered::Other(word),
        }
    }

    /// The word for it, in a line and in a report.
    pub fn word(&self) -> &str {
        match self {
            Answered::Ok => "ok",
            Answered::ToolError => "tool-error",
            Answered::Refused => "refused",
            Answered::RefusedHttp => "refused-http",
            Answered::Elsewhere => "answered-elsewhere",
            Answered::Unanswered => "unanswered",
            Answered::InFlight => "in-flight",
            Answered::Other(word) => word,
        }
    }

    /// Whether the server turned the call down, however it said so.
    pub fn turned_down(&self) -> bool {
        match self {
            Answered::ToolError | Answered::Refused => true,
            Answered::Ok
            | Answered::RefusedHttp
            | Answered::Elsewhere
            | Answered::Unanswered
            | Answered::InFlight
            | Answered::Other(_) => false,
        }
    }
}

impl Serialize for Event {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self.word() {
            Some(word) => to.serialize_str(word),
            None => Err(serde::ser::Error::custom(
                "a line of a kind av has no name for is never written",
            )),
        }
    }
}

impl Serialize for Answered {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Answered::InFlight | Answered::Other(_) => Err(serde::ser::Error::custom(
                "only how av proxy saw a call answered is ever written",
            )),
            said => to.serialize_str(said.word()),
        }
    }
}

/// How a call reached the tool server, for one passed on over HTTP (`via`).
pub const HTTP: &str = "http";

/// A line of the record. Which fields it has depends on what it says: `passthrough` makes each kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ProxyLine {
    /// When, by `av`'s clock.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// `None` on a line that says how a call was answered.
    #[serde(deserialize_with = "event", skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
    /// The call's number in its run, which its asked line and its answered line share.
    #[serde(deserialize_with = "number", skip_serializing_if = "Option::is_none")]
    pub call: Option<u64>,
    /// The tool's name, cut short.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(deserialize_with = "answered", skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answered>,
    /// A fingerprint of what the tool was given, whole: the same call has the same one.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub args_sha256: Option<String>,
    #[serde(deserialize_with = "number", skip_serializing_if = "Option::is_none")]
    pub args_bytes: Option<u64>,
    /// What the tool was given, cut short and with any key cut.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The server's own number for why it turned the call down.
    #[serde(deserialize_with = "code", skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
    /// The HTTP status an answer came with, when it is not a success.
    #[serde(deserialize_with = "number", skip_serializing_if = "Option::is_none")]
    pub status: Option<u64>,
    /// `HTTP` for a call passed on over HTTP (backlog 0781). Without it, the call was relayed to a server `av proxy`
    /// started.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Who sent the line passed on unread: `agent` or `server`.
    #[serde(deserialize_with = "text", skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// How long that line was.
    #[serde(deserialize_with = "number", skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

impl ProxyLine {
    /// The line `raw` is, or `None` when it is not JSON. By way of a value, as `HookLine::parse` is.
    pub fn parse(raw: &str) -> Option<ProxyLine> {
        serde_json::from_str(raw).ok().map(ProxyLine::of)
    }

    /// The line a value already parsed is.
    pub fn of(value: Value) -> ProxyLine {
        crate::loose::of(value)
    }

    /// The line as the record keeps it, before it is chained. For a line just made, and never for one read from a
    /// record: see the top of this file.
    pub fn written(&self) -> Result<Value, serde_json::Error> {
        serde_json::to_value(self)
    }
}

fn event<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Event>, D::Error> {
    Ok(text(field)?.as_deref().map(Event::of))
}

fn answered<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Answered>, D::Error> {
    Ok(text(field)?.map(Answered::of))
}

#[cfg(test)]
#[path = "proxy_line_tests.rs"]
mod tests;
