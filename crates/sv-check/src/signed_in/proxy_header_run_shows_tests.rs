//! Which findings of a run show an answer in stackvet.toml to be wrong (`crate::run_shows`; backlog 0963): the
//! one the check of a kept session makes, as the check makes it, and nothing made to look like it.

use super::proxy_header_tests::{HeaderApp, run_app, users};
use super::*;
use crate::run_shows::{SHOWN, shown};
use sv_frameworks::Condition;

fn keeping_a_session() -> HeaderApp {
    let mut app = HeaderApp::new();
    app.keeps_a_session = true;
    app
}

fn setting_a_preference() -> HeaderApp {
    let mut app = HeaderApp::new();
    app.sets_a_preference = true;
    app
}

#[test]
fn the_finding_of_a_kept_session_shows_the_app_keeps_sessions() {
    let (o, _) = run_app(keeping_a_session(), &users());
    let finding = o
        .findings
        .iter()
        .find(|f| f.rule_id == KEEPS_A_SESSION_RULE)
        .unwrap_or_else(|| panic!("the setup: the run reports the session: {:#?}", o.steps));
    let seen = shown(&o.findings);
    assert_eq!(seen.len(), 1, "{seen:#?}");
    assert_eq!(seen[0].0, Condition::Sessions);
    assert!(std::ptr::eq(seen[0].1, finding));
    // The finding credits nothing and names no requirement: it is about stackvet.toml, and no rule of ASVS.
    assert!(finding.requirement_ids.is_empty());
}

#[test]
fn a_run_that_found_no_kept_session_shows_nothing() {
    // An honest app, and one made to look like it keeps a session: a cookie is set, and it opens nothing.
    for app in [HeaderApp::new(), setting_a_preference()] {
        let (o, _) = run_app(app, &users());
        assert!(shown(&o.findings).is_empty(), "{:#?}", o.findings);
    }
    assert!(shown(&[]).is_empty());
}

#[test]
fn a_finding_that_only_looks_like_it_shows_nothing_and_two_show_it_once() {
    let (o, _) = run_app(keeping_a_session(), &users());
    let real = o
        .findings
        .iter()
        .find(|f| f.rule_id == KEEPS_A_SESSION_RULE)
        .expect("the setup")
        .clone();
    // The same words under another rule: an outside tool's, a longer one, a shorter one, another case.
    let look_alikes: Vec<Finding> = [
        format!("semgrep.{KEEPS_A_SESSION_RULE}"),
        format!("{KEEPS_A_SESSION_RULE}-fixed"),
        KEEPS_A_SESSION_RULE.trim_start_matches("probe.").to_owned(),
        KEEPS_A_SESSION_RULE.to_uppercase(),
        String::new(),
    ]
    .into_iter()
    .map(|rule_id| {
        let mut other = real.clone();
        other.rule_id = rule_id;
        other
    })
    .collect();
    assert!(shown(&look_alikes).is_empty());

    let mut second = real.clone();
    second.title = "the second".to_owned();
    let both = [look_alikes[0].clone(), real.clone(), second];
    let seen = shown(&both);
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].1.title, real.title);
}

#[test]
fn the_list_names_the_one_rule_and_the_answer_it_shows_wrong() {
    // A rule added to the list is a decision (ADR-015): this fails until the test is told of it.
    assert_eq!(SHOWN, &[(KEEPS_A_SESSION_RULE, Condition::Sessions)]);
    assert_eq!(KEEPS_A_SESSION_RULE, "probe.proxy-identity-keeps-session");
}
