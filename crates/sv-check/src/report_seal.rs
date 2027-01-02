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
    /// In the folder it is in, and the tool has sealed a newer report there since (23 December 2026): an earlier
    /// report, put back in the newer one's place. Still the tool's and unchanged, and not what the tool last found.
    Earlier,
}

/// Why an earlier report put back is not taken as the folder's report, as the end of a sentence beginning "<tool>
/// cannot show it wrote this report:".
pub const EARLIER: &str = "it is an earlier report of this folder: a newer one has been sealed here since, and \
                           this one was put back in its place; write the report again";

/// The folder, beside the report key in `keys`, where the seal of the newest report sealed in each folder is kept.
/// What each tool says after telling a person that a seal holds (`av verify` since 23 December 2026; `cv verify` and
/// `sv explain` since backlog 0862). "Nothing has changed it since" alone says more than a seal shows: the key is a
/// plain file, so anything that runs as the owner can change a report and seal it again.
pub const WHAT_A_SEAL_RESTS_ON: &str = "What that rests on: the seal is made with a key kept in a file on this \
    computer, which anything that runs as you can read, your AI coding tool included. So it shows the report was not \
    changed by accident, or by anything without that key. It cannot show that the tool did not change the report and \
    seal it again.";

pub const NEWEST_FOLDER: &str = "newest-seals";

/// Where the seal of the newest report of `kind` sealed in the folder `here` (a `folder_id`) is kept.
fn newest_path(keys: &Path, kind: &Kind, here: &str) -> PathBuf {
    let name = sha256(format!("{}\n{here}", kind.label).as_bytes());
    keys.join(NEWEST_FOLDER).join(&name[..32])
}

/// Keeps `seal` as the newest of `kind` sealed in `here`, in a file only its owner may read.
fn keep_newest(keys: &Path, kind: &Kind, here: &str, seal: &str) -> Result<(), String> {
    let path = newest_path(keys, kind, here);
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return Err("the place for the newest seal has no name".to_owned());
    };
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("{} could not be made: {e}", dir.display()))?;
    keep_folder_private(dir)?;
    write_private_without_following(dir, name, format!("{seal}\n").as_bytes())
        .map_err(|e| e.to_string())
}

/// Whether a newer report of `kind` than the one sealed with `seal` has been sealed in `here`. `false` when nothing
/// was kept for the folder: a report sealed before 23 December 2026, when this began to be kept, or a record
/// removed since. A record that cannot be read as one counts as none.
fn newer_sealed(keys: &Path, kind: &Kind, here: &str, seal: &str) -> bool {
    let path = newest_path(keys, kind, here);
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_MARKER_BYTES) {
        return false;
    }
    std::fs::read_to_string(&path)
        .ok()
        .map(|kept| kept.trim().to_owned())
        .is_some_and(|kept| !kept.is_empty() && kept != seal.trim())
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
    // Which report is the folder's newest is kept beside the key (23 December 2026): a seal says a report is the
    // tool's and unchanged, and said the same of an earlier report put back over a later one. Kept before the
    // marker is written: were it not kept, this report would later read as an earlier one, so it is not sealed.
    keep_newest(keys, kind, &here, &seal)?;
    Ok((marker_text(sentence, &here, &seal), made))
}

/// Why a report is not shown to be the tool's. The words are the same either way, the end of a sentence beginning
/// "<tool> cannot show it wrote this report:"; which of the two it is, is for a caller that acts on it (backlog 0923).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotShown {
    /// This computer could not look: there is no folder for its keys, or what is where the report key belongs cannot be
    /// read as one. It says nothing of the report, and nothing in the report can bring it about.
    CouldNotLook(String),
    /// It looked, and the report is not shown to be one the tool wrote here, unchanged. A seal made with another key is
    /// this too, and so is a report on a computer with no report key: the one question is whether this computer wrote it.
    Looked(String),
}

impl std::fmt::Display for NotShown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (NotShown::CouldNotLook(why) | NotShown::Looked(why)) = self;
        f.write_str(why)
    }
}

/// What is wrong with a report, said of the report. What is wrong with the key is named `CouldNotLook` where it is read.
impl From<String> for NotShown {
    fn from(why: String) -> NotShown {
        NotShown::Looked(why)
    }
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
) -> Result<(Digests, Place, Vec<u8>), NotShown> {
    let tool = kind.tool;
    let meta = std::fs::symlink_metadata(marker)
        .map_err(|_| format!("the folder holds no marker of {tool}'s"))?;
    if !meta.is_file() || meta.len() > MAX_MARKER_BYTES {
        return Err(format!("its marker is not one {tool} writes").into());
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
    let key = match Key::load_named(keys, REPORT_KEY_FILE).map_err(NotShown::CouldNotLook)? {
        Some(key) => key,
        None => {
            return Err(format!(
                "this computer has no report key to check its seal with, so it was written on \
                 another computer, or not by {tool}"
            )
            .into());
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
    let place = if sealed_in != folder_id(dir)? {
        Place::Elsewhere
    } else if newer_sealed(keys, kind, sealed_in, seal) {
        Place::Earlier
    } else {
        Place::Here
    };
    Ok((digests, place, report))
}

/// Why a file was not written: what was being done to which file, and the error underneath.
#[derive(Debug)]
pub struct NotWritten {
    /// "<path> could not be created" or "<path> could not be written".
    pub what: String,
    pub why: std::io::Error,
}

impl std::fmt::Display for NotWritten {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.what, self.why)
    }
}

/// Writes `name` in `dir` without following a link at that name: the bytes go to a file that did not exist before
/// (`create_new` refuses a link as it refuses anything already there), which is then renamed over `name`. A link
/// put at `name`, before or after anything looked, is replaced, never written through. One home for it, for `sv`,
/// `cv`, and `av` (23 December 2026): `cv` and `av` wrote their reports with a plain write until then, and `cv`'s
/// default report folder is inside the folder it checks, so a link an app shipped there was written through.
pub fn write_without_following(dir: &Path, name: &str, contents: &[u8]) -> Result<(), NotWritten> {
    write_new(dir, name, contents, false)
}

/// As `write_without_following`, for a file only its owner may read: made that way from the start (mode 0600 where
/// the system has modes), never opened wide and closed after. For `av`'s report, which says what the records say,
/// and they are the owner's alone (23 December 2026).
pub fn write_private_without_following(
    dir: &Path,
    name: &str,
    contents: &[u8],
) -> Result<(), NotWritten> {
    write_new(dir, name, contents, true)
}

/// Makes the folder `dir` its owner's alone (mode 0700) where the system has modes; nothing elsewhere.
pub fn keep_folder_private(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("{} could not be made yours alone: {e}", dir.display()))?;
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

fn write_new(dir: &Path, name: &str, contents: &[u8], private: bool) -> Result<(), NotWritten> {
    let target = dir.join(name);
    let staging = dir.join(format!(".{name}.sv-{}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = options.open(&staging).map_err(|why| NotWritten {
        what: format!("{} could not be created", staging.display()),
        why,
    })?;
    let written = std::io::Write::write_all(&mut file, contents).and_then(|()| file.sync_all());
    drop(file);
    if let Err(why) = written.and_then(|()| std::fs::rename(&staging, &target)) {
        let _ = std::fs::remove_file(&staging);
        return Err(NotWritten {
            what: format!("{} could not be written", target.display()),
            why,
        });
    }
    Ok(())
}

/// Whether `name` is one of `ours` part-written by `write_without_following` (`.report.json.sv-4321`): what a run
/// stopped while writing leaves, and what a run writing at that moment has. Seen when two runs started together:
/// the second found the first's marker half-written, in a folder not yet marked, and called the folder someone
/// else's.
pub fn is_staging(name: &str, ours: &[&str]) -> bool {
    name.strip_prefix('.')
        .and_then(|rest| rest.rsplit_once(".sv-"))
        .is_some_and(|(base, pid)| {
            ours.contains(&base) && !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Makes ready the folder `out` for `tool`'s report, whose files and marker are `ours`: makes it when it is not
/// there, and otherwise refuses one that is a link, is not a folder, could not be read in full, or holds anything
/// but `ours`, so the tool never writes over a person's own files or through a link to somewhere else. A file of
/// `ours` left part-written by a run that was stopped is removed.
pub fn folder_for_report(out: &Path, tool: &str, ours: &[&str]) -> Result<(), String> {
    let meta = match std::fs::symlink_metadata(out) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return std::fs::create_dir_all(out)
                .map_err(|e| format!("{} could not be made: {e}", out.display()));
        }
        Err(e) => return Err(format!("{} could not be looked at: {e}", out.display())),
    };
    if meta.file_type().is_symlink() {
        return Err(format!(
            "{} is a link, so {tool} will not write its report through it; remove the link, or give --out a folder \
             of your own",
            out.display()
        ));
    }
    if !meta.is_dir() {
        return Err(format!("{} is not a folder", out.display()));
    }
    let entries = std::fs::read_dir(out)
        .map_err(|e| format!("{} could not be opened: {e}", out.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("{} could not be read in full: {e}", out.display()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if is_staging(&name, ours) {
            std::fs::remove_file(entry.path())
                .map_err(|e| format!("{} could not be removed: {e}", entry.path().display()))?;
        } else if !ours.contains(&name.as_ref()) {
            return Err(format!(
                "{} holds files {tool} did not write, so {tool} will not write its report there; give --out a new \
                 folder",
                out.display()
            ));
        }
    }
    Ok(())
}

/// Removes `name` from the report folder `dir` when it is there as a file or as a link (the link itself, never what
/// it points to): a marker or a page from an earlier run that is not true of what is about to be written.
pub fn remove_earlier(dir: &Path, name: &str) -> Result<(), String> {
    let path = dir.join(name);
    if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_dir()) {
        std::fs::remove_file(&path)
            .map_err(|e| format!("{} could not be removed: {e}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "report_seal_earlier_tests.rs"]
mod earlier_tests;

#[cfg(test)]
#[path = "report_seal_lines_tests.rs"]
mod lines_tests;
