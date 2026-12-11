//! The kinds of claim the hook kept for a message of the tool's, beyond that the tests pass (backlog 0780; ADR-122,
//! Later, 11 December 2026): that something was pushed, that something was committed, and that a file was not
//! changed. The hook keeps the kind alone, never the words. Read only for a run given `--hook-record`.
//!
//! What it is for: a transcript is the tool's own file, and the tool could rewrite it. A claim the hook kept that a
//! transcript read of the same session does not hold is said, and counted for nothing. The other way round means
//! nothing and is not said: Claude Code can hand the hook a message in pieces, and a hook's copy of `sv` from before
//! this keeps none of the three.

use crate::claims::Kind;
use crate::hook_record::{COMMITTED, MAX_BYTES, NOT_CHANGED, PUSHED, SAID};
use serde_json::Value;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The three kinds, each by the name the hook writes for it.
pub const KINDS: [(&str, Kind); 3] = [
    (PUSHED, Kind::Pushed),
    (COMMITTED, Kind::Committed),
    (NOT_CHANGED, Kind::NotChanged),
];

/// The most listed; the rest are counted.
pub const MOST_LINES: usize = 20;

/// A kind of claim the hook kept in a session, and when it first did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Kept {
    pub kind: Kind,
    /// The session, as the hook wrote it.
    pub session: String,
    /// When the hook first kept this kind in this session, by `sv`'s clock.
    pub at: String,
}

/// Each of the three kinds the record's `bytes` hold, once for each session it was kept in, in the order first kept.
/// Read from the line for a message and the line for a turn's end.
pub fn of(bytes: &[u8]) -> Vec<Kept> {
    let mut out: Vec<Kept> = Vec::new();
    for value in String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
    {
        if !matches!(value["event"].as_str(), Some(SAID | "Stop")) {
            continue;
        }
        let session = value["session"].as_str().unwrap_or_default();
        for named in value["claims"].as_array().into_iter().flatten() {
            let Some((_, kind)) = KINDS.iter().find(|(name, _)| named == name) else {
                continue;
            };
            if !out
                .iter()
                .any(|kept| kept.kind == *kind && kept.session == session)
            {
                out.push(Kept {
                    kind: *kind,
                    session: session.to_owned(),
                    at: value["at"].as_str().unwrap_or_default().to_owned(),
                });
            }
        }
    }
    out
}

/// What the hook record of the app at `app_dir` kept; `None` when there is no record to read.
pub fn read_for(app_dir: &Path) -> Option<Vec<Kept>> {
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

/// What the hook kept, set against one transcript.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Against {
    /// Why the two were not set against each other, when they were not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_compared: Option<String>,
    /// How many of the three kinds the hook kept in the sessions this transcript is of.
    pub kept: usize,
    /// Those the transcript's claims hold none of, in the order kept, at most `MOST_LINES`.
    pub not_in_transcript: Vec<Kept>,
    pub more: usize,
}

/// Sets what the hook kept against the transcript `seen`: each kind kept in a session the transcript is of, when no
/// claim of that kind was found in that session's part of the transcript. A transcript not read to its end, or one
/// that held more claims than are kept, is not compared: what is missing may be in the part not read.
pub fn against(kept: &[Kept], seen: &crate::transcript::Seen) -> Against {
    if let Some(why) = &seen.not_read {
        return Against {
            not_compared: Some(format!("the transcript was not read ({why})")),
            ..Default::default()
        };
    }
    if seen.cut_short.is_some() || seen.claims_not_kept > 0 {
        return Against {
            not_compared: Some(
                "the transcript was not read to its end, or held more claims than av keeps, so a claim missing \
                 from what was read may be in the rest"
                    .to_owned(),
            ),
            ..Default::default()
        };
    }
    let mut out = Against::default();
    let mut missing = Vec::new();
    for claim in kept
        .iter()
        .filter(|kept| seen.sessions_named.contains(&kept.session))
    {
        out.kept += 1;
        if !seen
            .claims
            .iter()
            .any(|found| found.kind == claim.kind && found.session == claim.session)
        {
            missing.push(claim.clone());
        }
    }
    out.more = missing.len().saturating_sub(MOST_LINES);
    missing.truncate(MOST_LINES);
    out.not_in_transcript = missing;
    out
}
