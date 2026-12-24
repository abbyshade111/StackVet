//! What two reports' data say changed between them (backlog 0900).

use super::*;
use serde_json::json;

fn finding(rule: &str, file: &str, said: &str) -> Value {
    json!({ "rule_id": rule, "title": "A title", "location": { "file": file, "line": 1 }, "description": said })
}

fn credit(check: &str, scope: &str) -> Value {
    json!({ "check_id": check, "scope": scope })
}

fn unknown(rule: &str, unit: &str, why: &str) -> Value {
    json!({ "rule_id": rule, "unit": unit, "why": why, "requirement_ids": [] })
}

/// A `cv check` report's data, which keeps its lists in `checked` itself.
fn check(findings: Vec<Value>, verified: Vec<Value>, not_assessed: Vec<Value>) -> Value {
    json!({
        "tool": "cv", "version": "1.0.0", "commit": "abc",
        "checked": { "findings": findings, "verified": verified, "not_assessed": not_assessed },
        "outside_tools": null,
    })
}

/// A `cv live` report's data, which keeps them in `live.evidence`.
fn live(findings: Vec<Value>, verified: Vec<Value>, not_assessed: Vec<Value>) -> Value {
    json!({
        "tool": "cv", "version": "1.0.0", "commit": "abc",
        "live": { "evidence": { "findings": findings, "verified": verified, "not_assessed": not_assessed } },
    })
}

#[test]
fn each_list_says_what_is_new_and_what_is_gone() {
    let before = check(
        vec![finding(
            "cv.a",
            "compose.yaml",
            "web sets `privileged` to `true`",
        )],
        vec![credit("cv.b", "The user of the image")],
        vec![unknown("cv.c", "the image", "no base image named")],
    );
    let now = check(
        vec![finding("cv.d", "Dockerfile", "the image runs as `root`")],
        vec![credit("cv.e", "The tag of the image")],
        vec![unknown("cv.f", "the service", "the file is not read")],
    );
    let since = between(&before, &now);
    assert!(since.compared);
    assert_eq!(
        since.new_findings,
        ["A title (`cv.d`): the image runs as `root`"]
    );
    assert_eq!(
        since.findings_gone,
        ["A title (`cv.a`): web sets `privileged` to `true`"]
    );
    assert_eq!(since.new_credits, ["`cv.e`: The tag of the image"]);
    assert_eq!(since.credits_gone, ["`cv.b`: The user of the image"]);
    assert_eq!(
        since.newly_not_assessed,
        ["`cv.f`, the service: the file is not read"]
    );
    assert_eq!(
        since.no_longer_not_assessed,
        ["`cv.c`, the image: no base image named"]
    );
    // A finding gone is never called fixed.
    let said = since.terminal();
    assert!(said.contains("was not shown to be fixed"), "{said}");
    assert!(!said.contains(NOTHING), "{said}");
}

#[test]
fn a_live_reports_evidence_is_read_from_where_it_keeps_it() {
    let before = live(
        vec![],
        vec![credit("cv.github-review", "main asks for a review")],
        vec![],
    );
    let now = live(
        vec![finding(
            "cv.github-review",
            "the repository",
            "main asks for no review",
        )],
        vec![],
        vec![],
    );
    let since = between(&before, &now);
    assert_eq!(since.new_findings.len(), 1);
    assert_eq!(since.credits_gone.len(), 1);
}

#[test]
fn a_setting_that_only_moved_down_its_file_is_the_same_setting() {
    // The setup: the same words on another line are told apart when the line is left in.
    assert_ne!("x (compose.yaml line 4)", "x (compose.yaml line 9)");
    assert_eq!(
        without_lines("x (compose.yaml line 4), line 12."),
        "x (compose.yaml line N), line N."
    );
    assert_eq!(without_lines("an outline of it"), "an outline of it");

    let before = check(
        vec![finding(
            "cv.a",
            "compose.yaml",
            "web sets `privileged` to `true` (compose.yaml line 4).",
        )],
        vec![credit("cv.b", "`user` is `app` in Dockerfile line 2.")],
        vec![],
    );
    let now = check(
        vec![finding(
            "cv.a",
            "compose.yaml",
            "web sets `privileged` to `true` (compose.yaml line 9).",
        )],
        vec![credit("cv.b", "`user` is `app` in Dockerfile line 7.")],
        vec![],
    );
    let since = between(&before, &now);
    assert_eq!(since.lists(), [], "{since:?}");
    assert!(since.terminal().contains(NOTHING));
    // A value that changed is a change.
    let other = check(
        vec![finding(
            "cv.a",
            "compose.yaml",
            "web sets `privileged` to `yes` (compose.yaml line 9).",
        )],
        vec![credit("cv.b", "`user` is `app` in Dockerfile line 7.")],
        vec![],
    );
    let since = between(&before, &other);
    assert_eq!(
        (since.new_findings.len(), since.findings_gone.len()),
        (1, 1)
    );
}

#[test]
fn one_more_of_the_same_words_is_new() {
    let one = finding(
        "cv.nginx",
        "nginx.conf",
        "a server block sets no header (nginx.conf line 3).",
    );
    let again = finding(
        "cv.nginx",
        "nginx.conf",
        "a server block sets no header (nginx.conf line 30).",
    );
    let third = finding(
        "cv.nginx",
        "nginx.conf",
        "a server block sets no header (nginx.conf line 60).",
    );
    let before = check(vec![one.clone()], vec![], vec![]);
    let now = check(vec![one.clone(), again.clone(), third], vec![], vec![]);
    let since = between(&before, &now);
    assert_eq!(since.new_findings.len(), 1);
    assert!(
        since.new_findings[0].ends_with("(2 of these)"),
        "{:?}",
        since.new_findings
    );
    assert!(since.findings_gone.is_empty());
    let since = between(&now, &check(vec![one, again], vec![], vec![]));
    assert_eq!(since.findings_gone.len(), 1);
    assert!(!since.findings_gone[0].contains("of these"));
}

#[test]
fn another_cv_and_outside_tools_are_said() {
    let before = check(vec![], vec![], vec![]);
    let mut now = check(vec![], vec![], vec![]);
    let same = between(&before, &now);
    assert_eq!(same.earlier_cv, None);
    assert!(!same.outside_tools_left_out);
    assert!(!same.terminal().contains("not this cv"));

    now["commit"] = json!("def");
    now["outside_tools"] = json!({ "findings": [] });
    let since = between(&before, &now);
    assert_eq!(since.earlier_cv.as_deref(), Some("cv 1.0.0, commit abc"));
    assert!(since.outside_tools_left_out);
    let said = since.terminal();
    assert!(
        said.contains("written by cv 1.0.0, commit abc, which is not this cv"),
        "{said}"
    );
    assert!(said.contains(TOOLS), "{said}");
    assert!(since.markdown().contains(TOOLS));
    assert!(since.html().contains(TOOLS));
}

#[test]
fn nothing_an_earlier_report_held_starts_a_line_or_a_heading_of_its_own() {
    let before = check(
        vec![finding(
            "cv.a",
            "x",
            "one\n## Forged heading\n\u{1b}[2Jtwo <script>",
        )],
        vec![],
        vec![],
    );
    let since = between(&before, &check(vec![], vec![], vec![]));
    // The setup: the words are in the list as the report held them.
    assert!(since.findings_gone[0].contains("\n## Forged heading\n"));

    let said = since.terminal();
    assert!(!said.contains('\u{1b}'), "{said:?}");
    assert!(
        said.lines()
            .all(|l| l.is_empty() || l.starts_with("  ") || l == format!("{HEADING}:")),
        "{said:?}"
    );
    let page = since.markdown();
    assert!(!page.lines().any(|l| l.starts_with("## Forged")), "{page}");
    let page = since.html();
    assert!(!page.contains("<script>"), "{page}");
}

#[test]
fn a_report_not_compared_says_why_and_lists_nothing() {
    let since = Since {
        why_not: Some("that report's data could not be read".to_owned()),
        ..Since::default()
    };
    assert!(!since.compared);
    let said = since.terminal();
    assert!(
        said.contains("was not compared with the one that was in this folder: that report's data could not be read."),
        "{said}"
    );
    assert!(!said.contains(NOTHING), "{said}");
}
