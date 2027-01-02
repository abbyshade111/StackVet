//! The seal on a report folder `av report --out` wrote (backlog 0783; ADR-159, Later, 13 December 2026), made and
//! checked by the same code as `sv`'s and `cv`'s (`sv_check::report_seal`), under this computer's same report key.
//!
//! `av`'s marker is its own, `.agentvet-report`, and its files are sealed under a label of its own, so a seal of
//! `sv`'s or `cv`'s report can never hold for `av`'s, nor `av`'s for theirs. `av verify <folder>` checks a seal: that
//! `av` on this computer wrote these files and nothing has changed them since. A report written on another computer
//! cannot be checked here, and says so.

use std::path::{Path, PathBuf};
use sv_check::report_seal::{self as shared, Kind, NotShown, Place};

/// The marker `av` writes, last, into a report folder it sealed.
pub const MARKER: &str = ".agentvet-report";

/// What the marker says above the seal.
const SENTENCE: &str = "This folder is a report av (AgentVet) wrote. `av verify <this folder>` checks that \
                        nothing has changed it since.\n";

/// The files of `av report --out`, in the order they are sealed: the data, the SARIF, and the page (backlog 0783,
/// the owner's choice of 13 December 2026).
pub const FILES: [&str; 3] = ["report.json", "report.sarif", "report.md"];

const REPORT: Kind = Kind {
    tool: "av",
    a_tool: "an av",
    label: "av-report-folder",
    files: &FILES,
};

/// Where this computer's report key is kept, or why there is nowhere for it.
pub fn keys() -> Result<PathBuf, String> {
    shared::key_folder(&REPORT)
}

/// Seals the report just written in `dir`, under the report key kept in `keys`: `written` is each file's name and the
/// bytes `av` wrote to it, sealed as written rather than read back. The marker is written last. Gives where the
/// report key is when this run made it. `Err` says why it could not be sealed; the report itself stands either way.
pub(crate) fn seal_with(
    keys: &Path,
    dir: &Path,
    written: &[(&str, &[u8])],
) -> Result<Option<PathBuf>, String> {
    let (marker, made) = shared::marker_for(&REPORT, keys, dir, SENTENCE, written)?;
    let path = dir.join(MARKER);
    if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
        return Err(format!(
            "{MARKER} is a link or a folder, so av did not write its marker there"
        ));
    }
    // And never through a link put there since that look (`report_seal::write_without_following`).
    shared::write_private_without_following(dir, MARKER, marker.as_bytes())
        .map_err(|e| format!("{MARKER} could not be written: {}", e.why))?;
    Ok(made.then(|| keys.join(sv_check::seal::REPORT_KEY_FILE)))
}

/// Whether `av` on this computer wrote the report in `dir` and nothing has changed it since, and in which folder it
/// was sealed; otherwise why not, as the end of a sentence beginning "av cannot show it wrote this report:". The
/// folder must hold the marker and the report's files and nothing else.
pub fn verify(dir: &Path) -> Result<Place, NotShown> {
    verify_with(&keys().map_err(NotShown::CouldNotLook)?, dir)
}

/// `verify`, with the report key kept in `keys`.
pub(crate) fn verify_with(keys: &Path, dir: &Path) -> Result<Place, NotShown> {
    let marker = dir.join(MARKER);
    if std::fs::symlink_metadata(&marker).is_err() {
        return Err(format!("the folder holds no {MARKER}, the marker av writes").into());
    }
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("the folder could not be opened: {e}"))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != MARKER && !FILES.contains(&name.as_str()) {
            return Err(format!(
                "the folder holds {name}, which av does not write in a report folder"
            )
            .into());
        }
    }
    let missing = |name: &str| format!("{name} is missing");
    let (_, place, _) = shared::check(&REPORT, keys, dir, &marker, &missing)?;
    Ok(place)
}

#[cfg(test)]
#[path = "seal_tests.rs"]
mod seal_tests;

#[cfg(test)]
#[path = "seal_lines_tests.rs"]
mod lines_tests;
