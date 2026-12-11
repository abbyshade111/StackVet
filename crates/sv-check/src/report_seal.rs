//! The seal of a report folder, for any tool of StackVet's that writes one: `sv`'s (deep review R9, ADR-034) and `cv`'s
//! (backlog 0735; ADR-157, Later, 10 December 2026). One home for it, so the two cannot drift apart (ADR-157, point 1).
//!
//! A sealed folder's marker holds the sentence it always says, a line naming the folder it was sealed in, and a line
//! `seal: v1:<key id>:<mac>`: an HMAC-SHA-256, under this computer's report key (`seal::REPORT_KEY_FILE`), of the
//! kind's label, that folder, and each sealed file's name and SHA-256. It shows that the tool on this computer wrote
//! those files there and nothing has changed them since; a report written on another computer cannot be checked here.
//! What each tool's marker is called, and what else may share its folder, is the tool's own: `sv-cli`'s `report_seal`
//! and `cv`'s `seal`.

use crate::seal::{App, Key, REPORT_KEY_FILE};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How the seal's line in the marker starts (the same as `av_record::plain::REPORT_SEAL_LINE`, which a test holds).
pub const SEAL_LINE: &str = "seal: ";

/// How the marker's line naming the folder the report was sealed in starts: a report copied or moved to another folder
/// is not the tool's report of that folder (backlog 0286).
pub const FOLDER_LINE: &str = "sealed-in: ";

/// The largest file sealed or checked. A report of a very large app is a few megabytes.
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The largest marker read: a sentence and a seal.
pub const MAX_MARKER_BYTES: u64 = 4096;

/// The SHA-256 of each sealed file, by name.
pub type Digests = BTreeMap<&'static str, String>;

/// Whose report a seal is of.
pub struct Kind {
    /// The tool, as its messages name it: `sv` or `cv`.
    pub tool: &'static str,
    /// The tool with its article, as a sentence says it: "an sv", "a cv".
    pub a_tool: &'static str,
    /// The first field sealed, so a seal of one tool's report can never hold for another's.
    pub label: &'static str,
    /// The files sealed, in the order they are sealed, `report.json` among them.
    pub files: &'static [&'static str],
}

/// Where a report whose seal holds was sealed, as against where its folder is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In the folder it is in.
    Here,
    /// In another folder, and copied or moved here since: still the tool's report and unchanged, but of the folder
    /// it was written in.
    Elsewhere,
}

/// The SHA-256 of `bytes`, as lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What the marker says once the folder is sealed: the sentence it always said, the folder it was sealed in, then the
/// seal.
pub fn marker_text(sentence: &str, folder: &str, seal: &str) -> String {
    format!("{sentence}{FOLDER_LINE}{folder}\n{SEAL_LINE}{seal}\n")
}

/// The id of the folder `dir` is, as the seal names it: the same folder reached by another path is the same folder.
pub fn folder_id(dir: &Path) -> Result<String, String> {
    Ok(App::of(dir)?.id().to_owned())
}

/// The fields sealed: the kind's label, the folder, and each file's name and digest.
pub fn fields(kind: &Kind, folder: &str, digests: &Digests) -> Vec<String> {
    let mut fields = vec![kind.label.to_owned(), folder.to_owned()];
    for name in kind.files {
        fields.push((*name).to_owned());
        fields.push(digests.get(name).cloned().unwrap_or_default());
    }
    fields
}

/// The digest of each sealed file from the bytes the tool wrote to it, every one of them required.
pub fn digests_of(kind: &Kind, written: &[(&str, &[u8])]) -> Result<Digests, String> {
    let mut found = BTreeMap::new();
    for name in kind.files {
        let (_, bytes) = written
            .iter()
            .find(|(n, _)| n == name)
            .ok_or_else(|| format!("{name} was not written"))?;
        found.insert(*name, sha256(bytes));
    }
    Ok(found)
}

/// The SHA-256 of each sealed file in `dir`, with the bytes of `report.json` as they were read for its
/// digest, so a caller can use the very bytes the seal was checked against (backlog 0454). `missing` says why a file
/// is not there, in the tool's words.
pub fn digests_keeping_report(
    kind: &Kind,
    dir: &Path,
    missing: &dyn Fn(&str) -> String,
) -> Result<(Digests, Vec<u8>), String> {
    let mut found = BTreeMap::new();
    let mut report = Vec::new();
    for name in kind.files {
        let path = dir.join(name);
        let meta = std::fs::symlink_metadata(&path).map_err(|_| missing(name))?;
        if !meta.is_file() {
            return Err(format!("{name} is a link or a folder, not a report file"));
        }
        if meta.len() > MAX_BYTES {
            return Err(format!(
                "{name} is larger than any report {} writes",
                kind.tool
            ));
        }
        let bytes = std::fs::read(&path).map_err(|_| format!("{name} cannot be read"))?;
        found.insert(*name, sha256(&bytes));
        if *name == "report.json" {
            report = bytes;
        }
    }
    Ok((found, report))
}

/// Where this computer's report key is, or why there is nowhere for it.
pub fn key_folder(kind: &Kind) -> Result<PathBuf, String> {
    Key::folder().ok_or_else(|| {
        format!(
            "this computer has no folder for {}'s keys (none of HOME, USERPROFILE, and XDG_CONFIG_HOME is set)",
            kind.tool
        )
    })
}

/// The marker's text for the report just written in `dir`, sealed under the report key in `keys`, made the first time
/// it is needed, and whether it was made now. The seal is made from `written`, each sealed file's name and the bytes
/// the tool wrote to it, not from the files read back (the review of 6 October, item 17). The caller writes the
/// marker, last.
pub fn marker_for(
    kind: &Kind,
    keys: &Path,
    dir: &Path,
    sentence: &str,
    written: &[(&str, &[u8])],
) -> Result<(String, bool), String> {
    let (key, made) = Key::load_or_make_named(keys, REPORT_KEY_FILE)?;
    let digests = digests_of(kind, written)?;
    let here = folder_id(dir)?;
    let fields = fields(kind, &here, &digests);
    let seal = key.report_seal(&fields.iter().map(String::as_str).collect::<Vec<_>>());
    Ok((marker_text(sentence, &here, &seal), made))
}

/// The SHA-256 of each sealed file in `dir` when the seal in `marker` holds under the report key in `keys`, whether it
/// was sealed in this folder or another, and the bytes of `report.json` it was checked against; otherwise why not, as
/// the end of a sentence beginning "<tool> cannot show it wrote this report:". Whatever else the folder holds is the
/// caller's to judge.
pub fn check(
    kind: &Kind,
    keys: &Path,
    dir: &Path,
    marker: &Path,
    missing: &dyn Fn(&str) -> String,
) -> Result<(Digests, Place, Vec<u8>), String> {
    let tool = kind.tool;
    let meta = std::fs::symlink_metadata(marker)
        .map_err(|_| format!("the folder holds no marker of {tool}'s"))?;
    if !meta.is_file() || meta.len() > MAX_MARKER_BYTES {
        return Err(format!("its marker is not one {tool} writes"));
    }
    let text = std::fs::read_to_string(marker)
        .map_err(|_| format!("its marker is not one {tool} writes"))?;
    let seal = text
        .lines()
        .find_map(|line| line.strip_prefix(SEAL_LINE))
        .ok_or_else(|| {
            format!(
                "its marker holds no seal, so it was written by something other than {tool}, or by {} \
                 from before reports were sealed",
                kind.a_tool
            )
        })?;
    let key = match Key::load_named(keys, REPORT_KEY_FILE)? {
        Some(key) => key,
        None => {
            return Err(format!(
                "this computer has no report key to check its seal with, so it was written on \
                 another computer, or not by {tool}"
            ));
        }
    };
    // The folder it was sealed in, said in the marker and sealed with the files: a report copied from another app, or
    // put back from somewhere it was kept, was sealed for another folder.
    let sealed_in = text
        .lines()
        .find_map(|line| line.strip_prefix(FOLDER_LINE))
        .ok_or_else(|| {
            format!(
                "its seal does not say which folder it was written in, as a report written by {} \
                 from before reports were sealed to their folder; write the report again",
                kind.a_tool
            )
        })?;
    // The seal is checked against the folder the marker names first, so a seal made with another key, or files
    // changed since, are said as such; then a seal that holds, for another folder.
    let sealed_in = sealed_in.trim();
    let (digests, report) = digests_keeping_report(kind, dir, missing)?;
    let fields = fields(kind, sealed_in, &digests);
    key.report_seal_holds(seal, &fields.iter().map(String::as_str).collect::<Vec<_>>())?;
    let place = if sealed_in == folder_id(dir)? {
        Place::Here
    } else {
        Place::Elsewhere
    };
    Ok((digests, place, report))
}
