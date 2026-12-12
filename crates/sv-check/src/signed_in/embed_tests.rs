//! V3.5.8, a private page asked for the way another site embeds it (ADR-162): asked only at level 3, credited in part
//! when refused or kept to its site by `Cross-Origin-Resource-Policy`, a Low finding when served with neither, and not
//! assessed, with why, when the same request from the app's own page is refused, when another page, a server error,
//! or no answer comes back, or when no private page was shown to be private.

use super::super::fake_app::*;
use super::*;

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == PRIVATE_PAGE_EMBEDDABLE.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&Finding> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == PRIVATE_PAGE_EMBEDDABLE.rule_id)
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
fn run(flaws: Flaws, level: u8) -> (Outcome, Vec<String>) {
    let mut app = FakeApp::new(flaws);
    let o = run_app_at_level(&mut app, &users(), level);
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

fn answer(headers: &[(&str, &str)]) -> ProbeResponse {
    ProbeResponse {
        id: "x".into(),
        status: 200,
        headers: headers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        body: String::new(),
    }
}

#[test]
fn the_request_carries_what_a_browser_sends_for_another_sites_image() {
    let sent = embedded_by("cross-site");
    let has = |name: &str, value: &str| sent.iter().any(|(k, v)| k == name && v == value);
    assert!(
        has("Sec-Fetch-Site", "cross-site")
            && has("Sec-Fetch-Mode", "no-cors")
            && has("Sec-Fetch-Dest", "image"),
        "{sent:?}"
    );
}

#[test]
fn only_same_origin_or_same_site_keeps_an_answer_to_its_site() {
    assert!(keeps_to_its_site(&answer(&[(
        "cross-origin-resource-policy",
        "same-origin"
    )])));
    assert!(keeps_to_its_site(&answer(&[(
        "cross-origin-resource-policy",
        " Same-Site "
    )])));
    assert!(!keeps_to_its_site(&answer(&[(
        "cross-origin-resource-policy",
        "cross-origin"
    )])));
    assert!(!keeps_to_its_site(&answer(&[])));
}

#[test]
fn below_level_3_nothing_is_asked_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let (o, sent) = run(Flaws::default(), level);
        private_page_shown(&o);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            unassessed(&o)
        );
        assert!(
            !sent.iter().any(|id| id.starts_with("embed-")),
            "level {level}: {sent:?}"
        );
    }
}

#[test]
fn at_level_3_an_app_that_refuses_another_sites_request_is_credited_in_part() {
    let (o, sent) = run(Flaws::default(), 3);
    private_page_shown(&o);
    let credits = credits(&o);
    assert_eq!(credits.len(), 1, "{:?}", unassessed(&o));
    assert!(
        credits[0].contains("/account (refused, 403)")
            && credits[0].contains("the same request from the app's own page was served"),
        "{}",
        credits[0]
    );
    assert!(
        o.verified
            .iter()
            .any(|v| v.check_id == PRIVATE_PAGE_EMBEDDABLE.rule_id && v.in_part),
        "credited whole"
    );
    assert!(found(&o).is_empty() && unassessed(&o).is_empty());
    // The control from the app's own page first, then another site's request.
    let at = |id: &str| sent.iter().position(|s| s == id);
    assert!(
        at("embed-0-same-site").is_some() && at("embed-0-same-site") < at("embed-0"),
        "{sent:?}"
    );
}

#[test]
fn an_app_that_serves_it_with_cross_origin_resource_policy_is_credited_in_part() {
    let (o, _) = run(
        Flaws {
            embed_corp: true,
            ..Flaws::default()
        },
        3,
    );
    private_page_shown(&o);
    let credits = credits(&o);
    assert_eq!(credits.len(), 1, "{:?}", unassessed(&o));
    assert!(
        credits[0].contains("/account (served with Cross-Origin-Resource-Policy: same-origin)"),
        "{}",
        credits[0]
    );
    assert!(found(&o).is_empty());
}

#[test]
fn the_page_served_to_another_site_with_neither_defense_is_a_low_finding() {
    let (o, _) = run(
        Flaws {
            embeddable: true,
            ..Flaws::default()
        },
        3,
    );
    private_page_shown(&o);
    let found = found(&o);
    assert_eq!(found.len(), 1, "{:?}", o.findings);
    assert_eq!(found[0].severity, Severity::Low);
    assert!(
        found[0]
            .description
            .contains("/account served the user's own page")
            && found[0].description.contains("SameSite=Lax"),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
}

#[test]
fn an_app_that_refuses_its_own_sites_request_too_is_not_credited() {
    // A refusal of anything carrying `Sec-Fetch-Site` is not a refusal of another site.
    let (o, sent) = run(
        Flaws {
            sec_fetch_refused: true,
            ..Flaws::default()
        },
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/account (403)") && w.contains("refuse anything carrying")),
        "{:?}",
        unassessed(&o)
    );
    assert!(!sent.iter().any(|id| id == "embed-0"), "{sent:?}");
}

#[test]
fn another_page_served_there_is_not_credited_and_not_a_finding() {
    let (o, _) = run(
        Flaws {
            embed_placeholder: true,
            ..Flaws::default()
        },
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/account (200)") && w.contains("not the user's own")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn a_server_error_there_is_not_a_refusal() {
    let (o, _) = run(
        Flaws {
            embed_crashes: true,
            ..Flaws::default()
        },
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/account (500)") && w.contains("server error")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn a_page_served_to_a_stranger_is_not_asked() {
    let (o, sent) = run(
        Flaws {
            private_open: true,
            ..Flaws::default()
        },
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
    assert!(!sent.iter().any(|id| id.starts_with("embed-")), "{sent:?}");
}
