//! What changed in the app's folder during a turn of the AI coding tool's, seen by looking at the files twice
//! (backlog 0907; ADR-122 and ADR-159, Later, 25 December 2026).
//!
//! The hook record knows a file changed when the tool used its editor. A command changes files too (`sed -i`,
//! `git checkout`, a script), and until now nothing showed it. So the hook looks at the files git tracks in the
//! app's folder at a turn's first command or file write, before it runs, and again at the turn's end, and the
//! line written at the end names the files whose contents differ.
//!
//! **What it can show, and what it cannot.** A file that differs was changed by something between the two looks:
//! a command of the tool's, the person in their editor, a formatter, or another session in the same folder. The
//! looks cannot say which, so a changed file never makes a claim contradicted. A file changed and changed back
//! between them reads as unchanged. A file git does not track is not looked at. And the note of the first look is
//! a file the tool could rewrite, as it could the record: this is a help to a reader, not proof.
//!
//! **What is kept, and where.** Between the two looks, a note in a folder of its own beside the hook records',
//! outside the app's folder, holding a fingerprint of each file's path and of its contents and never a name. It is removed at the turn's
//! end. The record's line holds the names of the files that changed, each cut short and with any key cut, as a
//! file write's line is, and at most `MOST_NAMED` of them.
//!
//! **How the list of files is had.** From `sv_check::git::ls_files`, which runs no program the repository names
//! (ADR-032), and each file is read here. Never `git status` or `git diff`, which can run one.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The key, on the line written at a turn's end, of what the two looks showed.
pub const COMPARED: &str = "compared";

/// The key, on the line written before a call, that says the turn's first look was taken there.
pub const COMPARES: &str = "compares";

/// The most files a look reads. Past it the turn is not compared, and its end line says so.
pub const MOST_FILES: usize = 20_000;

/// The most the files of one look may hold together, by their sizes. Past it the turn is not compared.
pub const MOST_BYTES: u64 = 128 * 1024 * 1024;

/// The most changed files a line names. The rest are counted.
pub const MOST_NAMED: usize = 100;

/// The most of a file's name a line keeps.
const NAME_CHARS: usize = 200;

/// How much of a file is read at a time.
const PIECE: usize = 1024 * 1024;

/// The most of a note that is read back: room for `MOST_FILES` entries, and no more.
const MOST_NOTE: u64 = 4 * 1024 * 1024;

/// How long a note of this app's may lie before a later first look clears it: a turn that never ended in the
/// record (the person stopped it, or closed the tool) leaves its note behind.
const STALE: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 60 * 60);

/// Why a turn was not compared, as a line says it: the folder is not a git repository, or git could not list it.
pub const NOT_GIT: &str = "not-git";
/// Git tracks more files there than `MOST_FILES`.
pub const TOO_MANY: &str = "too-many";
/// The files git tracks there are larger together than `MOST_BYTES`.
pub const TOO_LARGE: &str = "too-large";
/// The note of the first look could not be read back.
pub const NO_START: &str = "start-not-read";
/// What a reader keeps for a reason that is none of these.
pub const OTHER: &str = "other";

/// A look at the folder: each file git tracks, by a fingerprint of its path, with a fingerprint of its contents
/// and its name; or why no look was taken.
enum Look {
    Files(Vec<(String, String, String)>),
    Not(&'static str),
}

/// The first sixteen characters of a SHA-256, which is all a fingerprint here needs: it is compared with one
/// other, of the same file, a moment later.
fn print(data: &[u8]) -> String {
    let mut whole = crate::plain::sha256(data);
    whole.truncate(16);
    whole
}

/// A fingerprint of what is at `path`: a file's contents, a link's target (never what it points to), or that it
/// is not there, is something else, or could not be read. `piece` is the room a file is read into.
fn contents(path: &Path, piece: &mut [u8]) -> String {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => match std::fs::read_link(path) {
            Ok(target) => format!("l{}", print(target.to_string_lossy().as_bytes())),
            Err(_) => "unread".to_owned(),
        },
        Ok(meta) if meta.is_file() => match of_file(path, piece) {
            Ok(print) => format!("f{print}"),
            Err(_) => "unread".to_owned(),
        },
        Ok(_) => "other".to_owned(),
        Err(_) => "absent".to_owned(),
    }
}

/// A file's fingerprint, read a piece at a time, so a large file is never held whole: the fingerprint of the
/// pieces' fingerprints. The pieces are hashed by the SHA-256 `sv`'s seals use, which uses the processor's own
/// instructions for it where there are any: a look reads every tracked file, twice a turn, before the tool's
/// call goes ahead, so its speed is felt.
fn of_file(path: &Path, piece: &mut [u8]) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut prints = String::new();
    loop {
        let mut filled = 0;
        loop {
            // Nothing is read at the file's end, nor into a piece that is full.
            match file.read(&mut piece[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        if filled == 0 {
            break;
        }
        prints.push_str(&sv_check::report_seal::sha256(&piece[..filled]));
    }
    Ok(print(prints.as_bytes()))
}

fn look(app: &Path) -> Look {
    look_within(app, MOST_FILES, MOST_BYTES)
}

/// A look that reads at most `most_files` files, holding at most `most_bytes` together.
fn look_within(app: &Path, most_files: usize, most_bytes: u64) -> Look {
    let Some(names) = sv_check::git::ls_files(app) else {
        return Look::Not(NOT_GIT);
    };
    if names.len() > most_files {
        return Look::Not(TOO_MANY);
    }
    let mut together = 0u64;
    for name in &names {
        if let Ok(meta) = std::fs::symlink_metadata(app.join(name))
            && meta.is_file()
        {
            together = together.saturating_add(meta.len());
            if together > most_bytes {
                return Look::Not(TOO_LARGE);
            }
        }
    }
    // One piece of room for every file of the look.
    let mut piece = vec![0u8; PIECE];
    Look::Files(
        names
            .into_iter()
            .map(|name| {
                let found = contents(&app.join(&name), &mut piece);
                (print(name.as_bytes()), found, name)
            })
            .collect(),
    )
}

/// The folder the notes are kept in, beside the hook records' folder as the pass-through's records are: never
/// among the records themselves, where a reader takes every file for a record.
pub const FOLDER: &str = "hook-turns";

/// Where the note of a session's first look is kept, for the app whose record is at `record`: in `FOLDER`, named
/// by the record's own name and a fingerprint of the session, so the name tells nothing of either.
pub fn note_of(record: &Path, session: &str) -> Option<PathBuf> {
    let stem = record.file_stem()?.to_str()?;
    Some(
        record
            .parent()?
            .parent()?
            .join(FOLDER)
            .join(format!("{stem}.{}.turn", print(session.as_bytes()))),
    )
}

/// Opens the note at `path` for reading and writing, as a plain file of the person's own, never through a link.
fn open(path: &Path, create: bool) -> Result<std::fs::File> {
    crate::plain::refuse_link(
        path,
        "Remove the link; sv keeps its note of a turn only as a plain file.",
    )?;
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && !meta.is_file()
    {
        bail!(
            "{} is not an ordinary file, so sv does not keep its note of a turn there. Remove it.",
            path.display()
        );
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(create);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
    }
    options
        .open(path)
        .with_context(|| format!("opening {}", path.display()))
}

/// Whether a note this old is cleared.
fn is_stale(age: std::time::Duration) -> bool {
    age > STALE
}

/// Clears this app's notes that have lain longer than `STALE`: those beside `note` whose names begin as it does.
/// Only files this module wrote, by their names, and never a link.
fn clear_stale(note: &Path) {
    let (Some(folder), Some(name)) = (note.parent(), note.file_name().and_then(|n| n.to_str()))
    else {
        return;
    };
    let Some((stem, _)) = name.split_once('.') else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let other = entry.file_name();
        let Some(other) = other.to_str() else {
            continue;
        };
        let ours = other
            .strip_prefix(stem)
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|rest| rest.strip_suffix(".turn"))
            .is_some_and(|session| {
                session.len() == 16 && session.bytes().all(|b| b.is_ascii_hexdigit())
            });
        if !ours || other == name {
            continue;
        }
        let old = std::fs::symlink_metadata(entry.path()).is_ok_and(|meta| {
            meta.is_file()
                && meta
                    .modified()
                    .ok()
                    .and_then(|at| at.elapsed().ok())
                    .is_some_and(is_stale)
        });
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The turn's first look, kept in the note at `note`: `true` when it was taken now, `false` when the note holds
/// one already (this turn's, taken at an earlier call). Under a lock, so two calls made at once take one look and
/// the second waits for it.
pub fn begin(app: &Path, note: &Path, at: &str) -> Result<bool> {
    let folder = note.parent().context("the note has no folder")?;
    std::fs::create_dir_all(folder).with_context(|| format!("making {}", folder.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
    }
    let mut file = open(note, true)?;
    file.lock()
        .with_context(|| format!("locking {}", note.display()))?;
    if file.metadata().is_ok_and(|m| m.len() > 0) {
        return Ok(false);
    }
    clear_stale(note);
    let body = match look(app) {
        Look::Files(files) => {
            let files: BTreeMap<String, String> = files
                .into_iter()
                .map(|(path, contents, _)| (path, contents))
                .collect();
            json!({ "at": at, "files": files })
        }
        Look::Not(why) => json!({ "at": at, "not": why }),
    };
    file.write_all(body.to_string().as_bytes())
        .with_context(|| format!("writing {}", note.display()))?;
    Ok(true)
}

/// The turn's second look, set against the note at `note`, which is then removed: what a turn's end line keeps
/// under `COMPARED`, or `None` when no first look was taken (the turn ran no command and wrote no file).
pub fn end(
    app: &Path,
    note: &Path,
    rules: &sv_check::secrets::SecretRules,
) -> Result<Option<Value>> {
    if std::fs::symlink_metadata(note).is_err() {
        return Ok(None);
    }
    let mut file = open(note, false)?;
    file.lock()
        .with_context(|| format!("locking {}", note.display()))?;
    let mut text = String::new();
    let read = (&mut file).take(MOST_NOTE + 1).read_to_string(&mut text);
    // The note is used once. Removed, or emptied where it cannot be removed, so the next turn takes its own look.
    if std::fs::remove_file(note).is_err() {
        let _ = file.set_len(0);
        let _ = file.seek(SeekFrom::Start(0));
    }
    if text.is_empty() {
        return Ok(None);
    }
    let then: Value = match read {
        Ok(n) if n as u64 <= MOST_NOTE => serde_json::from_str(&text).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let since = sv_check::text::cut_with_count(then["at"].as_str().unwrap_or_default(), 40);
    if let Some(why) = then["not"].as_str() {
        return Ok(Some(json!({ "since": since, "not": known(why) })));
    }
    let Some(then) = then["files"].as_object() else {
        return Ok(Some(json!({ "since": since, "not": NO_START })));
    };
    let now = match look(app) {
        Look::Files(files) => files,
        Look::Not(why) => return Ok(Some(json!({ "since": since, "not": why }))),
    };
    let mut changed: Vec<&str> = now
        .iter()
        .filter(|(path, contents, _)| then.get(path).and_then(Value::as_str) != Some(contents))
        .map(|(_, _, name)| name.as_str())
        .collect();
    changed.sort_unstable();
    let listed: std::collections::BTreeSet<&str> =
        now.iter().map(|(path, _, _)| path.as_str()).collect();
    let gone = then
        .keys()
        .filter(|path| !listed.contains(path.as_str()))
        .count();
    let mut compared = json!({
        "since": since,
        "files": now.len(),
        "changed": changed
            .iter()
            .take(MOST_NAMED)
            .map(|name| shown(name, rules))
            .collect::<Vec<_>>(),
    });
    if changed.len() > MOST_NAMED {
        compared["more"] = json!(changed.len() - MOST_NAMED);
    }
    if gone > 0 {
        compared["gone"] = json!(gone);
    }
    Ok(Some(compared))
}

/// A file's name as a line keeps it: on one line, with any key cut, cut short.
fn shown(name: &str, rules: &sv_check::secrets::SecretRules) -> String {
    let (redacted, _) = sv_check::secrets::redact_text(rules, name);
    let one_line: String = redacted
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    sv_check::text::cut_with_count(one_line.trim(), NAME_CHARS)
}

/// A reason from the short list, or `OTHER`: a note and a record are files, and what is in one could be anything.
fn known(why: &str) -> &'static str {
    [NOT_GIT, TOO_MANY, TOO_LARGE, NO_START]
        .into_iter()
        .find(|known| *known == why)
        .unwrap_or(OTHER)
}

/// What the hook does around a turn, for the `line` it is about to write for the app at `app`, whose record is at
/// `record`: before a call, the turn's first look when none is noted yet; at the turn's end, the second look and
/// what the two showed. A helper's own end is not a turn's end.
pub fn around(
    line: &mut Value,
    app: &Path,
    record: &Path,
    rules: &sv_check::secrets::SecretRules,
) -> Result<()> {
    let Some(note) = line["session"]
        .as_str()
        .and_then(|session| note_of(record, session))
    else {
        return Ok(());
    };
    match line["event"].as_str() {
        Some(crate::hook_record::BEFORE) => {
            let at = line["at"].as_str().unwrap_or_default().to_owned();
            if begin(app, &note, &at)? {
                line[COMPARES] = json!(true);
            }
        }
        Some("Stop") if line.get(crate::hook_record::HELPER).is_none() => {
            if let Some(compared) = end(app, &note, rules)? {
                line[COMPARED] = compared;
            }
        }
        _ => {}
    }
    Ok(())
}

/// What a turn's end line says the two looks showed, as a reader takes it: every word of it read as text that
/// could be anything, and held to this module's own limits again.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Compared {
    /// When the first look was taken, by `sv`'s clock.
    pub since: String,
    /// Why the turn was not compared, when it was not: one of this module's reasons.
    pub not: Option<&'static str>,
    /// How many files the second look read.
    pub files: usize,
    /// The files whose contents differed, or that were not listed at the first look, by name.
    pub changed: Vec<String>,
    /// How many more changed than are named.
    pub more: usize,
    /// How many files of the first look the second did not list. Their names were never kept.
    pub gone: usize,
}

impl Compared {
    /// Whether every file that changed is named: nothing cut from the list, and nothing gone unnamed.
    pub fn names_all(&self) -> bool {
        self.not.is_none() && self.more == 0 && self.gone == 0
    }

    /// Why the turn was not compared, in words that follow "because ".
    pub fn why_not(&self) -> Option<&'static str> {
        Some(match self.not? {
            NOT_GIT => "the folder is not a git repository, or git could not list its files",
            TOO_MANY => "git tracks more files there than the hook compares",
            TOO_LARGE => "the files git tracks there are larger together than the hook compares",
            NO_START => {
                "the hook's note of how the files stood at the turn's first call could not be read"
            }
            _ => "of something av has no words for",
        })
    }
}

/// The comparison a line holds, when it holds one.
pub fn compared_of(line: &Value) -> Option<Compared> {
    let held = line.get(COMPARED)?.as_object()?;
    let count = |key: &str| {
        held.get(key)
            .and_then(Value::as_u64)
            .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX))
    };
    Some(Compared {
        since: sv_check::text::cut_with_count(
            held.get("since")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            40,
        ),
        not: held.get("not").and_then(Value::as_str).map(known),
        files: count("files"),
        changed: held
            .get("changed")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .take(MOST_NAMED)
                    .map(|name| sv_check::text::cut_with_count(name, NAME_CHARS))
                    .collect()
            })
            .unwrap_or_default(),
        more: count("more"),
        gone: count("gone"),
    })
}

#[cfg(test)]
#[path = "turn_files_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "turn_files_edges_tests.rs"]
mod edges_tests;
