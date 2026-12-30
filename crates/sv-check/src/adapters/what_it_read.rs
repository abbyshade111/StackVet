//! Which files a tool read, from a report of its own that names every one, the clean ones included (backlog 1035).
//!
//! Trivy 0.74.0 passes over a file it cannot take in and exits 0. It logs an error for a Dockerfile it cannot parse, and
//! nothing at all for a Kubernetes manifest with a key written twice, or for a `List`, so what it complains of does not
//! show what it left out. Its JSON report does: every Dockerfile and manifest it read is a `Target` there, whether or
//! not it found anything (29 December 2026).

use super::Adapter;
use serde_json::Value;
use std::collections::BTreeSet;

/// How the file at `{scanned}` says which files the tool read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadList {
    /// Semgrep's `--json-output`: `paths.scanned`.
    #[default]
    SemgrepPaths,
    /// Trivy's `--format json`: a `Target` for each file in `Results`, but every Terraform plan under names of its own.
    TrivyResults,
}

/// What is wrong with an entry that says how its list is read, if anything.
pub(super) fn wrong_with(adapter: &Adapter) -> Option<&'static str> {
    let written = adapter.run.args.iter().any(|arg| arg.contains("{scanned}"));
    (adapter.scanned_is != ReadList::default() && !written)
        .then_some("says how the list of files it read is written and has no {scanned} for one")
}

/// Which of the files Trivy was given its JSON report does not show as read, as reasons not to vouch for its run.
///
/// It names no Terraform plan: it makes one `main.tf` of whatever plans it reads, so one plan can be seen to have been
/// read and, of several, not which.
pub fn unread_by_trivy(given: &[String], report: Option<&str>) -> Vec<String> {
    let report = report.and_then(|text| serde_json::from_str::<Value>(text).ok());
    let Some(report) = report else {
        return vec!["it did not write the list of files it read".to_owned()];
    };
    // With nothing read it writes no `Results` at all, and then each file it was given is one it did not name.
    let results = report["Results"].as_array().map_or(&[][..], Vec::as_slice);
    let named: BTreeSet<&str> = results
        .iter()
        .filter_map(|r| r["Target"].as_str())
        .collect();
    let read_a_plan = results.iter().any(|r| r["Type"] == "terraformplan");
    let (plans, mut unread): (Vec<&str>, Vec<&str>) = given
        .iter()
        .map(String::as_str)
        .filter(|file| !named.contains(file))
        .partition(|file| read_a_plan && file.ends_with(".json"));
    unread.sort_unstable();
    let mut reasons = Vec::new();
    if !unread.is_empty() {
        let how_many = if given.len() == 1 {
            String::new()
        } else {
            format!(" ({} of the {} it was given)", unread.len(), given.len())
        };
        reasons.push(format!(
            "its report does not name {} among the files it read{how_many}. It passes over a file it cannot take in and \
             says nothing of it, so finding nothing there is not a clean result",
            shown(&unread)
        ));
    }
    if plans.len() > 1 {
        reasons.push(format!(
            "its report shows that it read a Terraform plan and not which, so whether it read each of these {} is not \
             known ({})",
            plans.len(),
            shown(&plans)
        ));
    }
    reasons
}

/// The first five, and that there are others.
fn shown(files: &[&str]) -> String {
    let mut out: Vec<String> = files.iter().take(5).map(|f| format!("`{f}`")).collect();
    if files.len() > out.len() {
        out.push("and others".to_owned());
    }
    out.join(", ")
}
