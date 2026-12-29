//! The ASVS requirements `cv check` speaks to, each with a status in `sv`'s words, as rows in `sv`'s shape (backlog
//! 0735; ADR-157, Later, 10 December 2026): what `sv_report::oscal` reads, unchanged, to write the OSCAL export.
//!
//! A requirement is in the list when a rule that ran cites it, or a finding of an outside tool does. Its status:
//! - *needs attention* when any finding cites it, `cv`'s or a tool's;
//! - *checked in part* when a credit cites it, since every credit of `cv`'s covers only the setting it read, so OSCAL
//!   concludes nothing from it;
//! - *not verified* otherwise: never a pass, and never a failure.
//!
//! A finding a person set aside as a false alarm (`set_aside`) sends its requirements back to what else is known of them.
//! It credits none, and takes none off the list.
//!
//! `cv` never writes *checked*: no rule of its own verifies all a requirement asks.

use serde_json::{Value, json};
use sv_core::{Finding, Verified};

/// The status of a requirement, from what cites it.
fn status(findings: &[&Finding], credits: &[&Verified]) -> &'static str {
    if !findings.is_empty() {
        "needs-attention"
    } else if !credits.is_empty() {
        "checked-in-part"
    } else {
        "not-verified"
    }
}

/// One row for each requirement `cv` speaks to, in id order. `text` gives a requirement's own words.
pub fn rows(
    rules: &[&cv_rules::outcome::Rule],
    findings: &[&Finding],
    false_alarms: &[&Finding],
    credits: &[Verified],
    text: &dyn Fn(&str) -> Option<String>,
) -> Vec<Value> {
    let mut ids: Vec<&str> = rules
        .iter()
        .flat_map(|r| r.requirement_ids.iter().copied())
        .chain(
            (findings.iter().chain(false_alarms))
                .flat_map(|f| f.requirement_ids.iter().map(String::as_str)),
        )
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut out = Vec::new();
    for id in ids {
        let against: Vec<&Finding> = findings
            .iter()
            .copied()
            .filter(|f| f.requirement_ids.iter().any(|r| r == id))
            .collect();
        let for_it: Vec<&Verified> = credits
            .iter()
            .filter(|v| v.requirement_ids.iter().any(|r| r == id))
            .collect();
        let mut row = json!({
            "id": id,
            "status": status(&against, &for_it),
            "checked_by": for_it.iter().map(|v| json!({ "check_id": v.check_id, "scope": v.scope })).collect::<Vec<_>>(),
            "findings": against
                .iter()
                .map(|f| json!({ "rule_id": f.rule_id, "fingerprint": f.fingerprint }))
                .collect::<Vec<_>>(),
        });
        if let Some(words) = text(id) {
            row["description"] = json!(words);
        }
        out.push(row);
    }
    out
}

#[cfg(test)]
#[path = "requirements_tests.rs"]
mod requirements_tests;
