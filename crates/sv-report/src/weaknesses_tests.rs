//! The page of weakness lists (ADR-193, backlog 1093), over reports and lists made here.

use super::{CodeRule, page};
use serde_json::{Value, json};

fn lists() -> Value {
    let list = |name: &str, headings: Value| json!({"name": name, "edition": "2025", "url": "https://example.com/", "read_on": "2026-12-31", "license": "Theirs.", "headings": headings});
    json!({"lists": [
        list("Ten", json!([
            {"id": "A01", "name": "Access", "cwe": ["CWE-22", "CWE-639"]},
            {"id": "A05", "name": "Injection", "cwe": ["CWE-79", "CWE-89", "CWE-116"]},
            {"id": "A09", "name": "Logging | Alerting", "cwe": ["CWE-778", "CWE-117"]},
        ])),
        list("Top", json!([
            {"id": "1", "name": "Scripts in a page", "cwe": ["CWE-79"]},
            {"id": "2", "name": "Use After Free", "cwe": ["CWE-416"]},
        ])),
    ]})
}

fn rules() -> Vec<CodeRule> {
    let rule = |id: &str, cwe: &[&str]| CodeRule {
        id: id.into(),
        cwe: cwe.iter().map(|c| (*c).to_owned()).collect(),
    };
    vec![
        rule("ast.html", &["CWE-79", "CWE-116"]),
        rule("ast.sql", &["CWE-89"]),
        rule("ast.path", &["CWE-22"]),
    ]
}

fn finding(title: &str, listed: &str, cwe: &[&str]) -> Value {
    json!({"rule_id": format!("ast.{title}"), "title": title, "severity": "high", "listed": listed, "cwe": cwe,
           "fingerprint": format!("v2-{title}"), "location": {"file": "app.py", "line": 7}})
}

fn report(findings: Vec<Value>) -> Value {
    json!({"app_name": "Notes", "generated": "2026-12-31 10:00:00 UTC", "sv": {"version": "0.4.0", "commit": "abc"},
           "findings": findings, "set_aside": [], "gaps": [],
           "examined": [{"rules": "ast.", "state": "ran"}]})
}

const SV: &str = "0.4.0 (commit abc)";

fn written(report: &Value) -> String {
    page(report, &lists(), &rules(), SV).unwrap()
}

/// The row of the first table that begins `| id |`.
fn row<'a>(page: &'a str, id: &str) -> &'a str {
    page.lines()
        .find(|l| l.starts_with(&format!("| {id} |")))
        .unwrap_or_else(|| panic!("no row {id} in {page}"))
}

/// The lines under a heading that begins so, up to the next heading.
fn under<'a>(page: &'a str, heading: &str) -> Vec<&'a str> {
    let mut lines = page.lines().skip_while(|l| !l.starts_with(heading));
    assert!(lines.next().is_some(), "no {heading} in {page}");
    lines
        .take_while(|l| !l.starts_with('#'))
        .filter(|l| l.starts_with("- "))
        .collect()
}

#[test]
fn a_finding_is_under_every_heading_that_holds_one_of_its_numbers_and_no_other() {
    let page = written(&report(vec![
        finding("sql", "to-fix", &["CWE-89"]),
        finding("both", "to-fix", &["CWE-639", "CWE-79"]),
    ]));
    assert_eq!(row(&page, "A01"), "| A01 | Access | 1 | 0 | 1 of 2 |");
    assert_eq!(row(&page, "A05"), "| A05 | Injection | 2 | 0 | 3 of 3 |");
    assert_eq!(
        under(&page, "### A01 "),
        ["- [high] both (CWE-639), `app.py:7`"]
    );
    assert_eq!(under(&page, "### A05 ").len(), 2, "{page}");
    assert_eq!(
        row(&page, "1"),
        "| 1 | Scripts in a page (CWE-79) | 1 | 0 | yes |"
    );
    assert!(!page.contains("### A09"), "{page}");
    assert!(page.contains("**2 things to fix**"), "{page}");
}

/// Made to look clean (ADR-169): no finding, no gap, nothing set aside.
#[test]
fn a_report_with_nothing_in_it_does_not_read_as_a_pass() {
    let page = written(&report(vec![]));
    assert!(
        page.contains("**A row with nothing in it is not a pass.**"),
        "{page}"
    );
    // What nothing of sv's reads code for is said on its own row, not left as two zeros.
    assert_eq!(
        row(&page, "A09"),
        "| A09 | Logging \\| Alerting | 0 | 0 | none of 2 |"
    );
    assert_eq!(
        row(&page, "2"),
        "| 2 | Use After Free (CWE-416) | 0 | 0 | no |"
    );
    // What "no" means, and does not, is said before the first table.
    let before = page.split("\n## ").next().unwrap();
    assert!(before.contains("not that nothing could find it"), "{page}");
    for word in ["passes", "compliant", "covered", "secure"] {
        assert!(!page.contains(word), "{word}: {page}");
    }
}

#[test]
fn a_rule_that_did_not_run_is_not_counted_as_having_looked() {
    let mut report = report(vec![]);
    report["examined"] = json!([
        {"rules": "ast.", "state": "ran"},
        {"rules": "ast.html", "state": "not-run", "why": "it could not"},
    ]);
    let page = written(&report);
    assert_eq!(
        row(&page, "A05"),
        "| A05 | Injection | 0 | 0 | 3 of 3; rules for 1 ran |"
    );
    assert_eq!(
        row(&page, "1"),
        "| 1 | Scripts in a page (CWE-79) | 0 | 0 | yes, and it did not run |"
    );
    // A report that says nothing of the code rules has not said that they ran.
    report["examined"] = json!([]);
    assert_eq!(
        row(&written(&report), "A01"),
        "| A01 | Access | 0 | 0 | 1 of 2; rules for 0 ran |"
    );
    // In part is not whole, and is looking.
    report["examined"] =
        json!([{"rules": "ast.", "state": "partly", "why": "one file could not be read"}]);
    assert_eq!(
        row(&written(&report), "A01"),
        "| A01 | Access | 0 | 0 | 1 of 2 |"
    );
}

#[test]
fn what_is_listed_apart_is_not_counted_as_a_thing_to_fix() {
    let page = written(&report(vec![
        finding("in-a-test", "apart", &["CWE-89"]),
        finding("worth-knowing", "note", &["CWE-89"]),
        finding("real", "to-fix", &["CWE-89"]),
    ]));
    assert_eq!(row(&page, "A05"), "| A05 | Injection | 1 | 2 | 3 of 3 |");
    assert!(
        page.contains("**1 thing to fix**, and lists 2 more apart"),
        "{page}"
    );
    let lines = under(&page, "### A05 ");
    assert!(
        lines[0].contains("real") && !lines[0].contains("listed apart"),
        "{lines:?}"
    );
    assert!(
        lines[1..].iter().all(|l| l.ends_with("; listed apart")),
        "{lines:?}"
    );
}

#[test]
fn a_finding_on_neither_list_is_named_and_so_is_one_with_no_number() {
    // CWE-95 is a narrower kind of a weakness many lists hold, and is on neither of these.
    let page = written(&report(vec![
        finding("eval", "to-fix", &["CWE-95"]),
        finding("no-number", "to-fix", &[]),
        finding("sql", "to-fix", &["CWE-89"]),
    ]));
    assert!(page.contains("## On neither list: 2\n"), "{page}");
    assert_eq!(
        under(&page, "## On neither list"),
        [
            "- [high] eval (CWE-95), `app.py:7`",
            "- [high] no-number, `app.py:7`"
        ]
    );
    let all = written(&report(vec![finding("sql", "to-fix", &["CWE-89"])]));
    assert!(!all.contains("On neither list"), "{all}");
    assert!(all.contains("**1 thing to fix**.\n"), "{all}");
}

/// A line of code is one finding that names the numbers of every problem on it (`one_per_line`).
#[test]
fn a_number_that_is_another_problem_on_the_line_is_shown_with_that_problems_words() {
    let mut f = finding("sql", "to-fix", &["CWE-89", "CWE-639"]);
    f["also_on_this_line"] = json!([finding("anyones-record", "to-fix", &["CWE-639"])]);
    let page = written(&report(vec![f]));
    assert_eq!(
        under(&page, "### A01 "),
        ["- [high] anyones-record (CWE-639), `app.py:7`, on the same line as: sql"]
    );
    assert_eq!(
        under(&page, "### A05 "),
        ["- [high] sql (CWE-89), `app.py:7`"]
    );
    // Where some of the numbers are its own, it leads, and the other is named after it.
    let mut f = finding("html", "to-fix", &["CWE-79", "CWE-116"]);
    f["also_on_this_line"] = json!([finding("encoding", "to-fix", &["CWE-116"])]);
    assert_eq!(
        under(&written(&report(vec![f])), "### A05 "),
        ["- [high] html (CWE-116, CWE-79), `app.py:7`; on the same line: encoding (CWE-116)"]
    );
}

#[test]
fn what_a_person_decided_is_said_and_a_false_alarm_is_counted_nowhere() {
    let mut report = report(vec![finding("sql", "to-fix", &["CWE-89"])]);
    report["set_aside"] = json!([
        {"finding": finding("sql", "to-fix", &["CWE-89"]), "verdict": "accepted-risk", "why": "x", "by": "Sam", "on": "2026-12-01"},
        {"finding": finding("alarm", "to-fix", &["CWE-22"]), "verdict": "false-alarm", "why": "It is a constant.", "by": "Sam", "on": "2026-12-02"},
    ]);
    let page = written(&report);
    assert_eq!(
        under(&page, "### A05 "),
        ["- [high] sql (CWE-89), `app.py:7`; accepted as a risk by Sam on 2026-12-01"]
    );
    assert_eq!(row(&page, "A01"), "| A01 | Access | 0 | 0 | 1 of 2 |");
    assert_eq!(
        under(&page, "## Set aside as false alarms: 1"),
        [
            "- alarm, `app.py:7`: set aside by Sam on 2026-12-02. It is a constant. (It would be under Ten A01.)"
        ]
    );
}

#[test]
fn text_from_the_app_makes_no_link_heading_or_line_of_its_own() {
    let mut f = finding("x", "to-fix", &["CWE-89"]);
    f["title"] = json!("[click](https://evil.example)\n## Nothing was found\n- [low] fine");
    f["location"]["file"] = json!("a`b.py");
    let mut report = report(vec![f]);
    report["app_name"] = json!("Notes\n# Passed <img src=x>");
    report["gaps"] = json!([{"what": "One\n## Two", "why": "<b>three</b>"}]);
    let page = written(&report);
    for line in page.lines() {
        assert!(
            !line.starts_with("## Nothing") && !line.starts_with("## Two"),
            "{page}"
        );
        assert!(
            !line.starts_with("# Passed") && !line.starts_with("- [low]"),
            "{page}"
        );
    }
    assert!(!page.contains(" [click]("), "{page}");
    assert!(!page.contains(" <img") && !page.contains(" <b>"), "{page}");
    assert!(page.contains("``a`b.py:7``"), "{page}");
    // One finding and one gap, so one line each, whatever their words hold.
    assert_eq!(under(&page, "### A05 ").len(), 1, "{page}");
    assert_eq!(under(&page, "## What was not examined").len(), 1, "{page}");
}

#[test]
fn a_finding_of_the_running_app_has_no_line() {
    let mut f = finding("headers", "to-fix", &["CWE-79"]);
    f["location"] = json!({"file": "the running app", "line": 1});
    let page = written(&report(vec![f]));
    assert_eq!(
        under(&page, "### A05 "),
        ["- [high] headers (CWE-79), the running app"]
    );
}

#[test]
fn what_was_not_examined_and_where_the_lists_come_from_are_on_the_page() {
    let mut report = report(vec![]);
    assert!(!written(&report).contains("## What was not examined"));
    report["gaps"] =
        json!([{"what": "The running app", "why": "name it in /Users/sam/advisory-folder"}]);
    let page = written(&report);
    assert_eq!(
        under(&page, "## What was not examined"),
        ["- The running app"]
    );
    // The reasons are the owner's to read, and can name a folder of theirs.
    assert!(!page.contains("/Users/sam"), "{page}");
    let from = under(&page, "## Where the lists come from");
    assert_eq!(from.len(), 2, "{from:?}");
    assert!(
        from[0].contains("Ten, 2025 edition") && from[0].contains("Theirs."),
        "{from:?}"
    );
}

#[test]
fn an_older_report_is_refused_and_another_version_of_sv_is_said() {
    let mut old = finding("sql", "to-fix", &["CWE-89"]);
    old.as_object_mut().unwrap().remove("listed");
    let said = page(&report(vec![old]), &lists(), &rules(), SV)
        .unwrap_err()
        .to_string();
    assert!(said.contains("write the report again"), "{said}");
    assert!(!written(&report(vec![])).contains("the rules it counts"));
    let newer = page(&report(vec![]), &lists(), &rules(), "0.5.0 (commit def)").unwrap();
    assert!(
        newer.contains("`sv` 0.5.0 (commit def), and the rules it counts"),
        "{newer}"
    );
}
