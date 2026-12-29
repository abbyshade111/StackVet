//! A dependency that is recorded as malicious (backlog 0891).
//!
//! OSV's data holds, beside the known vulnerabilities, the packages somebody published to do harm: one with a name close
//! to a well-known one, one under a name an AI coding tool makes up, and a version of a real package put out by whoever
//! had taken its owner's account. Most have an id that begins `MAL-`. Some GitHub advisories say the same and have no such
//! twin; they name the weakness CWE-506, embedded malicious code.
//!
//! Until 29 December 2026 each was reported as a known vulnerability of medium seriousness, with advice to upgrade. That is
//! wrong three times: nothing is a mistake here, installing the package may have been enough to run it, and a newer version
//! of a package made to do harm is no cure.

use super::{Advisory, Range, Said, facts, names_of, osv_ecosystem};
use crate::finding::{KnownVulnerability, Severity};
use crate::sbom::Component;
use serde::Deserialize;
use serde::de::IgnoredAny;

/// Embedded malicious code.
const EMBEDDED: &str = "CWE-506";

/// What a record's `database_specific` says that is read here. Each database writes its own things in it, so any other shape
/// is read as saying nothing, and never makes the record unreadable.
#[derive(Debug, Default, Deserialize)]
#[serde(from = "Loose<Weaknesses>")]
pub struct Besides {
    cwe_ids: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Weaknesses {
    #[serde(default)]
    cwe_ids: Option<Loose<Vec<String>>>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Loose<T> {
    Read(T),
    Other(IgnoredAny),
}

impl From<Loose<Weaknesses>> for Besides {
    fn from(said: Loose<Weaknesses>) -> Self {
        let cwe_ids = match said {
            Loose::Read(Weaknesses {
                cwe_ids: Some(Loose::Read(ids)),
            }) => ids,
            _ => Vec::new(),
        };
        Self { cwe_ids }
    }
}

/// Whether any of these records of one thing says the package is malicious.
pub(super) fn says_so(records: &[&Advisory]) -> bool {
    records.iter().any(|record| {
        is_named_malicious(&record.id)
            || record.aliases.iter().any(|a| is_named_malicious(a))
            || record
                .database_specific
                .cwe_ids
                .iter()
                .any(|c| c == EMBEDDED)
    })
}

fn is_named_malicious(id: &str) -> bool {
    id.starts_with("MAL-")
}

/// Whether this is the empty package npm puts in the place of one it has taken down for being malicious.
fn is_npms_stand_in(component: &Component) -> bool {
    osv_ecosystem(&component.ecosystem) == Some("npm")
        && (component.version.strip_prefix("0.0.1-security")).is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix('.')
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// Whether the records call every version of the package malicious, and not only some.
fn every_version(component: &Component, records: &[&Advisory]) -> bool {
    // OSV writes the beginning as `0`; 227 of GitHub's older npm records write it `0.0.0`.
    let from_the_first_on = |range: &Range| {
        range.kind != "GIT"
            && range
                .events
                .iter()
                .any(|e| matches!(e.introduced.as_deref(), Some("0" | "0.0.0")))
            && range
                .events
                .iter()
                .all(|e| e.fixed.is_none() && e.last_affected.is_none() && e.other.is_empty())
    };
    osv_ecosystem(&component.ecosystem).is_some_and(|ecosystem| {
        facts::about(ecosystem, component, records)
            .iter()
            .any(|a| a.ranges.iter().any(from_the_first_on))
    })
}

/// What the finding says, in place of what one about a vulnerability would.
pub(super) fn said(
    component: &Component,
    advisory: &Advisory,
    records: &[&Advisory],
    facts: &KnownVulnerability,
) -> Said {
    let (name, version, names) = (&component.name, &component.version, names_of(advisory));
    let stand_in = is_npms_stand_in(component);
    let named = records
        .iter()
        .any(|r| is_named_malicious(&r.id) || r.aliases.iter().any(|a| is_named_malicious(a)));
    let title = if stand_in {
        format!("The app asks for {name}, which npm took down as malicious: {names}")
    } else if named {
        format!("{name} {version} is known to be malicious: {names}")
    } else {
        format!("{name} {version} holds, or brings in, malicious code: {names}")
    };
    let record = advisory.summary.trim().trim_end_matches('.');
    let record = if record.is_empty() {
        format!("{names} is about {name} {version}")
    } else {
        format!("The record says: {record}")
    };
    let what = if stand_in {
        "The version here is the empty package npm puts in the place of one it takes down, so what is installed now does no \
         harm. The app still asks for a package that was made to do harm, and an earlier install may have brought in the \
         real one."
    } else {
        "This is not a mistake in somebody's code but code put there to do harm, so its seriousness is not taken from a \
         rating."
    };
    let due = super::Due::Malicious.sentence();
    let installed = if facts.installed || stand_in {
        ""
    } else {
        " No lockfile says which version is installed, so look whether it is this one."
    };
    Said {
        title,
        counts: true,
        severity: if stand_in {
            Severity::Medium
        } else {
            Severity::Critical
        },
        cwe: vec![EMBEDDED.into()],
        description: format!("{record}. {what}{installed} {due}"),
        impact: "A package can run code of its own the moment it is installed, before the app is ever started, on your \
                 computer and on any that builds the app. One made to do harm most often takes the keys and passwords it \
                 finds there."
            .into(),
        fix: advice(
            name,
            stand_in,
            every_version(component, records),
            facts.fixed_in.first(),
        ),
    }
}

/// What to do, in the order to do it.
fn advice(name: &str, stand_in: bool, every_version: bool, fixed: Option<&String>) -> String {
    let take_out = format!(
        "Take {name} out of the app now: out of the file that asks for it, out of the lockfile, and out of the folder it was \
         installed in. If another package brings it in, that one goes or changes version."
    );
    let reached = "Then treat every computer that installed it as reached, the one that builds the app among them: change \
                   each key and password it held, from another computer.";
    if stand_in {
        return format!(
            "{take_out} If anybody installed it before npm took it down, treat that computer as reached, and change each \
             key and password it held."
        );
    }
    let after = if every_version {
        "No version of it is safe to use. If an AI coding tool named it, check the name of the package you meant.".to_owned()
    } else {
        let to = fixed.map_or_else(
            || "a version the record does not name".to_owned(),
            |v| format!("{v}, which the record names as fixed"),
        );
        format!(
            "The record names only some versions, so this may be a real package somebody else got into. If so, it can come back \
             at {to}."
        )
    };
    format!("{take_out} {reached} {after}")
}

#[cfg(test)]
#[path = "malicious_tests.rs"]
mod tests;
