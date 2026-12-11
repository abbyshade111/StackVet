//! `sv audit --out DIR`: the comparison with an advisory database as `DIR/audit.json`, in `report.json`'s own shape
//! (ADR-160, backlog 0758), so a program that tracks a report's findings by fingerprint can track an audit's.
//!
//! What is in it comes from `assemble::advisory_part`, the function `sv report` takes its own advisory part from, and its
//! findings are given their fingerprints by `sv_check::review::fill_fingerprints`, as a report's are. The file carries
//! no seal: it records one comparison for a program to track, as the words on the terminal record it for a person.

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The file's name in the folder `--out` names.
pub const FILE: &str = "audit.json";

/// What `kind` says, so an audit is never taken for a report.
pub const KIND: &str = "audit";

/// The comparison as `audit.json` holds it.
pub fn value(app_dir: &Path, part: crate::assemble::AdvisoryPart) -> Value {
    let mut findings = part.findings;
    sv_check::review::fill_fingerprints(app_dir, &mut findings);
    json!({
        "kind": KIND,
        "report_format": sv_report::json::REPORT_FORMAT,
        "sv": sv_report::MadeBy {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: env!("SV_GIT_COMMIT").to_owned(),
            uncommitted_changes: option_env!("SV_GIT_DIRTY").is_some(),
        },
        "findings": findings,
        "examined": [part.examined],
        "gaps": part.gaps,
    })
}

/// Compares the app's packages with the database, as `sv report` does, and writes the result as `out/audit.json`,
/// making `out` when it is not there. Returns the file's path.
pub fn write(
    out: &Path,
    app_dir: &Path,
    listing: &sv_scan::files::Listing,
    database_dir: Option<&Path>,
    time_frames: Option<&sv_manifest::FixWithinDays>,
) -> Result<PathBuf> {
    // The same list of packages `sv report` compares: the whole app, folders set apart included, since naming a folder
    // there changes where a finding is listed, never whether it counts.
    let bill_of_materials = sv_check::sbom::build_in(listing);
    let part = crate::assemble::advisory_part(
        database_dir,
        &bill_of_materials,
        time_frames,
        "`sv audit` was given no advisory database (--advisories, or the folder SV_ADVISORY_DIR names).",
    )?;
    let mut text =
        serde_json::to_string_pretty(&value(app_dir, part)).expect("an audit serializes");
    text.push('\n');
    std::fs::create_dir_all(out).with_context(|| format!("making {}", out.display()))?;
    crate::write_without_following(out, FILE, text.as_bytes())
        .with_context(|| format!("writing {FILE} in {}", out.display()))?;
    Ok(out.join(FILE))
}
