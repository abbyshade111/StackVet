//! `sv export --weaknesses`: a report `sv` can show it wrote, with its findings under the OWASP Top 10 and the CWE Top 25
//! (ADR-193, backlog 1093). The page itself is built by `sv_report::weaknesses`.

use anyhow::{Context, Result};
use serde_json::Value;
use std::path::Path;
use sv_report::weaknesses::CodeRule;

/// The page for the report in `report_dir`, when `sv` can show it wrote it.
pub fn export(report_dir: &Path) -> Result<String> {
    let (bytes, _) = crate::report_seal::proven_report_wherever(report_dir).map_err(|why| {
        anyhow::anyhow!(
            "sv cannot show it wrote the report in {}: {why}. This page is written only from a report sv wrote on this \
             computer and nothing has changed since; write the report again.",
            report_dir.display()
        )
    })?;
    let report: Value =
        serde_json::from_slice(&bytes).context("report.json is not JSON sv can read")?;
    let lists: Value =
        sv_frameworks::data::read_json(&sv_frameworks::data::file("weakness-lists.json"))?;
    let sv = sv_report::MadeBy {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        commit: env!("SV_GIT_COMMIT").to_owned(),
        uncommitted_changes: option_env!("SV_GIT_DIRTY").is_some(),
    };
    sv_report::weaknesses::page(&report, &lists, &code_rules()?, &sv.describe())
}

/// `sv`'s rules for reading code: those kept as data, which name the weaknesses each looks for in one place. A file that
/// cannot be read is an error and not an empty list, which would say that `sv` looks for nothing.
fn code_rules() -> Result<Vec<CodeRule>> {
    let mut rules = Vec::new();
    for name in ["ast-rules.json", "secret-rules.json"] {
        let file: Value = sv_frameworks::data::read_json(&sv_frameworks::data::file(name))?;
        for rule in file["rules"]
            .as_array()
            .with_context(|| format!("data/{name} holds no rules"))?
        {
            rules.push(CodeRule {
                id: rule["id"]
                    .as_str()
                    .with_context(|| format!("a rule in data/{name} has no id"))?
                    .to_owned(),
                cwe: rule["cwe"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect(),
            });
        }
    }
    Ok(rules)
}
