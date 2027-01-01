//! What is fixed about a check, apart from what it saw this time, and the finding made from it.
//!
//! One of each, where there were five (backlog 0871): a rule about the app while it ran, whose title depends on the
//! answer (`Rule`), and a rule about the live site, whose title does not (`SiteRule`).

use crate::finding::{Confidence, Finding, Location, Reported, Severity, found};

/// What is fixed about a check of the running app. The title, how serious it is, and the description come with the answer.
pub(crate) struct Rule {
    pub(crate) rule_id: &'static str,
    pub(crate) requirement_ids: &'static [&'static str],
    pub(crate) cwe: &'static [&'static str],
    pub(crate) impact: &'static str,
    pub(crate) fix: &'static str,
}

/// What is fixed about a check of the live site: everything but the description.
pub(crate) struct SiteRule {
    pub(crate) rule_id: &'static str,
    pub(crate) requirement_ids: &'static [&'static str],
    pub(crate) cwe: &'static [&'static str],
    pub(crate) title: &'static str,
    pub(crate) severity: Severity,
    pub(crate) impact: &'static str,
    pub(crate) fix: &'static str,
}

/// The finding a check of the running app makes. Its confidence is high: the app gave the answer itself.
#[track_caller]
pub(crate) fn finding(
    rule: &Rule,
    title: &str,
    severity: Severity,
    description: String,
) -> Finding {
    found(Reported {
        rule_id: rule.rule_id.to_owned(),
        title: title.to_owned(),
        severity,
        confidence: Confidence::High,
        location: Location::running_app(),
        secret: None,
        requirement_ids: owned(rule.requirement_ids),
        cwe: owned(rule.cwe),
        description,
        impact: rule.impact.to_owned(),
        fix: rule.fix.to_owned(),
    })
}

/// `finding`, naming the answers it rests on by their ids, so the record can show which answers
/// the finding was read from (ADR-082, backlog 0229, part 1).
#[track_caller]
pub(crate) fn finding_on(
    ids: Vec<String>,
    rule: &Rule,
    title: &str,
    severity: Severity,
    description: String,
) -> Finding {
    let mut found = finding(rule, title, severity, description);
    found.evidence = ids;
    found
}

/// The finding a check of the live site makes, placed at the site's name.
#[track_caller]
pub(crate) fn at_site(rule: &SiteRule, description: String, host: &str) -> Finding {
    found(Reported {
        rule_id: rule.rule_id.to_owned(),
        title: rule.title.to_owned(),
        severity: rule.severity,
        confidence: Confidence::High,
        location: Location {
            file: host.to_owned(),
            line: 1,
        },
        secret: None,
        requirement_ids: owned(rule.requirement_ids),
        cwe: owned(rule.cwe),
        description,
        impact: rule.impact.to_owned(),
        fix: rule.fix.to_owned(),
    })
}

fn owned(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| (*one).to_owned()).collect()
}
