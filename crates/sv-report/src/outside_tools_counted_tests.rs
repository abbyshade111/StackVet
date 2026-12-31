//! The table of outside tools counts what a tool found even when the report lists it under another finding on the same
//! line (backlog 1016): a tool that found the `eval` StackVet found was said to have found nothing.

use crate::next_step_tests::empty_report;
use sv_check::Severity;

fn at(rule: &str, severity: Severity, line: usize, cwe: &str) -> sv_check::Finding {
    sv_check::finding::found(sv_check::Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: rule.into(),
        severity,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: "app.py".into(),
            line,
        },
        secret: None,
        requirement_ids: Vec::new(),
        cwe: vec![cwe.into()],
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    })
}

/// A report on `findings`, gathered as `sv report` gathers them, by a run in which Bandit and Semgrep ran.
fn report(findings: Vec<sv_check::Finding>) -> crate::Report {
    let ran = |rules: &str, name: &str| {
        crate::Examined::ran(rules)
            .with_tool(Some(sv_check::adapters::ToolRun {
                program: name.into(),
                version: Some("1".into()),
                ..Default::default()
            }))
            .as_outside_tool(name)
    };
    let mut report = empty_report(Vec::new());
    report.findings = sv_check::finding::one_per_line(findings);
    report.examined = vec![ran("bandit.", "Bandit"), ran("semgrep.", "Semgrep")];
    report
}

/// What the table says each tool found, and agreed on.
fn counted(report: &crate::Report) -> Vec<(String, usize, usize)> {
    crate::outside_tools(report)
        .into_iter()
        .map(|r| (r.name, r.found, r.agreed))
        .collect()
}

#[test]
fn a_finding_listed_under_a_worse_one_on_its_line_is_still_the_tools() {
    let report = report(vec![
        at("ast.dynamic-code-execution", Severity::High, 4, "CWE-95"),
        at("bandit.B307", Severity::Medium, 4, "CWE-78"),
        at("semgrep.eval", Severity::Medium, 4, "CWE-94"),
        at("ast.weak-hash", Severity::Low, 4, "CWE-328"),
        at("bandit.B101", Severity::Low, 9, "CWE-703"),
    ]);
    // The setup: line 4 is one entry, led by StackVet's own, with the three others under it.
    assert_eq!(report.findings.len(), 2);
    assert_eq!(report.findings[0].also_on_this_line.len(), 3);
    // Different problems on one line are found, not agreed on.
    assert_eq!(
        counted(&report),
        [("Bandit".into(), 2, 0), ("Semgrep".into(), 1, 0)]
    );
    for (name, page) in [
        ("report.html", crate::html::page(&report)),
        ("compliance.md", crate::markdown::compliance(&report)),
    ] {
        assert!(page.contains("counted here all the same"), "{name}: {page}");
    }
    assert!(
        crate::markdown::compliance(&report).contains("| Semgrep | Ran. | 1 | 1 | 0 |"),
        "the table's own row"
    );
}

#[test]
fn a_tool_that_reported_a_problem_listed_under_another_is_said_to_agree() {
    let mut weak = at("ast.weak-hash", Severity::Low, 4, "CWE-328");
    weak.also_reported_by = vec!["semgrep.md5".into()];
    let mut bandits = at("bandit.B608", Severity::Medium, 9, "CWE-89");
    bandits.also_reported_by = vec!["semgrep.sqli".into()];
    let report = report(vec![
        at("ast.dynamic-code-execution", Severity::High, 4, "CWE-95"),
        weak,
        bandits,
    ]);
    assert_eq!(report.findings[0].also_on_this_line.len(), 1, "the setup");
    assert_eq!(
        counted(&report),
        [("Bandit".into(), 1, 0), ("Semgrep".into(), 0, 2)]
    );
    // The second it agreed on is Bandit's, not StackVet's, so the heading does not say StackVet's.
    for page in [
        crate::html::page(&report),
        crate::markdown::compliance(&report),
    ] {
        assert!(page.contains("agreed with another check"), "{page}");
        assert!(!page.contains("agreed with StackVet"), "{page}");
    }
}

#[test]
fn a_tool_does_not_agree_with_itself() {
    // Several of Semgrep's rules can name one problem, as three did on one `eval`.
    let mut semgreps = at("semgrep.user-eval", Severity::High, 4, "CWE-95");
    semgreps.also_reported_by = vec!["semgrep.eval-detected".into()];
    assert_eq!(
        counted(&report(vec![semgreps])),
        [("Bandit".into(), 0, 0), ("Semgrep".into(), 1, 0)]
    );
}

/// Who really looked is said in the tool's own row (backlog 1065): the program that stood in for it, and the files its
/// rules came from.
#[test]
fn a_tools_row_names_the_program_that_stood_in_for_it_and_the_rules_it_read() {
    use sv_check::adapters::{ToolRun, rules_folder::RulesRead};
    let row = |run: ToolRun| {
        let mut report = empty_report(Vec::new());
        report.examined = vec![
            crate::Examined::ran("semgrep.")
                .with_tool(Some(run))
                .as_outside_tool("Semgrep"),
        ];
        crate::outside_tools(&report).remove(0)
    };
    let by = |program: &str| ToolRun {
        program: program.into(),
        ..Default::default()
    };
    assert_eq!(row(by("opengrep")).name, "Semgrep (opengrep in its place)");
    assert_eq!(row(by("Semgrep")).name, "Semgrep");
    assert_eq!(row(by("")).name, "Semgrep");

    let rules = |file: &str, changed: Option<&str>| RulesRead {
        file: file.into(),
        sha256: String::new(),
        changed: changed.map(str::to_owned),
    };
    let with_rules = ToolRun {
        rules: vec![
            rules("python.yml", Some("2026-12-30")),
            rules("ruby.yml", None),
        ],
        ..by("Semgrep")
    };
    assert_eq!(
        row(with_rules).what,
        "Ran. Its rules were read from files downloaded beforehand: `python.yml` (last changed 2026-12-30), `ruby.yml`."
    );
}

#[test]
fn a_tool_ran_when_its_version_or_its_time_is_known() {
    let row = |version: Option<&str>, took: Option<&str>| crate::ToolRow {
        name: "Bandit".into(),
        what: String::new(),
        version: version.map(str::to_owned),
        found: 0,
        agreed: 0,
        took: took.map(str::to_owned),
    };
    let none = row(None, None);
    assert!(crate::no_outside_tool_ran(std::slice::from_ref(&none)));
    for ran in [
        row(Some("1.9"), None),
        row(None, Some("0.1 s")),
        row(Some("1.9"), Some("0.1 s")),
    ] {
        assert!(
            !crate::no_outside_tool_ran(&[none.clone(), ran.clone()]),
            "{ran:?}"
        );
    }
}
