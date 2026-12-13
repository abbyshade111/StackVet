//! V8.3.2, a role taken away while a session is open (ADR-163): asked only at level 3, credited in part when the
//! session that held the role is refused at once, a Medium finding when it is still served the admin's page, and not
//! assessed, with why, when the grant or the revoke is not shown taking, a request crashes, or an entry is missing.

use super::super::fake_app::*;
use super::*;

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == ROLE_KEPT_AFTER_REVOKE.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&Finding> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == ROLE_KEPT_AFTER_REVOKE.rule_id)
        .collect()
}

fn unassessed(o: &Outcome) -> Vec<&str> {
    o.not_assessed
        .iter()
        .filter(|(r, _)| r.contains(REQUIREMENT))
        .map(|(_, why)| why.as_str())
        .collect()
}

/// The run, the ids of the requests it sent, and the app afterwards.
fn run_with(flaws: Flaws, users: &UsersSection, level: u8) -> (Outcome, Vec<String>, FakeApp) {
    let mut app = FakeApp::new(flaws);
    let o = run_app_at_level(&mut app, users, level);
    let sent = app.clock_log.iter().map(|(id, _)| id.clone()).collect();
    (o, sent, app)
}

fn run(flaws: Flaws, level: u8) -> (Outcome, Vec<String>, FakeApp) {
    run_with(flaws, &with_roles(users()), level)
}

fn asked(sent: &[String]) -> Vec<&String> {
    sent.iter().filter(|id| id.contains("revoke-")).collect()
}

/// The setup every judged case needs: the admin page was shown refused to an ordinary user and opened by the admin.
fn admin_page_shown(o: &Outcome) {
    assert!(
        o.verified.iter().any(|v| v.check_id == ADMIN_PAGE.rule_id),
        "{:?}",
        o.not_assessed
    );
}

/// Whether the second test user is an admin in the app afterwards.
fn b_is_admin(app: &FakeApp) -> bool {
    app.users
        .get(&accounts().b.user)
        .is_some_and(|(_, admin)| *admin)
}

#[test]
fn below_level_3_nothing_is_asked_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let (o, sent, _) = run(
            Flaws {
                role_kept_in_session: true,
                ..Flaws::default()
            },
            level,
        );
        admin_page_shown(&o);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            unassessed(&o)
        );
        assert!(asked(&sent).is_empty(), "level {level}: {sent:?}");
    }
}

#[test]
fn at_level_3_a_role_gone_from_the_open_session_at_once_is_credited_in_part() {
    let (o, sent, app) = run(Flaws::default(), 3);
    admin_page_shown(&o);
    assert!(found(&o).is_empty(), "{:?}", found(&o));
    assert!(
        credited_in_part(&o, ROLE_KEPT_AFTER_REVOKE.rule_id),
        "{:?}",
        unassessed(&o)
    );
    let scope = credits(&o).join(" ");
    assert!(scope.contains("/admin"), "{scope}");
    assert!(
        scope.contains("other values the app decides access by were not tried"),
        "{scope}"
    );
    // Each step was sent, in order, and the second test user is left as it began.
    let order: Vec<&str> = [
        "revoke-grant",
        "revoke-held-before",
        "revoke-take",
        "revoke-held-after",
        "revoke-fresh-after",
    ]
    .into_iter()
    .collect();
    let at = |id: &str| {
        sent.iter()
            .position(|s| s == id)
            .unwrap_or_else(|| panic!("{id} not sent: {sent:?}"))
    };
    assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])), "{sent:?}");
    assert!(!b_is_admin(&app));
}

#[test]
fn a_session_that_keeps_the_role_after_it_is_taken_away_is_a_medium_finding() {
    let (o, _, app) = run(
        Flaws {
            role_kept_in_session: true,
            ..Flaws::default()
        },
        3,
    );
    admin_page_shown(&o);
    // The setup: the role was really taken away, so it is the session that kept it.
    assert!(!b_is_admin(&app));
    let found = found(&o);
    assert_eq!(found.len(), 1, "{:?}", unassessed(&o));
    assert_eq!(found[0].severity, Severity::Medium);
    assert!(
        found[0].description.contains("/admin"),
        "{}",
        found[0].description
    );
    assert!(
        found[0].description.contains("self-contained token"),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty());
}

#[test]
fn taking_the_role_away_by_ending_the_users_sessions_is_credited_in_part() {
    let (o, _, _) = run(
        Flaws {
            revoke_ends_sessions: true,
            role_kept_in_session: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(found(&o).is_empty(), "{:?}", found(&o));
    assert!(
        credited_in_part(&o, ROLE_KEPT_AFTER_REVOKE.rule_id),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn a_grant_that_does_not_take_is_not_assessed_and_not_judged() {
    let (o, sent, _) = run(
        Flaws {
            grant_does_nothing: true,
            ..Flaws::default()
        },
        3,
    );
    admin_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o).join(" ");
    assert!(why.contains("the grant was not shown taking"), "{why}");
    assert!(!sent.iter().any(|id| id == "revoke-take"), "{sent:?}");
}

#[test]
fn a_revoke_that_does_not_take_is_not_assessed_even_when_the_open_session_keeps_the_role() {
    for kept in [false, true] {
        let (o, _, app) = run(
            Flaws {
                revoke_does_nothing: true,
                role_kept_in_session: kept,
                ..Flaws::default()
            },
            3,
        );
        admin_page_shown(&o);
        assert!(b_is_admin(&app), "the setup: the revoke took nothing away");
        assert!(
            credits(&o).is_empty() && found(&o).is_empty(),
            "kept {kept}"
        );
        let why = unassessed(&o).join(" ");
        assert!(
            why.contains("not shown taken away at all"),
            "kept {kept}: {why}"
        );
        assert!(
            why.contains("still opened the admin's page"),
            "kept {kept}: {why}"
        );
    }
}

#[test]
fn a_revoke_answered_with_a_server_error_is_not_assessed() {
    let (o, sent, _) = run(
        Flaws {
            revoke_crashes: true,
            role_kept_in_session: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o).join(" ");
    assert!(why.contains("was answered 500"), "{why}");
    assert!(why.contains("may still be an admin"), "{why}");
    assert!(!sent.iter().any(|id| id == "revoke-held-after"), "{sent:?}");
}

#[test]
fn without_the_entries_at_level_3_it_is_not_assessed_naming_them_and_nothing_is_asked() {
    let (o, sent, _) = run_with(Flaws::default(), &users(), 3);
    admin_page_shown(&o);
    let why = unassessed(&o).join(" ");
    assert!(why.contains("`grant-admin` and `revoke-admin`"), "{why}");
    assert!(asked(&sent).is_empty(), "{sent:?}");
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn one_entry_without_the_other_is_not_assessed_naming_the_missing_one() {
    let mut only_grant = with_roles(users());
    only_grant.revoke_admin = None;
    let (o, sent, _) = run_with(Flaws::default(), &only_grant, 3);
    let why = unassessed(&o).join(" ");
    assert!(why.contains("without `revoke-admin`"), "{why}");
    assert!(asked(&sent).is_empty(), "{sent:?}");

    let mut only_revoke = with_roles(users());
    only_revoke.grant_admin = None;
    let (o, _, _) = run_with(Flaws::default(), &only_revoke, 3);
    let why = unassessed(&o).join(" ");
    assert!(why.contains("without `grant-admin`"), "{why}");
}

#[test]
fn without_an_admin_page_it_is_not_assessed_and_nothing_is_asked() {
    let mut no_page = with_roles(users());
    no_page.admin.clear();
    let (o, sent, _) = run_with(Flaws::default(), &no_page, 3);
    let why = unassessed(&o).join(" ");
    assert!(why.contains("lists no `admin` page"), "{why}");
    assert!(asked(&sent).is_empty(), "{sent:?}");
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn a_grant_answered_with_a_server_error_is_not_assessed_though_it_took() {
    let (o, sent, app) = run(
        Flaws {
            grant_crashes: true,
            role_kept_in_session: true,
            ..Flaws::default()
        },
        3,
    );
    // The setup: the grant took, and nothing went on to take it away.
    assert!(b_is_admin(&app));
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o).join(" ");
    assert!(
        why.contains("was answered 500, so no role was given"),
        "{why}"
    );
    assert!(
        !sent.iter().any(|id| id == "revoke-held-before"),
        "{sent:?}"
    );
}

#[test]
fn an_access_denied_page_served_with_200_is_not_a_refusal() {
    let (o, _, _) = run(
        Flaws {
            admin_denied_on_200: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o).join(" ");
    assert!(why.contains("not shown taken away at all"), "{why}");
    assert!(!why.contains("still opened the admin's page"), "{why}");
}
