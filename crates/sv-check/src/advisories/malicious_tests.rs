//! Backlog 0891: a dependency recorded as malicious is said to be, and is not given time or a newer version as the cure.

use super::super::{Advisory, AuditResult, Day, Due, audit_against, how_many};
use crate::finding::{Finding, Severity};
use crate::sbom::{Component, Sbom, VersionSource};
use sv_manifest::FixWithinDays;

fn record(json: &str) -> Advisory {
    serde_json::from_str(json).unwrap_or_else(|e| panic!("the setup: {e}: {json}"))
}

/// A record about `name` on npm, with `rest` after its id and `affected` in its one affected package.
fn about(id: &str, name: &str, affected: &str, rest: &str) -> Advisory {
    record(&format!(
        r#"{{"id": "{id}", "published": "2026-12-01T00:00:00Z"{rest}, "affected": [{{"package": {{"ecosystem": "npm",
           "name": "{name}"}}, {affected}}}]}}"#
    ))
}

const EVERY: &str = r#""ranges": [{"type": "SEMVER", "events": [{"introduced": "0"}]}]"#;

fn asked(name: &str, version: &str, source: VersionSource) -> Sbom {
    Sbom {
        components: vec![Component {
            name: name.into(),
            version: version.into(),
            ecosystem: "npm".into(),
            source,
        }],
        ..Default::default()
    }
}

const FRAMES: FixWithinDays = FixWithinDays {
    critical: Some(90),
    high: Some(90),
    medium: Some(90),
    low: Some(90),
};

fn audit(name: &str, version: &str, records: &[Advisory]) -> AuditResult {
    audit_against(
        &asked(name, version, VersionSource::Locked),
        records,
        Some(&FRAMES),
        Day::parse("2026-12-29"),
    )
}

fn only(result: &AuditResult) -> &Finding {
    let [finding] = result.findings.as_slice() else {
        panic!("one finding: {:#?}", result.findings);
    };
    finding
}

fn is_malicious(finding: &Finding) -> bool {
    finding
        .vulnerability
        .as_ref()
        .expect("a package's")
        .malicious
}

#[test]
fn a_package_recorded_as_malicious_is_said_to_be_and_has_no_time() {
    let result = audit(
        "loadsh",
        "1.0.0",
        &[about(
            "MAL-2026-1",
            "loadsh",
            EVERY,
            r#", "summary": "Malicious code in loadsh (npm)""#,
        )],
    );
    let f = only(&result);
    assert_eq!(f.title, "loadsh 1.0.0 is known to be malicious: MAL-2026-1");
    assert_eq!(
        (f.severity, f.rule_id.as_str()),
        (Severity::Critical, "advisory.MAL-2026-1")
    );
    assert_eq!(f.cwe, ["CWE-506"]);
    // The day it was published is inside the 90 days, and it counts all the same.
    assert_eq!(f.requirement_ids, ["V15.2.1"]);
    assert_eq!(result.due["advisory.MAL-2026-1"], Due::Malicious);
    let facts = f.vulnerability.as_ref().expect("its facts");
    assert!(facts.malicious && facts.fixed_in.is_empty());
    assert_eq!(
        (facts.due.as_ref(), facts.overdue, facts.days_allowed),
        (None, None, None)
    );
    assert!(
        facts
            .no_due_date
            .as_ref()
            .is_some_and(|w| w.contains("malicious"))
    );
    assert!(
        f.description.contains("Malicious code in loadsh (npm)."),
        "{}",
        f.description
    );
    assert!(!f.description.contains("placeholder"), "{}", f.description);
    assert!(
        f.fix.starts_with("Take loadsh out of the app now"),
        "{}",
        f.fix
    );
    assert!(f.fix.contains("No version of it is safe"), "{}", f.fix);
    assert!(!f.fix.contains("Upgrade"), "{}", f.fix);
    assert!(result.verified.is_empty());
}

#[test]
fn a_github_advisory_that_names_embedded_malicious_code_says_the_same() {
    let listed = r#""versions": ["1.2.3"]"#;
    let named = r#", "summary": "Two versions held a thief", "database_specific": {"cwe_ids": ["CWE-200", "CWE-506"], "severity": "HIGH"}"#;
    let result = audit("real", "1.2.3", &[about("GHSA-a", "real", listed, named)]);
    let f = only(&result);
    assert_eq!(
        f.title,
        "real 1.2.3 holds, or brings in, malicious code: GHSA-a"
    );
    assert!(is_malicious(f));
    assert!(f.fix.contains("only some versions"), "{}", f.fix);
    assert!(!f.fix.contains("No version of it is safe"), "{}", f.fix);
    // Another version of the real package is not called malicious.
    assert!(
        audit("real", "1.2.4", &[about("GHSA-a", "real", listed, named)])
            .findings
            .is_empty()
    );
}

#[test]
fn a_vulnerability_is_not_called_malicious_for_looking_like_it() {
    for (id, rest) in [
        (
            "GHSA-b",
            r#", "summary": "Malicious input crashes the parser""#,
        ),
        ("GHSA-MAL-1", ""),
        ("GHSA-b", r#", "aliases": ["CVE-2026-1", "NOT-MAL-2026-1"]"#),
        (
            "GHSA-b",
            r#", "database_specific": {"cwe_ids": ["CWE-5060", "CWE-94"]}"#,
        ),
        // Shapes nobody promised: the record is read, and says nothing of this.
        ("GHSA-b", r#", "database_specific": {"cwe_ids": "CWE-506"}"#),
        ("GHSA-b", r#", "database_specific": {"cwe_ids": [506]}"#),
        ("GHSA-b", r#", "database_specific": {"cwe_ids": null}"#),
        ("GHSA-b", r#", "database_specific": ["CWE-506"]"#),
        ("GHSA-b", r#", "database_specific": null"#),
    ] {
        let result = audit("real", "1.0.0", &[about(id, "real", EVERY, rest)]);
        let f = only(&result);
        assert!(!is_malicious(f), "{rest}");
        assert!(f.title.contains("has a known vulnerability"), "{}", f.title);
        assert!(result.due[&f.rule_id].is_within(), "{rest}");
        assert!(f.requirement_ids.is_empty(), "{rest}");
    }
}

#[test]
fn one_record_of_the_two_saying_it_is_enough() {
    let rated = r#", "aliases": ["CVE-2026-9"], "severity": [{"type": "CVSS_V3", "score": "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:L/I:N/A:N"}]"#;
    let twin = about(
        "MAL-2026-2",
        "real",
        EVERY,
        r#", "aliases": ["CVE-2026-9"]"#,
    );
    let result = audit(
        "real",
        "1.0.0",
        &[about("GHSA-c", "real", EVERY, rated), twin],
    );
    let f = only(&result);
    // Made from the rated record, so a verdict kept for its rule still finds it.
    assert_eq!(f.rule_id, "advisory.GHSA-c");
    assert!(is_malicious(f));
    assert_eq!(f.severity, Severity::Critical);
    // Named by the other's alias alone, with the other not downloaded.
    let alone = about("GHSA-d", "real", EVERY, r#", "aliases": ["MAL-2026-3"]"#);
    assert!(is_malicious(only(&audit("real", "1.0.0", &[alone]))));
}

#[test]
fn a_fixed_version_is_named_only_for_a_package_with_good_versions() {
    let some = r#""ranges": [{"type": "SEMVER", "events": [{"introduced": "2.0.0"}, {"fixed": "2.0.3"}]}]"#;
    let result = audit("real", "2.0.1", &[about("MAL-2026-4", "real", some, "")]);
    let f = only(&result);
    assert!(
        f.fix.contains("2.0.3, which the record names as fixed"),
        "{}",
        f.fix
    );
    // Listed one by one, with no fixed version.
    let listed = audit(
        "real",
        "2.0.1",
        &[about("MAL-2026-5", "real", r#""versions": ["2.0.1"]"#, "")],
    );
    assert!(
        only(&listed)
            .fix
            .contains("a version the record does not name")
    );
    let from_the_first =
        r#""ranges": [{"type": "SEMVER", "events": [{"introduced": "0"}, {"fixed": "2.0.3"}]}]"#;
    let result = audit(
        "real",
        "2.0.1",
        &[about("MAL-2026-6", "real", from_the_first, "")],
    );
    assert!(only(&result).fix.contains("2.0.3"), "{}", only(&result).fix);
}

#[test]
fn a_record_of_every_version_is_known_in_both_ways_it_is_written() {
    for first in ["0", "0.0.0"] {
        let every =
            format!(r#""ranges": [{{"type": "SEMVER", "events": [{{"introduced": "{first}"}}]}}]"#);
        let result = audit("bad", "1.0.0", &[about("MAL-2026-12", "bad", &every, "")]);
        assert!(
            only(&result).fix.contains("No version of it is safe"),
            "{first}"
        );
    }
    let later = r#""ranges": [{"type": "SEMVER", "events": [{"introduced": "0.0.1"}]}]"#;
    let result = audit("bad", "1.0.0", &[about("MAL-2026-12", "bad", later, "")]);
    assert!(only(&result).fix.contains("only some versions"));
}

#[test]
fn npms_empty_stand_in_does_no_harm_and_is_still_asked_about() {
    for version in ["0.0.1-security", "0.0.1-security.0"] {
        let result = audit("gone", version, &[about("MAL-2026-7", "gone", EVERY, "")]);
        let f = only(&result);
        assert_eq!(f.severity, Severity::Medium, "{version}");
        assert_eq!(
            f.title,
            "The app asks for gone, which npm took down as malicious: MAL-2026-7"
        );
        assert!(f.description.contains("empty package"), "{}", f.description);
        assert!(is_malicious(f));
    }
    for version in [
        "0.0.1-security.a",
        "0.0.1-security.",
        "0.0.1-securityx",
        "10.0.1-security",
        "0.0.1",
    ] {
        let result = audit("gone", version, &[about("MAL-2026-7", "gone", EVERY, "")]);
        // One that cannot be compared is a gap, not a finding; none is the stand-in.
        for f in &result.findings {
            assert_eq!(f.severity, Severity::Critical, "{version}");
        }
        assert!(
            !result.findings.is_empty() || !result.uncomparable.is_empty(),
            "{version}"
        );
    }
}

#[test]
fn a_version_only_asked_for_is_said_to_be_only_that() {
    let result = audit_against(
        &asked("loadsh", "1.0.0", VersionSource::Declared),
        &[about("MAL-2026-8", "loadsh", EVERY, "")],
        None,
        None,
    );
    let f = only(&result);
    assert!(
        f.description
            .contains("No lockfile says which version is installed"),
        "{}",
        f.description
    );
    assert_eq!(f.confidence, crate::finding::Confidence::Medium);
    let locked = audit(
        "loadsh",
        "1.0.0",
        &[about("MAL-2026-8", "loadsh", EVERY, "")],
    );
    assert!(!only(&locked).description.contains("No lockfile"));
}

#[test]
fn a_withdrawn_record_says_nothing() {
    let result = audit(
        "loadsh",
        "1.0.0",
        &[
            about(
                "MAL-2026-9",
                "loadsh",
                EVERY,
                r#", "withdrawn": "2026-12-02T00:00:00Z""#,
            ),
            about("GHSA-other", "another", EVERY, ""),
        ],
    );
    assert!(result.findings.is_empty(), "{:#?}", result.findings);
}

#[test]
fn how_many_of_each_is_said_apart() {
    let vulnerable = about("GHSA-e", "real", EVERY, "");
    let bad = about("MAL-2026-10", "real", EVERY, "");
    let bad_too = about("MAL-2026-11", "real", EVERY, "");
    let said = |records: &[Advisory]| how_many(&audit("real", "1.0.0", records).findings);
    assert_eq!(said(&[vulnerable]), "1 known vulnerability");
    assert_eq!(said(&[bad]), "1 record of a malicious package");
    let vulnerable = about("GHSA-e", "real", EVERY, "");
    let bad = about("MAL-2026-10", "real", EVERY, "");
    assert_eq!(
        said(&[vulnerable, bad, bad_too]),
        "2 records of malicious packages and 1 known vulnerability"
    );
}
