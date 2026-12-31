//! What a report says of a finding that was there before (`--baseline`), and of one a person set aside (backlog 1065).
//! `--fail-on` leaves out what `Report::in_baseline` holds, so a new finding called an old one would not stop a build;
//! and an acceptance matched to the wrong finding would put a person's word beside something they never looked at.

use crate::next_step_tests::empty_report;
use crate::{
    BaselineNote, Report, accepted_note, baseline_line, baseline_note, false_alarm_entries,
    false_alarm_lines, split_low,
};
use sv_check::review::{ACCEPTED_RISK, FALSE_ALARM, SetAside};
use sv_check::{Confidence, Finding, Location, Severity};

fn finding(rule: &str, line: usize, severity: Severity, fingerprint: &str) -> Finding {
    Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: format!("what {rule} found"),
        severity,
        confidence: Confidence::High,
        location: Location {
            file: "app.py".into(),
            line,
        },
        secret: None,
        requirement_ids: Vec::new(),
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
        also_reported_by: Vec::new(),
        fingerprint: fingerprint.into(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    }
}

/// A report on `findings`, compared with an older one that holds the fingerprints in `held`.
fn compared(findings: Vec<Finding>, held: &[&str]) -> Report {
    let mut report = empty_report(Vec::new());
    report.findings = findings;
    report.baseline = Some(BaselineNote {
        folder: "old-report".into(),
        held: held.iter().map(|h| (*h).to_owned()).collect(),
    });
    report
}

#[test]
fn only_a_finding_the_older_report_holds_was_there_before() {
    let old = finding("ast.sql", 1, Severity::High, "old");
    let new = finding("ast.sql", 2, Severity::High, "new");
    // A finding with no fingerprint cannot be told from another, so it is never called an old one, whatever the
    // older report's list holds.
    let unknown = finding("ast.sql", 3, Severity::High, "");
    let report = compared(
        vec![old.clone(), new.clone(), unknown.clone()],
        &["old", ""],
    );
    assert!(report.in_baseline(&old));
    assert!(!report.in_baseline(&new));
    assert!(!report.in_baseline(&unknown));
    assert_eq!(
        baseline_note(&report, &old).as_deref(),
        Some(
            "Also in the baseline (old-report): it was there before. It still counts and still needs attention; only \
             `--fail-on` leaves it out."
        )
    );
    assert_eq!(baseline_note(&report, &new), None);
    assert_eq!(baseline_note(&report, &unknown), None);

    // Compared with nothing, nothing was there before and nothing is said.
    let mut alone = report;
    alone.baseline = None;
    assert!(!alone.in_baseline(&old));
    assert_eq!(baseline_note(&alone, &old), None);
    assert_eq!(baseline_line(&alone), None);
}

#[test]
fn the_top_of_the_report_counts_what_is_new_and_what_was_there() {
    let said = |findings: Vec<Finding>, held: &[&str]| baseline_line(&compared(findings, held));
    let at = |line: usize, fingerprint: &str| finding("ast.sql", line, Severity::High, fingerprint);
    let after = "Every finding is listed and counted below either way.";
    assert_eq!(
        said(vec![at(1, "a"), at(2, "b"), at(3, "c")], &["a"]),
        Some(format!(
            "Compared with the baseline in old-report: 2 findings are new since then, 1 already there. {after}"
        ))
    );
    assert_eq!(
        said(vec![at(1, "a"), at(2, "b"), at(3, "c")], &["a", "c"]),
        Some(format!(
            "Compared with the baseline in old-report: 1 finding is new since then, 2 already there. {after}"
        ))
    );
}

#[test]
fn a_group_of_low_findings_counts_each_one_that_was_there_before() {
    let low = |rule: &str, line: usize, fingerprint: &str| {
        finding(rule, line, Severity::Low, fingerprint)
    };
    let report = compared(
        vec![
            low("bandit.B311", 1, "a"),
            low("bandit.B311", 2, "b"),
            low("bandit.B311", 3, "c"),
            low("bandit.B311", 4, "new"),
            low("bandit.B101", 5, "also new"),
        ],
        &["a", "b", "c"],
    );
    let (rest, groups) = split_low(&report, report.findings.iter().collect());
    assert!(rest.is_empty(), "the setup: all are low");
    let said: Vec<(&str, usize, usize)> = groups
        .iter()
        .map(|g| (g.rule.as_str(), g.count, g.in_baseline))
        .collect();
    assert_eq!(said, [("bandit.B311", 4, 3), ("bandit.B101", 1, 0)]);
}

fn set_aside(verdict: &str, f: &Finding, why: &str) -> SetAside {
    SetAside {
        finding: f.clone(),
        verdict: verdict.to_owned(),
        why: why.to_owned(),
        by: "owner".to_owned(),
        on: "2026-10-04".to_owned(),
        sealed: sv_check::seal::Sealed::Here,
    }
}

#[test]
fn an_acceptance_is_shown_only_beside_the_finding_it_was_given_for() {
    let accepted = finding("ast.sql", 1, Severity::High, "print");
    let mut report = empty_report(Vec::new());
    report.set_aside = vec![set_aside(ACCEPTED_RISK, &accepted, "one user, on my own")];
    assert_eq!(
        accepted_note(&report, &accepted).as_deref(),
        Some(
            "Known and accepted as a risk for now. Recorded through `sv review` on this computer: the owner accepted it \
             on 2026-10-04: \"one user, on my own\". It still needs attention; the acceptance lapses after 90 days."
        )
    );
    // Another finding of the same rule, and another rule's with the same fingerprint, were accepted by nobody.
    for other in [
        finding("ast.sql", 9, Severity::High, "other"),
        finding("ast.eval", 1, Severity::High, "print"),
    ] {
        assert_eq!(accepted_note(&report, &other), None, "{other:?}");
    }
    // Set aside as a false alarm is not accepted as a risk.
    report.set_aside = vec![set_aside(FALSE_ALARM, &accepted, "not a query")];
    assert_eq!(accepted_note(&report, &accepted), None);
}

#[test]
fn the_false_alarms_are_each_listed_with_who_when_and_why_and_an_accepted_risk_is_not_one() {
    let wrong = finding("ast.sql", 7, Severity::High, "a");
    let risk = finding("ast.eval", 8, Severity::Medium, "b");
    let mut report = empty_report(Vec::new());
    report.set_aside = vec![
        set_aside(ACCEPTED_RISK, &risk, "one user, on my own"),
        set_aside(FALSE_ALARM, &wrong, "a fixed string"),
    ];
    let line = "[high] what ast.sql found (app.py, line 7; `ast.sql`). Recorded through `sv review` on this computer: \
                the owner set it aside as a false alarm on 2026-10-04: \"a fixed string\"";
    assert_eq!(false_alarm_lines(&report), [line]);
    let entries = false_alarm_entries(&report);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, line);
    assert!(
        entries[0].1.contains("rule=ast.sql"),
        "the link names the rule on its line: {}",
        entries[0].1
    );
}
