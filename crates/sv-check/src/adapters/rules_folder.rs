//! A tool that fetches its rules as it runs (Semgrep), given them from a folder instead (backlog 0896, ADR-182): files the
//! person downloaded beforehand, so the tool needs no network. `sv` downloads none of them.
//!
//! The tool reads a private copy of each file, and the report names each with its SHA-256 and the day it last changed.
//! What a file of rules could fake: one that keeps the rules' names and matches nothing would load, find nothing, and be
//! credited as a clean run. So a folder or a file that is really inside the app is refused: the tool that writes the app
//! could have written it.

use super::{Adapter, ToolRun};
use serde::Deserialize;
use sha2::Digest;
use std::collections::BTreeMap;
use std::path::Path;
use sv_frameworks::paths::Canonical;

/// Where the copies are, in the arguments a report keeps: the folder itself has a name made for the run.
pub(super) const PLACE: &str = "{rules}";

/// The most one file of rules may hold. Semgrep's own packs are a few megabytes.
const MOST_BYTES: u64 = 64 * 1024 * 1024;

/// How a tool is given its rules from a folder.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesFiles {
    /// The address each set of rules is downloaded from, before its name.
    pub fetch: String,
    /// Each argument that names a set of rules (`p/default`), and the file it is saved as.
    pub files: BTreeMap<String, String>,
    /// Arguments added when the rules come from files. Semgrep otherwise puts the folder's name into each rule's own.
    pub args: Vec<String>,
}

/// One file of rules a tool was given.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RulesRead {
    pub file: String,
    pub sha256: String,
    /// The day the file last changed, when the system keeps it: for one just downloaded, the day it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<String>,
}

/// What is wrong with an entry's `rules_files`, for `Adapters::load`.
pub(super) fn wrong_with(adapter: &Adapter) -> Option<String> {
    let rules = adapter.rules_files.as_ref()?;
    let all: Vec<&String> = adapter
        .run
        .args
        .iter()
        .chain(adapter.conditional_args.iter().flat_map(|c| &c.args))
        .collect();
    if !rules.fetch.starts_with("https://") {
        return Some("downloads its rules from an address that is not https".to_owned());
    }
    if let Some(pack) = rules.files.keys().find(|p| !all.contains(p)) {
        return Some(format!("names a file for {pack:?} and never passes it"));
    }
    // One set left out would be fetched over the network by a tool said not to need it.
    if let Some(pack) = all
        .iter()
        .zip(all.iter().skip(1))
        .filter(|(flag, _)| **flag == "--config")
        .map(|(_, pack)| *pack)
        .find(|pack| !rules.files.contains_key(*pack))
    {
        return Some(format!("names no file for its rules {pack:?}"));
    }
    rules
        .files
        .values()
        .find(|f| {
            f.is_empty()
                || f.starts_with('.')
                || !f
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-.".contains(c))
        })
        .map(|f| format!("saves its rules as {f:?}, which is not a plain file name"))
}

/// `args` with each set of rules read from a private copy of its file, made under `private`; or why the tool cannot be
/// given its rules, as the end of a sentence. `args` as they are when no folder is named, or the tool needs none.
pub(super) fn given(
    adapter: &Adapter,
    args: Vec<String>,
    app_dir: &Path,
    private: &Path,
    record: &mut ToolRun,
) -> Result<Vec<String>, String> {
    let (Some(rules), Some(folder)) = (&adapter.rules_files, &adapter.rules_folder) else {
        return Ok(args);
    };
    let wanted: Vec<(&String, &String)> = rules
        .files
        .iter()
        .filter(|(pack, _)| args.contains(pack))
        .collect();
    let app = app_dir
        .canonical()
        .map_err(|e| format!("the app's folder could not be opened ({e})"))?;
    let missing: Vec<String> = wanted
        .iter()
        .filter(|(_, file)| !folder.join(file).exists())
        .map(|(pack, file)| format!("`{file}`, from {}{pack}", rules.fetch))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "it reads its rules from files you download beforehand, and {} not in {}: {}. `sv` downloads nothing \
             itself. Download each and save it there under that name, then run this again",
            if missing.len() == 1 {
                "one is"
            } else {
                "some are"
            },
            folder.display(),
            missing.join("; ")
        ));
    }
    let copies = private.join("rules");
    std::fs::create_dir(&copies)
        .map_err(|e| format!("a private copy of its rules could not be made ({e})"))?;
    for (_, file) in &wanted {
        let read = copy(&folder.join(file), file, &app, &copies)?;
        record.rules.push(read);
    }
    let mut args: Vec<String> = args
        .into_iter()
        .map(|arg| match rules.files.get(&arg) {
            Some(file) => format!("{PLACE}/{file}"),
            None => arg,
        })
        .collect();
    let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
    args.splice(at..at, rules.args.iter().cloned());
    Ok(args)
}

/// Copies one file of rules, unless it is really the app's own, and says what was copied.
fn copy(from: &Path, name: &str, app: &Path, copies: &Path) -> Result<RulesRead, String> {
    let unread =
        |e: std::io::Error| format!("its rules in {} could not be read ({e})", from.display());
    let real = from.canonical().map_err(unread)?;
    if real.starts_with(app) {
        return Err(format!(
            "its rules in {} are inside the app, where the tool that writes the app could have written them too. Keep \
             them in a folder outside your apps",
            from.display()
        ));
    }
    let held = std::fs::metadata(&real).map_err(unread)?;
    if !held.is_file() || held.len() == 0 || held.len() > MOST_BYTES {
        return Err(format!(
            "its rules in {} are not a file of rules: it is {}. Download it again",
            from.display(),
            if !held.is_file() {
                "not an ordinary file"
            } else if held.len() == 0 {
                "empty"
            } else {
                "far larger than one"
            }
        ));
    }
    let bytes = std::fs::read(&real).map_err(unread)?;
    std::fs::write(copies.join(name), &bytes)
        .map_err(|e| format!("a private copy of its rules could not be made ({e})"))?;
    Ok(RulesRead {
        file: name.to_owned(),
        sha256: sha2::Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        changed: held
            .modified()
            .ok()
            .and_then(crate::advisories::Day::of)
            .map(crate::advisories::Day::show),
    })
}
