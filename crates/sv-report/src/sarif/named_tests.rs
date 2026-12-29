//! Backlog 0933: a rule whose findings each name what they are about in their title is still described, in the
//! SARIF file's list of rules, by what the rule says, not by "each result says what it found".
//!
//! The settings checks' titles end `: <the thing>` since 26 December 2026, so two findings of one rule no longer
//! have one title. GitHub shows a rule's short description as the alert's name.

use super::rule_entry;

fn finding(rule: &str, title: &str) -> sv_check::Finding {
    sv_check::Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: title.into(),
        severity: sv_check::Severity::High,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: "supabase/migrations/1.sql".into(),
            line: 1,
        },
        secret: None,
        requirement_ids: vec!["V8.2.2".into()],
        cwe: vec!["CWE-862".into()],
        description: format!("{title}, described."),
        impact: "Anyone can read it.".into(),
        fix: "Turn it on.".into(),
        also_reported_by: Vec::new(),
        fingerprint: "0123456789abcdef".into(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    }
}

fn short(rule: &str, titles: &[&str]) -> String {
    let findings: Vec<sv_check::Finding> = titles.iter().map(|t| finding(rule, t)).collect();
    let refs: Vec<&sv_check::Finding> = findings.iter().collect();
    rule_entry(rule, &refs)["shortDescription"]["text"]
        .as_str()
        .expect("a short description")
        .to_owned()
}

/// A rule `sv` keeps no data for, as every settings check is: its entry is made from its findings.
const RULE: &str = "config.supabase-table-without-rls";

#[test]
fn a_rule_whose_titles_each_name_a_thing_is_described_by_what_they_all_say() {
    assert_eq!(
        short(
            RULE,
            &[
                "A Supabase table has no row-level security: `notes`",
                "A Supabase table has no row-level security: `people`",
            ]
        ),
        "A Supabase table has no row-level security"
    );
    // One finding alone is described by its whole title, as before.
    assert_eq!(
        short(
            RULE,
            &["A Supabase table has no row-level security: `notes`"]
        ),
        "A Supabase table has no row-level security: `notes`"
    );
}

#[test]
fn titles_that_begin_differently_or_name_nothing_are_still_not_taken_from_any_one_finding() {
    for titles in [
        // Two that begin differently.
        [
            "One thing is wrong: `notes`",
            "Another thing is wrong: `notes`",
        ],
        // One that names nothing.
        [
            "A Supabase table has no row-level security: `notes`",
            "A Supabase table has no row-level security",
        ],
        // Neither names anything, and they differ.
        [
            "The page /admin opens without signing in",
            "The page /settings opens without signing in",
        ],
    ] {
        assert_eq!(
            short(RULE, &titles),
            format!("Rule {RULE}: each result says what it found."),
            "{titles:?}"
        );
    }
}
