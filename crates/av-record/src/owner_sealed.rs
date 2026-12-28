//! The seals a tool's commit added to `stackvet.toml` that hold for their entries, checked against the owner's review
//! key and list of trusted keys as `sv report` checks them (backlog 0839). Only `sv review` at the owner's own terminal
//! makes such a seal, so the entry is the owner's and the tool only committed it; the report then lists it once as that,
//! never as written in the owner's name. A seal is counted as the owner's only when it holds for the file as that
//! commit left it and was not in the file before the commit, so a seal copied from an older entry onto a new one is
//! never counted.

use std::path::Path;
use sv_check::git::changes::Commit;
use sv_check::owner_seals::OnEntry;
use sv_check::seal::Checker;

/// For one tool commit and one file that holds the owner's word: the seals it added that hold, and whether every entry
/// given as the owner's in the file is either sealed with a seal that holds or as it was before the commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Committed {
    pub commit: String,
    pub file: String,
    /// The seals the commit added that hold for their entries.
    pub new_holding: Vec<OnEntry>,
    /// Whether each `by = "owner"` in the file as the commit left it is on an entry the walk knows, and every such
    /// entry the commit added or changed has a seal that holds.
    pub owner_lines_held: bool,
}

/// Read for each tool commit in `commits` that added a line in the owner's name to `stackvet.toml` (or its old name).
/// A file git cannot give, or that does not read as a manifest, is left out, and its lines are listed as before.
pub fn read(app: &Path, commits: &[Commit], checker: &Checker) -> Vec<Committed> {
    let mut out = Vec::new();
    for c in commits.iter().filter(|c| c.tool.is_some()) {
        let mut files: Vec<&str> = c
            .added
            .iter()
            .filter(|(file, line)| {
                crate::groups::holds_the_owner_s_word(file) == Some(true)
                    && crate::groups::in_the_owner_s_name(true, line).is_some()
            })
            .map(|(file, _)| file.as_str())
            .collect();
        files.dedup();
        for file in files {
            if out
                .iter()
                .any(|o: &Committed| o.commit == c.hash && o.file == file)
            {
                continue;
            }
            if let Some(committed) = one(app, &c.hash, file, checker) {
                out.push(committed);
            }
        }
    }
    out
}

fn one(app: &Path, commit: &str, file: &str, checker: &Checker) -> Option<Committed> {
    let manifest = |parent: bool| -> Option<(String, sv_manifest::Manifest)> {
        let bytes = sv_check::git::file_at(app, commit, file, parent)?;
        let text = String::from_utf8(bytes).ok()?;
        let manifest = sv_manifest::Manifest::parse(&text, Path::new(file)).ok()?;
        Some((text, manifest))
    };
    let (text, at) = manifest(false)?;
    let now = sv_check::owner_seals::every(&at, checker);
    let before = manifest(true)
        .map(|(_, m)| sv_check::owner_seals::every(&m, checker))
        .unwrap_or_default();
    let new_holding: Vec<OnEntry> = now
        .iter()
        .filter(|e| e.holds && !before.iter().any(|b| b.seal == e.seal))
        .cloned()
        .collect();
    let owner_unheld_new = now.iter().any(|e| {
        e.by_owner && !e.holds && !before.iter().any(|b| b.by_owner && b.fields == e.fields)
    });
    let in_text = text
        .lines()
        .filter(|line| crate::groups::given_as_owner(line))
        .count();
    let known = now.iter().filter(|e| e.by_owner).count();
    Some(Committed {
        commit: commit.to_owned(),
        file: file.to_owned(),
        new_holding,
        owner_lines_held: !owner_unheld_new && in_text <= known,
    })
}

#[cfg(test)]
#[path = "owner_sealed_tests.rs"]
mod tests;
