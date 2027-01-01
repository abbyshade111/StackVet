//! `sv report --oscal` and `sv export --oscal`: a report `sv` can show it wrote, as OSCAL assessment results (ADR-156,
//! backlog 0678). The document itself is built by `sv_report::oscal`, which `cv` uses too (backlog 0735).
//!
//! Never written into the report folder: a folder holding anything `sv` does not write there is not a report folder of
//! `sv`'s (H6), and its seal could no longer be shown.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::path::{Path, PathBuf};
pub use sv_report::oscal::{Actor, OSCAL_VERSION, Provenance, Told, assessment_results, told};

/// Takes `--oscal FILE` out of `sv report`'s arguments, as `--fail-on` and `--baseline` take theirs.
pub fn take(args: &[String]) -> Result<(Option<PathBuf>, Vec<String>)> {
    let mut rest = Vec::new();
    let mut file = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--oscal" {
            let path = it
                .next()
                .context("--oscal needs the file to write the OSCAL assessment results to")?;
            if file.replace(PathBuf::from(path)).is_some() {
                bail!("--oscal is given twice: give one file");
            }
        } else {
            rest.push(arg.clone());
        }
    }
    Ok((file, rest))
}

/// The OSCAL document for the report in `report_dir`, when `sv` can show it wrote it; `app_dir`, when known, is read
/// for the app's commit now.
pub fn export(report_dir: &Path, app_dir: Option<&Path>) -> Result<String> {
    let (bytes, place) = crate::report_seal::proven_report_wherever(report_dir).map_err(|why| {
        anyhow::anyhow!(
            "sv cannot show it wrote the report in {}: {why}. An OSCAL file is written only from a report sv wrote \
             on this computer and nothing has changed since; write the report again, or pass --oscal to `sv report` \
             to write both in one run.",
            report_dir.display()
        )
    })?;
    let report: Value =
        serde_json::from_slice(&bytes).context("report.json is not JSON sv can read")?;
    let crosswalk: Value =
        sv_frameworks::data::read_json(&sv_frameworks::data::file("asvs-800-53-crosswalk.json"))?;
    let seal = sv_scan::ecosystems::report_marker_in(report_dir)
        .and_then(|m| std::fs::read_to_string(m).ok())
        .and_then(|text| {
            text.lines().find_map(|l| {
                l.strip_prefix(crate::report_seal::SEAL_LINE)
                    .map(str::to_owned)
            })
        });
    let app_commit = app_dir.and_then(|dir| {
        sv_check::git::app_commit(dir).map(|(commit, changed)| (commit, changed.unwrap_or(true)))
    });
    let provenance = Provenance {
        report_sha256: crate::bundle::sha256(&bytes),
        seal: seal.map(|s| match place {
            crate::report_seal::Place::Here => s,
            crate::report_seal::Place::Elsewhere => {
                format!("{s} (sealed in the folder it was written in, and moved since)")
            }
            // Not reached: an earlier report put back is refused before this (`proven_report_wherever`).
            crate::report_seal::Place::Earlier => {
                format!("{s} (an earlier report of its folder, put back over a newer one)")
            }
        }),
        app_commit,
        image: std::env::var("STACKVET_IMAGE")
            .ok()
            .filter(|s| !s.trim().is_empty()),
    };
    let document = assessment_results(&report, &crosswalk, &provenance)?;
    Ok(serde_json::to_string_pretty(&document).expect("a JSON value serializes") + "\n")
}

/// What `sv export` writes a report as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    /// OSCAL assessment results.
    Oscal,
    /// The findings under the OWASP Top 10 and the CWE Top 25 (ADR-193).
    Weaknesses,
}

/// `sv export --oscal | --weaknesses [FOLDER] [--out FILE]`: a report folder, or an app folder whose `stackvet-report`
/// holds one, as OSCAL assessment results or as the page of weakness lists, printed or written to FILE. It reads the
/// report and writes nothing else.
pub fn command(args: &[String]) -> Result<()> {
    let mut format = None;
    let mut out = None;
    let mut folder = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--oscal" | "--weaknesses" => {
                let asked = if arg == "--oscal" {
                    Format::Oscal
                } else {
                    Format::Weaknesses
                };
                if format.replace(asked).is_some_and(|before| before != asked) {
                    bail!("`sv export` writes one format at a time: give --oscal or --weaknesses");
                }
            }
            "--out" => {
                out = Some(PathBuf::from(
                    it.next().context("--out needs the file to write")?,
                ))
            }
            other if other.starts_with('-') => bail!("unknown option: {other}"),
            other if folder.is_none() => folder = Some(PathBuf::from(other)),
            _ => bail!("`sv export` takes one folder"),
        }
    }
    let Some(format) = format else {
        bail!(
            "say what to write: --oscal, for OSCAL assessment results (NIST's format), or --weaknesses, for the \
             findings under the OWASP Top 10 and the CWE Top 25"
        );
    };
    let given = folder.unwrap_or_else(|| PathBuf::from("."));
    // An app folder is read for its commit; a report folder alone does not say which app it is of.
    let (report_dir, app_dir) = if given.join("report.json").is_file() {
        (given, None)
    } else {
        (
            sv_scan::ecosystems::default_report_dir_in(&given),
            Some(given),
        )
    };
    let (document, what) = match format {
        Format::Oscal => (
            export(&report_dir, app_dir.as_deref())?,
            "the OSCAL assessment results",
        ),
        Format::Weaknesses => (
            crate::weaknesses::export(&report_dir)?,
            "the page of weakness lists",
        ),
    };
    match out {
        Some(file) => {
            refuse_inside(&report_dir, &file)?;
            std::fs::write(&file, document)
                .with_context(|| format!("writing {}", file.display()))?;
            eprintln!("Wrote {what} to {}.", file.display());
        }
        None => match format {
            Format::Oscal => print!("{}", sv_report::visible_json(&document)),
            Format::Weaknesses => print!("{}", sv_report::visible(&document)),
        },
    }
    Ok(())
}

/// Refuses a file inside the report folder: it would make the folder hold a file `sv` does not write there, and its
/// seal could no longer be shown (H6).
pub fn refuse_inside(report_dir: &Path, file: &Path) -> Result<()> {
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // A folder below the report folder is inside it too.
    let inside = match (
        sv_frameworks::paths::canonical(parent),
        sv_frameworks::paths::canonical(report_dir),
    ) {
        (Ok(parent), Ok(report)) => parent.starts_with(report),
        _ => false,
    };
    if inside {
        bail!(
            "{} is inside the report folder; write the file somewhere else, because a report folder holds only \
             the files sv writes there",
            file.display()
        );
    }
    Ok(())
}
