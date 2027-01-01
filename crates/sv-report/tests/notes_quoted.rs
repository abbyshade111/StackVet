//! The notes under a finding hand over each piece that is not `sv`'s own (backlog 0924), so an AI coding tool's answer
//! can fence it, and read the same as before when nothing is done to it.

use sv_check::finding::{Confidence, Finding, Location, Outranked, Severity};
use sv_report::told::Words;
use sv_report::{fence::Fence, finding_notes, finding_notes_said};

/// A finding of `rule`, with a title and a fix.
fn finding(rule: &str) -> Finding {
    Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: rule.into(),
        title: "a title".into(),
        severity: Severity::Low,
        confidence: Confidence::High,
        location: Location {
            file: "a.js".into(),
            line: 1,
        },
        secret: None,
        requirement_ids: Vec::new(),
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: "a fix".into(),
    }
}

#[test]
fn every_piece_that_is_not_ours_is_handed_over() {
    let mut f = finding("ast.shell-command");
    f.outranked = Some(Outranked::LogsOnlyIds {
        names: vec!["app_says_this_id".to_owned()],
    });
    f.bundled_library = Some("the library the app says 1.2.3".to_owned());
    f.also_on_this_line = vec![
        finding("config.latest-image"),
        finding("semgrep.a-tools-rule"),
    ];
    f.also_reported_by = vec!["bandit.another-rule".to_owned(), "ast.sql-built".to_owned()];

    let fence = Fence::for_draft("");
    let tag = fence.tag().unwrap();
    let marked = finding_notes_said(&f)
        .iter()
        .map(|note| Words::of(&fence, &[note]).text().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
        .replace(&format!("</{tag}>"), "]]")
        .replace(&format!("<{tag}>"), "[[");
    for piece in [
        "[[app_says_this_id]]",
        "[[the library the app says 1.2.3]]",
        "[[a title]]",
        "[[a fix]]",
        "[[semgrep.a-tools-rule]]",
        "[[bandit.another-rule]]",
    ] {
        assert!(marked.contains(piece), "{piece}: {marked}");
    }
    // `sv`'s own rules are its own words, and nothing else changes.
    assert!(marked.contains("`config.latest-image`"), "{marked}");
    assert!(marked.contains("`ast.sql-built`"), "{marked}");
    let plain = marked.replace("[[", "").replace("]]", "");
    assert_eq!(plain, finding_notes(&f).join("\n"));
}
