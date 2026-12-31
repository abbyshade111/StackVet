//! What a finding about a known vulnerability says for a program to read (ADR-181, backlog 0997): the package, the
//! versions that fix it, and when it is due.
//!
//! A program that keeps a list of known weaknesses may close an item on a fixed version, so one is named only when it
//! holds up: it is newer than the version found, and nothing in the advisory, or in another record of the same
//! vulnerability, still calls it affected or leaves that open. Doubt leaves a version out. None named means only that
//! the records name none that can be used, never that no fix exists.

use super::{Advisory, Affected, Due, compare_in, in_range, osv_ecosystem, same_package};
use crate::finding::KnownVulnerability;
use crate::sbom::{Component, VersionSource};
use std::cmp::Ordering;

/// The facts of one finding: `advisory` is the record it is made from, and `records` every record of the same
/// vulnerability, that one among them.
pub(super) fn of(
    component: &Component,
    advisory: &Advisory,
    records: &[&Advisory],
    due: &Due,
) -> KnownVulnerability {
    let mut also_named: Vec<String> = Vec::new();
    for name in (advisory.aliases.iter()).chain(records.iter().map(|r| &r.id)) {
        if *name != advisory.id && !also_named.contains(name) {
            also_named.push(name.clone());
        }
    }
    let (days_allowed, by, overdue, no_due_date) = match due {
        Due::Overdue { allowed, by, .. } => (Some(*allowed), Some(*by), Some(true), None),
        Due::Within { allowed, by, .. } => (Some(*allowed), Some(*by), Some(false), None),
        Due::Unjudged(why) => (None, None, None, Some(why.clone())),
        Due::Malicious => (
            None,
            None,
            None,
            Some("the package is recorded as malicious, and is taken out now".to_owned()),
        ),
    };
    KnownVulnerability {
        advisory: advisory.id.clone(),
        also_named,
        package: component.name.clone(),
        ecosystem: osv_ecosystem(&component.ecosystem)
            .unwrap_or(&component.ecosystem)
            .to_owned(),
        version: component.version.clone(),
        installed: component.source == VersionSource::Locked,
        malicious: *due == Due::Malicious,
        fixed_in: fixed_in(component, records),
        rated: crate::cvss::severity_of(advisory.severity.iter().map(|s| s.score.as_str()))
            .is_some(),
        published: (advisory.published.as_deref())
            .and_then(super::Day::parse)
            .map(super::Day::show),
        days_allowed,
        due: by.map(super::Day::show),
        overdue,
        no_due_date,
    }
}

/// The parts of `records` that are about the component's own package.
pub(super) fn about<'a>(
    ecosystem: &str,
    component: &Component,
    records: &[&'a Advisory],
) -> Vec<&'a Affected> {
    (records.iter())
        .flat_map(|record| &record.affected)
        .filter(|a| {
            a.package.ecosystem == ecosystem
                && same_package(ecosystem, &a.package.name, &component.name)
        })
        .collect()
}

/// The versions `records` name as fixed that can be used from the version found, nearest first.
fn fixed_in(component: &Component, records: &[&Advisory]) -> Vec<String> {
    let Some(ecosystem) = osv_ecosystem(&component.ecosystem) else {
        return Vec::new();
    };
    let about = about(ecosystem, component, records);
    let mut fixed: Vec<&str> = Vec::new();
    let named = (about.iter())
        .flat_map(|a| &a.ranges)
        // A GIT range names commits, not versions.
        .filter(|range| range.kind != "GIT")
        .flat_map(|range| &range.events)
        .filter_map(|event| event.fixed.as_deref());
    for version in named {
        if compare_in(ecosystem, version, &component.version) != Some(Ordering::Greater)
            || !(about.iter()).all(|a| clear_of(ecosystem, version, a))
        {
            continue;
        }
        // Each was compared with the version found, so they compare with each other.
        let place = (fixed.iter()).position(|other| {
            compare_in(ecosystem, version, other).is_some_and(|o| o != Ordering::Greater)
        });
        match place {
            Some(at) if compare_in(ecosystem, version, fixed[at]) == Some(Ordering::Equal) => {}
            Some(at) => fixed.insert(at, version),
            None => fixed.push(version),
        }
    }
    fixed.into_iter().map(str::to_owned).collect()
}

/// Whether `affected` says outright that `version` is not affected. Stricter than `matches`, which settles for one range
/// it can read: here a range that cannot be compared leaves the question open, and that is a no.
fn clear_of(ecosystem: &str, version: &str, affected: &Affected) -> bool {
    let listed = (affected.versions.iter())
        .any(|v| v == version || compare_in(ecosystem, v, version) == Some(Ordering::Equal));
    let mut read = !affected.versions.is_empty();
    for range in affected.ranges.iter().filter(|r| r.kind != "GIT") {
        if in_range(ecosystem, version, range) != Some(false) {
            return false;
        }
        read = true;
    }
    read && !listed
}

/// What to do about it, in words, from the same facts.
pub(super) fn advice(facts: &KnownVulnerability) -> String {
    let package = &facts.package;
    let reinstall = if facts.installed {
        "then reinstall from the lockfile so the fix is what actually ships."
    } else {
        "then build and release it again so the fix is what actually ships."
    };
    match facts.fixed_in.as_slice() {
        [] => format!(
            "The advisory names no fixed version StackVet can use, which does not mean there is none: look in \
             the package's own release notes. Upgrade {package} past the affected range, {reinstall}"
        ),
        [one] => {
            format!("Upgrade {package} to {one}, which the advisory names as fixed, {reinstall}")
        }
        several => format!(
            "Upgrade {package} to one of the versions the advisory names as fixed ({}), {reinstall}",
            several.join(", ")
        ),
    }
}

#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
