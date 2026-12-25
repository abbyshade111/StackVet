//! Your word for a task file (backlog 0791; ADR-159, Later, 11 December 2026). A task file, `agentvet.toml`, does
//! not say who wrote it, and the tool can write one as well as you can. With `av checkpoint <folder> --task-file`
//! you sign the file's fingerprint with the key `sv review` signs with, and a later report can say when your word
//! was recorded and whether the file has changed since.
//!
//! **What is signed** is the SHA-256 of the file's bytes, exactly as they are, and how many there are, with the
//! app, which the signature itself names. The line is kept beside the checkpoints, outside the app's folder.
//!
//! **What stands** is the newest word whose signature holds. A file that matches an older word and not the newest
//! is said to, and is not counted as your word: you replaced it.
//!
//! **What this cannot show.** The list of words is a plain file that anything running as you can change. Nothing
//! can add a word without your key, but a newer word can be cut out, and an older one then reads as the newest.
//! And a signature shows that whoever holds the key signed this version, never that the task was a wise one.

use crate::checkpoint;
use serde_json::{Value, json};
use std::path::Path;
use sv_check::seal::{Checker, Sealed};

/// What a word's line names itself as, where a checkpoint's line names its record.
pub const RECORD: &str = "task-file";

/// A task file's fingerprint: its SHA-256, and how many bytes it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Print {
    pub sha256: String,
    pub bytes: usize,
}

/// The fingerprint of a task file's text, as `envelope::text` gave it.
pub fn print_of(text: &str) -> Print {
    Print {
        sha256: crate::plain::sha256(text.as_bytes()),
        bytes: text.len(),
    }
}

/// What a word's signature is over, with the app, which the seal itself names.
pub fn fields(print: &Print) -> [String; 3] {
    [
        "av task file".to_owned(),
        print.sha256.clone(),
        print.bytes.to_string(),
    ]
}

/// One word, as its line holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub at: String,
    pub print: Print,
    pub seal: String,
    /// The fingerprint of the key that signed it, as the signer said it; a report takes the key from the
    /// signature, never from this.
    pub key: String,
}

/// Writes one word for the app at `app`, beside its checkpoints.
pub fn write(app: &Path, word: &Word) -> anyhow::Result<()> {
    let path = checkpoint::file_of(app).ok_or_else(|| {
        anyhow::anyhow!(
            "this computer has no folder for av's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set)"
        )
    })?;
    crate::hook_record::append(
        &path,
        json!({
            "at": word.at,
            "record": RECORD,
            "sha256": word.print.sha256,
            "bytes": word.print.bytes,
            "seal": word.seal,
            "key": word.key,
        }),
    )
}

/// The words recorded for the app at `app`, oldest first. A line that is not one is left out.
pub fn read(app: &Path) -> Vec<Word> {
    let Some(path) = checkpoint::file_of(app) else {
        return Vec::new();
    };
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
        .filter(|v| v.get("record").and_then(Value::as_str) == Some(RECORD))
        .filter_map(|v| {
            Some(Word {
                at: v.get("at")?.as_str()?.to_owned(),
                print: Print {
                    sha256: v.get("sha256")?.as_str()?.to_owned(),
                    bytes: usize::try_from(v.get("bytes")?.as_u64()?).ok()?,
                },
                seal: v.get("seal")?.as_str()?.to_owned(),
                key: v.get("key")?.as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// How a task file stands against the words recorded for it.
#[must_use = "how a task file stands is worked out to be reported"]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case", tag = "standing")]
pub enum Standing {
    /// No word was ever recorded: the file may be the tool's own.
    None,
    /// The newest word whose signature holds is for the file exactly as it stands.
    Kept {
        at: String,
        /// The key that signed it, and what this computer knows of it, in the report's words.
        signed: String,
    },
    /// The newest word whose signature holds is for another version, and no older word is for this one; or the
    /// file is not there now, or cannot be read.
    Changed { at: String },
    /// The file is as it was for an older word, at `at`, and not as it was for the newest, at `newest`.
    Older { at: String, newest: String },
    /// Words are there and none could be checked: why, for the newest.
    Unchecked { at: String, why: String },
}

/// How the task file of the app at `app` stands: `now` is its fingerprint as it is, or `None` when it is not there
/// or cannot be read. Each word's signature is checked with `checker`.
pub fn standing(app: &Path, now: Option<&Print>, checker: &Checker) -> Standing {
    let mut unchecked = None;
    // The words whose signatures hold, newest first.
    let mut held: Vec<(Word, String)> = Vec::new();
    for word in read(app).into_iter().rev() {
        let fields = fields(&word.print);
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        match checker.recorded(Some(&word.seal), &fields) {
            Ok(Sealed::Signed { key, from, lock }) => {
                let signed = sv_check::seal::signed_with(&key, from, lock);
                held.push((word, signed));
            }
            // A word is always signed; a seal of the older kind is not one of these.
            Ok(Sealed::Here) => {
                unchecked.get_or_insert((word.at, "its seal is not a signature".to_owned()));
            }
            Err(why) => {
                unchecked.get_or_insert((word.at, why.why()));
            }
        }
    }
    let mut held = held.into_iter();
    let Some((newest, signed)) = held.next() else {
        return match unchecked {
            Some((at, why)) => Standing::Unchecked { at, why },
            None => Standing::None,
        };
    };
    if now == Some(&newest.print) {
        return Standing::Kept {
            at: newest.at,
            signed,
        };
    }
    match held.find(|(older, _)| now == Some(&older.print)) {
        Some((older, _)) => Standing::Older {
            at: older.at,
            newest: newest.at,
        },
        None => Standing::Changed { at: newest.at },
    }
}
