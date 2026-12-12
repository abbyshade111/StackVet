//! V14.2.5 in part, a private page asked for as a style sheet (ADR-162): asked only at level 3, credited in part when
//! every address is refused, a finding when the person's own page comes back, and not assessed, with why, when another
//! page or a server error comes back or no private page was shown to be private.

use super::super::fake_app::*;
use super::*;

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == PRIVATE_PAGE_AS_STATIC_FILE.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&Finding> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == PRIVATE_PAGE_AS_STATIC_FILE.rule_id)
        .collect()
}

fn unassessed(o: &Outcome) -> Vec<&str> {
    o.not_assessed
        .iter()
        .filter(|(r, _)| r.contains(REQUIREMENT))
        .map(|(_, why)| why.as_str())
        .collect()
}

/// The run, and the ids of the requests it sent.
fn run(flaws: Flaws, users: &UsersSection, level: u8) -> (Outcome, Vec<String>) {
    let mut app = FakeApp::new(flaws);
    let o = run_app_at_level(&mut app, users, level);
    let sent = app.clock_log.iter().map(|(id, _)| id.clone()).collect();
    (o, sent)
}

/// The setup every judged case needs: the private page was shown opening for A and refused to a stranger.
fn private_page_shown(o: &Outcome) {
    assert!(
        o.verified
            .iter()
            .any(|v| v.check_id == PRIVATE_PAGE.rule_id),
        "{:?}",
        o.not_assessed
    );
}

#[test]
fn the_addresses_asked_add_a_style_sheet_name_and_keep_the_query_at_the_end() {
    assert_eq!(
        as_style_sheets("/account"),
        ["/account.css", "/account/sv-probe.css"]
    );
    assert_eq!(as_style_sheets("/account/"), ["/account/sv-probe.css"]);
    assert_eq!(
        as_style_sheets("/orders?page=2"),
        ["/orders.css?page=2", "/orders/sv-probe.css?page=2"]
    );
}

#[test]
fn below_level_3_nothing_is_asked_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let (o, sent) = run(Flaws::default(), &users(), level);
        private_page_shown(&o);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            unassessed(&o)
        );
        assert!(
            !sent.iter().any(|id| id.starts_with("css-page-")),
            "level {level}: {sent:?}"
        );
    }
}

#[test]
fn at_level_3_an_app_that_refuses_both_addresses_is_credited_in_part_with_the_cache_left_to_the_host()
 {
    let (o, sent) = run(Flaws::default(), &users(), 3);
    private_page_shown(&o);
    let credits = credits(&o);
    assert_eq!(credits.len(), 1, "{:?}", unassessed(&o));
    assert!(
        credits[0].contains("/account.css (404)")
            && credits[0].contains("/account/sv-probe.css (404)")
            && credits[0].contains("hosting account's setting"),
        "{}",
        credits[0]
    );
    assert!(
        o.verified
            .iter()
            .any(|v| v.check_id == PRIVATE_PAGE_AS_STATIC_FILE.rule_id && v.in_part),
        "credited whole"
    );
    assert!(found(&o).is_empty() && unassessed(&o).is_empty());
    // The person's own page asked just before, then each address.
    for id in ["css-page-0", "css-page-0-0", "css-page-0-1"] {
        assert!(sent.iter().any(|s| s == id), "{id} not sent: {sent:?}");
    }
}

#[test]
fn the_persons_own_page_served_at_an_address_ending_in_css_is_a_medium_finding_naming_each() {
    let (o, _) = run(
        Flaws {
            css_page_served: true,
            ..Flaws::default()
        },
        &users(),
        3,
    );
    private_page_shown(&o);
    let found = found(&o);
    assert_eq!(found.len(), 1, "{:?}", o.findings);
    assert_eq!(found[0].severity, Severity::Medium);
    assert!(
        found[0]
            .description
            .contains("/account.css, /account/sv-probe.css"),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
}

#[test]
fn another_page_served_there_is_not_credited_and_not_a_finding() {
    // A single-page app's catch-all: nothing private was served, and it is not the 404 or 302 asked for.
    let (o, _) = run(
        Flaws {
            css_shell: true,
            ..Flaws::default()
        },
        &users(),
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(
        why.iter()
            .any(|w| w.contains("/account.css (200)") && w.contains("not the user's own")),
        "{why:?}"
    );
}

#[test]
fn a_server_error_there_is_not_a_refusal() {
    let (o, _) = run(
        Flaws {
            css_crashes: true,
            ..Flaws::default()
        },
        &users(),
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(
        why.iter()
            .any(|w| w.contains("/account.css (500)") && w.contains("server error")),
        "{why:?}"
    );
}

#[test]
fn a_page_served_to_a_stranger_is_not_asked() {
    // `/account` is open to all, so it is not shown to be private, and nothing private can be served at `.css`.
    let (o, sent) = run(
        Flaws {
            private_open: true,
            ..Flaws::default()
        },
        &users(),
        3,
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("no private page to ask for")),
        "{:?}",
        unassessed(&o)
    );
    assert!(
        !sent.iter().any(|id| id.starts_with("css-page-")),
        "{sent:?}"
    );
}

#[test]
fn a_page_that_does_not_open_just_before_is_not_judged_and_the_others_are() {
    // `/nowhere` is refused to the signed-in user too, so it shows nothing; `/account` is still asked and credited.
    let mut u = users();
    u.private.push("/nowhere".into());
    let (o, sent) = run(Flaws::default(), &u, 3);
    assert!(
        sent.iter().any(|id| id == "css-page-1"),
        "the second page's own request was not sent: {sent:?}"
    );
    assert!(
        !sent.iter().any(|id| id.starts_with("css-page-1-")),
        "{sent:?}"
    );
    assert!(
        o.steps
            .iter()
            .any(|s| s.contains("not judged") && s.contains("/nowhere (404)")),
        "{:?}",
        o.steps
    );
    let credits = credits(&o);
    assert_eq!(credits.len(), 1, "{:?}", unassessed(&o));
    assert!(!credits[0].contains("/nowhere"), "{}", credits[0]);
}
