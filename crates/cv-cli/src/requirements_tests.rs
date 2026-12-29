//! The requirement rows `cv` writes for the OSCAL export (backlog 0735), from `cv`'s own rules run on a small folder:
//! never *checked*, and nothing not assessed is ever a pass.

use super::*;

fn checked(test: &str, settings: &str) -> cv_rules::Checked {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-rows-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("web")).unwrap();
    std::fs::write(root.join("web/settings.py"), settings).unwrap();
    std::fs::write(root.join("requirements.txt"), "Django==5.2\n").unwrap();
    let table = cv_rules::defaults::Table::load().expect("the table of defaults");
    let checked = cv_rules::check(&root, &table);
    assert!(
        checked
            .assessed
            .iter()
            .any(|a| a.rule_id == "cv.django-session-cookie-secure"),
        "the setup: the Django rules ran: {:?}",
        checked.assessed
    );
    let _ = std::fs::remove_dir_all(&root);
    checked
}

fn rows_of(checked: &cv_rules::Checked) -> Vec<Value> {
    let findings: Vec<&Finding> = checked.evidence.findings.iter().collect();
    rows(
        &checked.rules,
        &findings,
        &[],
        &checked.evidence.verified,
        &|id| (id == "V3.3.1").then(|| "its words".to_owned()),
    )
}

fn status_of<'a>(rows: &'a [Value], id: &str) -> &'a str {
    rows.iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("no row for {id}: {rows:?}"))["status"]
        .as_str()
        .unwrap()
}

#[test]
fn every_requirement_a_rule_cites_is_a_row_whether_or_not_it_was_settled() {
    let c = checked(
        "all",
        "SESSION_COOKIE_SECURE = True\nCSRF_COOKIE_SECURE = True\n",
    );
    let rows = rows_of(&c);
    let mut cited: Vec<&str> = c
        .rules
        .iter()
        .flat_map(|r| r.requirement_ids.iter().copied())
        .collect();
    cited.sort_unstable();
    cited.dedup();
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, cited);
    assert!(
        ids.contains(&"V3.3.1") && ids.contains(&"V13.4.2"),
        "the setup: {ids:?}"
    );
}

#[test]
fn a_credit_is_checked_in_part_a_finding_needs_attention_and_nothing_read_is_not_verified() {
    let safe = rows_of(&checked(
        "safe",
        "SESSION_COOKIE_SECURE = True\nCSRF_COOKIE_SECURE = True\n",
    ));
    assert_eq!(status_of(&safe, "V3.3.1"), "checked-in-part");
    let v3 = safe.iter().find(|r| r["id"] == "V3.3.1").unwrap();
    assert_eq!(v3["description"], "its words");
    assert!(!v3["checked_by"].as_array().unwrap().is_empty());
    // No package.json, so NODE_ENV was never read: its requirements are not verified, never a pass.
    assert_eq!(status_of(&safe, "V13.4.2"), "not-verified");
    // The joins never credit, so their requirements are not verified either.
    assert_eq!(status_of(&safe, "V13.3.1"), "not-verified");

    // One cookie safe and one not: the finding outranks the credit.
    let mixed = rows_of(&checked(
        "mixed",
        "SESSION_COOKIE_SECURE = True\nCSRF_COOKIE_SECURE = False\n",
    ));
    assert_eq!(status_of(&mixed, "V3.3.1"), "needs-attention");
    let v3 = mixed.iter().find(|r| r["id"] == "V3.3.1").unwrap();
    assert!(!v3["findings"].as_array().unwrap().is_empty());
}

#[test]
fn cv_never_writes_checked() {
    for (test, settings) in [
        (
            "never-1",
            "SESSION_COOKIE_SECURE = True\nCSRF_COOKIE_SECURE = True\n",
        ),
        ("never-2", "SESSION_COOKIE_SECURE = False\n"),
        ("never-3", "X = 1\n"),
    ] {
        for row in rows_of(&checked(test, settings)) {
            assert_ne!(row["status"], "checked", "{test}: {row}");
        }
    }
}

/// A requirement only an outside tool's finding cites, and that finding set aside as a false alarm (backlog 0903): the row
/// stays, not verified, rather than going from the list as if nothing had been asked.
#[test]
fn a_requirement_only_a_false_alarm_cites_stays_in_the_list_and_is_not_verified() {
    let c = checked("false-alarm", "SESSION_COOKIE_SECURE = False\n");
    let mut theirs = c.evidence.findings[0].clone();
    theirs.rule_id = "trivy.DS-0002".into();
    theirs.requirement_ids = vec!["V13.2.2".into()];
    assert!(
        !rows_of(&c).iter().any(|r| r["id"] == "V13.2.2"),
        "the setup: no rule of cv's cites it"
    );
    let rows = rows(&c.rules, &[], &[&theirs], &c.evidence.verified, &|_| None);
    assert_eq!(status_of(&rows, "V13.2.2"), "not-verified");
}
