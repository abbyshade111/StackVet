//! Backlog 1094 (ADR-194): GitHub is told how severe a rule's findings are, by the number it sorts by, and only for the
//! things to fix. What GitHub makes of each form was read from a real upload on 31 December 2026.

use super::{Driver, findings};
use sv_check::review::{ACCEPTED_RISK, FALSE_ALARM, SetAside};
use sv_check::{Finding, Severity};

fn finding(rule: &str, severity: Severity, file: &str, cwe: &[&str]) -> Finding {
    Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: "A title".into(),
        severity,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: file.into(),
            line: 1,
        },
        secret: None,
        requirement_ids: vec!["V1.2.4".into()],
        cwe: cwe.iter().map(|c| (*c).to_owned()).collect(),
        description: "Described.".into(),
        impact: "An impact.".into(),
        fix: "A fix.".into(),
        also_reported_by: Vec::new(),
        fingerprint: format!("{rule}-{file}"),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    }
}

fn set_aside(finding: Finding, verdict: &str) -> SetAside {
    SetAside {
        finding,
        verdict: verdict.into(),
        why: "looked at".into(),
        by: "A. Person".into(),
        on: "2026-12-31".into(),
        sealed: sv_check::seal::Sealed::Here,
    }
}

/// The one rule's `properties`, from a file of these findings.
fn properties(counted: &[Finding], aside: &[SetAside]) -> serde_json::Value {
    let counted: Vec<&Finding> = counted.iter().collect();
    let driver = Driver {
        name: "sv",
        version: "0",
        commit: "0",
    };
    let text = findings(&driver, &counted, aside, &[], "stackvet.toml");
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rules = file["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 1, "{rules:?}");
    rules[0]["properties"].clone()
}

fn score(counted: &[Finding], aside: &[SetAside]) -> Option<String> {
    let of = &properties(counted, aside)["security-severity"];
    // Text and never a number, as GitHub's page asks.
    assert!(of.is_null() || of.is_string(), "{of}");
    of.as_str().map(str::to_owned)
}

#[test]
fn each_severity_is_a_number_inside_the_band_it_is_named_for() {
    // The bands GitHub's page gives, without their edges, which its page and its site read differently.
    for (severity, above, below) in [
        (Severity::Critical, 9.0, 10.0),
        (Severity::High, 7.0, 8.9),
        (Severity::Medium, 4.0, 6.9),
        (Severity::Low, 0.1, 3.9),
    ] {
        let of = properties(&[finding("a", severity, "app.py", &[])], &[]);
        let number: f64 = of["security-severity"].as_str().unwrap().parse().unwrap();
        assert!(
            above < number && number < below,
            "{} is {number}",
            severity.name()
        );
        // What the number stands for, so nobody takes it for a score somebody worked out.
        let basis = of["severityBasis"].as_str().unwrap();
        assert!(basis.contains(severity.name()), "{basis}");
        assert!(basis.contains("not a CVSS score"), "{basis}");
    }
}

#[test]
fn a_note_has_no_number() {
    let of = properties(&[finding("a", Severity::Info, "app.py", &[])], &[]);
    assert!(of.get("security-severity").is_none(), "{of}");
    assert!(of.get("severityBasis").is_none(), "{of}");
}

#[test]
fn a_rule_takes_the_highest_of_its_things_to_fix_whichever_comes_first() {
    let medium = finding("a", Severity::Medium, "one.py", &[]);
    let critical = finding("a", Severity::Critical, "two.py", &[]);
    let low = finding("a", Severity::Low, "three.py", &[]);
    let forward = [medium.clone(), critical.clone(), low.clone()];
    let backward = [low, critical, medium];
    assert_eq!(score(&forward, &[]).as_deref(), Some("9.5"));
    assert_eq!(score(&backward, &[]).as_deref(), Some("9.5"));
}

/// The one made to fool it: a critical finding the report lists apart must not be critical on GitHub.
#[test]
fn what_the_report_lists_apart_has_no_number_and_raises_no_other() {
    let apart = finding("a", Severity::Critical, "tests/test_app.py", &[]);
    assert_eq!(crate::listed(&apart), "apart", "the setup");
    assert_eq!(score(std::slice::from_ref(&apart), &[]), None);

    let to_fix = finding("a", Severity::Medium, "app.py", &[]);
    assert_eq!(crate::listed(&to_fix), "to-fix", "the setup");
    assert_eq!(score(&[apart, to_fix], &[]).as_deref(), Some("5.5"));
}

#[test]
fn a_false_alarm_has_no_number_and_an_accepted_risk_keeps_its_own() {
    let found = finding("a", Severity::High, "app.py", &[]);
    assert_eq!(score(&[], &[set_aside(found.clone(), FALSE_ALARM)]), None);

    let low = finding("a", Severity::Low, "other.py", &[]);
    assert_eq!(
        score(&[low], &[set_aside(found.clone(), FALSE_ALARM)]).as_deref(),
        Some("2.0")
    );

    // An accepted risk is still counted, and so still high.
    assert_eq!(
        score(
            std::slice::from_ref(&found),
            &[set_aside(found.clone(), ACCEPTED_RISK)]
        )
        .as_deref(),
        Some("8.0")
    );
}

/// `sv`'s own report, with several rules: each has its own findings' severity, and a false alarm gives none.
#[test]
fn in_a_report_each_rule_has_its_own_severity() {
    let mut report = super::tests::empty_report(vec![]);
    report.findings = vec![
        finding("a", Severity::Critical, "app.py", &[]),
        finding("b", Severity::Low, "app.py", &[]),
        finding("c", Severity::Info, "app.py", &[]),
    ];
    report.set_aside = vec![set_aside(
        finding("d", Severity::High, "app.py", &[]),
        FALSE_ALARM,
    )];
    let file: serde_json::Value = serde_json::from_str(&super::render(&report)).unwrap();
    let said: Vec<(&str, Option<&str>)> = file["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap(),
                r["properties"]["security-severity"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("a", Some("9.5")),
            ("b", Some("2.0")),
            ("c", None),
            ("d", None)
        ]
    );
}

#[test]
fn a_rule_is_tagged_as_security_and_with_its_weaknesses_in_both_forms() {
    let of = |cwe: &[&str]| {
        properties(&[finding("a", Severity::High, "app.py", cwe)], &[])["tags"].clone()
    };
    assert_eq!(
        of(&["CWE-89", "CWE-1204"]),
        serde_json::json!([
            "security",
            "external/cwe/cwe-1204",
            "external/cwe/cwe-089",
            "CWE-1204",
            "CWE-89"
        ])
    );
    assert_eq!(of(&[]), serde_json::json!(["security"]));
    // A tool's tag that says more than the number, and one with no number to write.
    assert_eq!(
        of(&["CWE-79: Cross-site Scripting"]),
        serde_json::json!([
            "security",
            "external/cwe/cwe-079",
            "CWE-79: Cross-site Scripting"
        ])
    );
    assert_eq!(
        of(&["CWE-other"]),
        serde_json::json!(["security", "CWE-other"])
    );
}

/// GitHub keeps a rule's first ten tags and drops the rest, so what it reads has to come first.
#[test]
fn with_more_tags_than_github_keeps_the_ones_it_reads_come_first() {
    let many: Vec<String> = (101..110).map(|n| format!("CWE-{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let of = properties(&[finding("a", Severity::High, "app.py", &many)], &[]);
    let tags = of["tags"].as_array().unwrap();
    assert!(tags.len() > 10, "the setup: {tags:?}");
    let kept: Vec<&str> = tags[..10].iter().map(|t| t.as_str().unwrap()).collect();
    assert_eq!(kept[0], "security");
    assert!(
        kept[1..].iter().all(|t| t.starts_with("external/cwe/cwe-")),
        "{kept:?}"
    );
}
