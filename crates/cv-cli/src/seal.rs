//! The seal on a report folder `cv` wrote (backlog 0735; ADR-157, Later, 10 December 2026), made and checked by the
//! same code as `sv`'s (`sv_check::report_seal`), under this computer's same report key.
//!
//! `cv`'s marker is its own, `.configvet-report`, so `sv`'s MCP server never offers a report of `cv`'s as one of
//! `sv`'s, and each kind of report seals its own files under its own label, so a seal of one can never hold for
//! another. `cv verify <folder>` checks a seal: that `cv` on this computer wrote these files and nothing has changed
//! them since. A report written on another computer cannot be checked here, and says so.

use std::path::{Path, PathBuf};
use sv_check::report_seal::{self as shared, Kind, NotShown, Place};

/// The marker `cv` writes, last, into a report folder it sealed.
pub const MARKER: &str = ".configvet-report";

/// What the marker says above the seal.
const SENTENCE: &str = "This folder is a report cv (ConfigVet) wrote. `cv verify <this folder>` checks that \
                        nothing has changed it since.\n";

/// The files of `cv check`'s report, in the order they are sealed: the data, the SARIF, and the four pages (backlog
/// 0735, the owner's choice of 10 December 2026).
pub const CHECK_FILES: [&str; 6] = [
    "report.json",
    "report.sarif",
    "report.html",
    "security.md",
    "fix-now.md",
    "not-examined.md",
];

/// The files of `cv live`'s report: the data and the same four pages.
pub const LIVE_FILES: [&str; 5] = [
    "report.json",
    "report.html",
    "security.md",
    "fix-now.md",
    "not-examined.md",
];

const CHECK: Kind = Kind {
    tool: "cv",
    a_tool: "a cv",
    label: "cv-check-report-folder",
    files: &CHECK_FILES,
};

const LIVE: Kind = Kind {
    tool: "cv",
    a_tool: "a cv",
    label: "cv-live-report-folder",
    files: &LIVE_FILES,
};

/// Which of `cv`'s reports a folder holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Check,
    Live,
}

impl Report {
    fn kind(self) -> &'static Kind {
        match self {
            Report::Check => &CHECK,
            Report::Live => &LIVE,
        }
    }

    /// The files this report writes, the marker aside.
    pub fn files(self) -> &'static [&'static str] {
        self.kind().files
    }
}

/// Seals the report just written in `dir`: `written` is each file's name and the bytes `cv` wrote to it, sealed as
/// written rather than read back. The marker is written last. Gives where the report key is when this run made it.
/// `Err` says why it could not be sealed; the report itself stands either way.
pub fn seal(
    report: Report,
    dir: &Path,
    written: &[(&str, &[u8])],
) -> Result<Option<PathBuf>, String> {
    seal_with(&shared::key_folder(report.kind())?, report, dir, written)
}

/// `seal`, with the report key kept in `keys`.
fn seal_with(
    keys: &Path,
    report: Report,
    dir: &Path,
    written: &[(&str, &[u8])],
) -> Result<Option<PathBuf>, String> {
    let kind = report.kind();
    let (marker, made) = shared::marker_for(kind, keys, dir, SENTENCE, written)?;
    let path = dir.join(MARKER);
    if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
        return Err(format!(
            "{MARKER} is a link or a folder, so cv did not write its marker there"
        ));
    }
    // And never through a link put there since that look (`report_seal::write_without_following`).
    shared::write_without_following(dir, MARKER, marker.as_bytes())
        .map_err(|e| format!("{MARKER} could not be written: {}", e.why))?;
    Ok(made.then(|| keys.join(sv_check::seal::REPORT_KEY_FILE)))
}

/// Whether `cv` on this computer wrote the report in `dir` and nothing has changed it since, and in which folder it
/// was sealed; otherwise why not, as the end of a sentence beginning "cv cannot show it wrote this report:". The
/// folder must hold the marker and one report's files and nothing else.
pub fn verify(dir: &Path) -> Result<(Report, Place), NotShown> {
    verify_with(&keys()?, dir)
}

/// The bytes of `report.json` in a `cv check` report whose seal holds, as the seal was checked against them, with
/// where it was sealed and its seal line: what `cv export --oscal` reads (backlog 0735), with no second read of a file
/// that could have been replaced since.
pub fn proven_check_report(dir: &Path) -> Result<(Vec<u8>, Place, String), String> {
    let (report, place, bytes) = proven(dir).map_err(|why| why.to_string())?;
    if report != Report::Check {
        return Err("it is a report of cv live, which has no requirements to export".to_owned());
    }
    if place == Place::Earlier {
        return Err(shared::EARLIER.to_owned());
    }
    let marker = std::fs::read_to_string(dir.join(MARKER))
        .map_err(|e| format!("its marker cannot be read: {e}"))?;
    let seal = marker
        .lines()
        .find_map(|l| l.strip_prefix(shared::SEAL_LINE))
        .unwrap_or_default()
        .to_owned();
    Ok((bytes, place, seal))
}

/// The report in `dir`, where its seal holds: which of `cv`'s it is, where it was sealed, and the bytes of
/// `report.json` the seal was checked against. What the comparison with the last report reads (backlog 0900), with no
/// second read of a file that could have been replaced since.
pub fn proven(dir: &Path) -> Result<(Report, Place, Vec<u8>), NotShown> {
    verify_keeping(&keys()?, dir)
}

/// Where this computer's report key is kept, to check a seal with.
fn keys() -> Result<PathBuf, NotShown> {
    shared::key_folder(&CHECK).map_err(NotShown::CouldNotLook)
}

/// `verify`, with the report key kept in `keys`.
fn verify_with(keys: &Path, dir: &Path) -> Result<(Report, Place), NotShown> {
    verify_keeping(keys, dir).map(|(report, place, _)| (report, place))
}

/// `verify_with`, with the bytes of `report.json` the seal was checked against.
fn verify_keeping(keys: &Path, dir: &Path) -> Result<(Report, Place, Vec<u8>), NotShown> {
    let marker = dir.join(MARKER);
    if std::fs::symlink_metadata(&marker).is_err() {
        return Err(format!("the folder holds no {MARKER}, the marker cv writes").into());
    }
    let names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("the folder could not be opened: {e}"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != MARKER)
        .collect();
    let report = if names.iter().any(|n| n == "report.sarif") {
        Report::Check
    } else {
        Report::Live
    };
    if let Some(other) = names.iter().find(|n| !report.files().contains(&n.as_str())) {
        return Err(format!(
            "the folder holds {other}, which cv does not write in a report folder"
        )
        .into());
    }
    let missing = |name: &str| format!("{name} is missing");
    let (_, place, bytes) = shared::check(report.kind(), keys, dir, &marker, &missing)?;
    Ok((report, place, bytes))
}

#[cfg(test)]
#[path = "seal_tests.rs"]
mod seal_tests;
