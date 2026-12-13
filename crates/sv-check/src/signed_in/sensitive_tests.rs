//! V7.5.3, a highly sensitive action asks for the password again (ADR-163): asked only at level 3, credited in part
//! when each action named is refused with a wrong password and taken with the right one, a Medium finding when one is
//! taken with a wrong password or with none asked for, and not assessed, with why, when an action is not shown working,
//! a request crashes, its page cannot be read, or nothing is named.

use super::super::fake_app::*;
use super::super::tests::with_signup;
use super::*;

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == SENSITIVE_WITHOUT_SIGN_IN.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&Finding> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == SENSITIVE_WITHOUT_SIGN_IN.rule_id)
        .collect()
}

fn unassessed(o: &Outcome) -> String {
    o.not_assessed
        .iter()
        .filter(|(r, _)| r.contains(REQUIREMENT))
        .map(|(_, why)| why.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The run, the ids of the requests it sent, and the app afterwards.
fn run_with(flaws: Flaws, users: &UsersSection, level: u8) -> (Outcome, Vec<String>, FakeApp) {
    let mut app = FakeApp::new(flaws);
    let o = run_app_at_level(&mut app, users, level);
    let sent = app.clock_log.iter().map(|(id, _)| id.clone()).collect();
    (o, sent, app)
}

fn run(flaws: Flaws, level: u8) -> (Outcome, Vec<String>, FakeApp) {
    run_with(flaws, &with_transfer(users()), level)
}

fn asked(sent: &[String]) -> Vec<&String> {
    sent.iter().filter(|id| id.contains("sensitive")).collect()
}

/// The notes the app's sensitive actions recorded, whoever for.
fn recorded(app: &FakeApp) -> String {
    app.transfer_notes().join(" ")
}

/// `users` with the transfer written without `{password}`, as an AI tool might for an app that asks for none.
fn with_bare_transfer(mut users: UsersSection) -> UsersSection {
    users.sensitive = vec![sensitive_action(
        "/account/transfer",
        &[("note", "{marker}")],
        None,
    )];
    users
}

#[test]
fn below_level_3_nothing_is_asked_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let (o, sent, _) = run(
            Flaws {
                transfer_skips_password: true,
                ..Flaws::default()
            },
            level,
        );
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {}",
            unassessed(&o)
        );
        assert!(asked(&sent).is_empty(), "level {level}: {sent:?}");
    }
}

#[test]
fn at_level_3_an_action_refused_with_a_wrong_password_and_taken_with_the_right_is_credited_in_part()
{
    let (o, sent, app) = run(Flaws::default(), 3);
    // The setup: the right password's try took, and the wrong one's did not.
    let notes = recorded(&app);
    assert!(notes.contains("-0-right"), "{notes}");
    assert!(!notes.contains("-0-wrong"), "{notes}");
    assert!(found(&o).is_empty(), "{:?}", found(&o));
    assert!(
        credited_in_part(&o, SENSITIVE_WITHOUT_SIGN_IN.rule_id),
        "{}",
        unassessed(&o)
    );
    let scope = credits(&o).join(" ");
    assert!(scope.contains("POST /account/transfer"), "{scope}");
    assert!(scope.contains("a@example.test"), "{scope}");
    assert!(scope.contains("the owner's word"), "{scope}");
    let at = |id: &str| {
        sent.iter()
            .position(|s| s == id)
            .unwrap_or_else(|| panic!("{id} not sent: {sent:?}"))
    };
    assert!(at("sensitive-0-wrong-action") < at("sensitive-0-right-action"));
}

#[test]
fn an_action_taken_with_a_wrong_password_is_a_medium_finding_naming_it() {
    let (o, sent, _) = run(
        Flaws {
            transfer_skips_password: true,
            ..Flaws::default()
        },
        3,
    );
    let found = found(&o);
    assert_eq!(found.len(), 1, "{}", unassessed(&o));
    assert_eq!(found[0].severity, Severity::Medium);
    assert!(
        found[0]
            .description
            .contains("POST /account/transfer took with a wrong password"),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty());
    // Shown at fault, so the right password is not tried.
    assert!(
        !sent.iter().any(|id| id == "sensitive-0-right-action"),
        "{sent:?}"
    );
}

#[test]
fn a_password_asked_on_a_page_of_its_own_first_is_tried_through_confirm() {
    let (o, _, _) = run_with(Flaws::default(), &with_share(users()), 3);
    assert!(found(&o).is_empty(), "{:?}", found(&o));
    assert!(
        credited_in_part(&o, SENSITIVE_WITHOUT_SIGN_IN.rule_id),
        "{}",
        unassessed(&o)
    );
    for flaws in [
        Flaws {
            confirm_skips_password: true,
            ..Flaws::default()
        },
        Flaws {
            share_without_confirm: true,
            ..Flaws::default()
        },
    ] {
        let (o, _, _) = run_with(flaws, &with_share(users()), 3);
        assert_eq!(found(&o).len(), 1, "{}", unassessed(&o));
        assert!(credits(&o).is_empty());
    }
}

#[test]
fn an_entry_with_no_password_is_sent_once_and_taken_is_a_finding_and_refused_says_nothing() {
    let (o, sent, _) = run_with(
        Flaws {
            transfer_skips_password: true,
            ..Flaws::default()
        },
        &with_bare_transfer(users()),
        3,
    );
    let taken = found(&o);
    assert_eq!(taken.len(), 1, "{}", unassessed(&o));
    assert!(
        taken[0].description.contains("no password asked for again"),
        "{}",
        taken[0].description
    );
    assert!(
        taken[0].description.contains("a moment earlier"),
        "{}",
        taken[0].description
    );
    assert_eq!(
        sent.iter()
            .filter(|id| id.ends_with("-action"))
            .filter(|id| id.starts_with("sensitive"))
            .count(),
        1,
        "{sent:?}"
    );

    let (o, _, _) = run_with(Flaws::default(), &with_bare_transfer(users()), 3);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(why.contains("carries no `{password}`"), "{why}");
}

#[test]
fn an_action_that_never_takes_is_not_assessed_and_names_the_one_time_code_case() {
    let (o, _, _) = run(
        Flaws {
            transfer_does_nothing: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(why.contains("nor with the right one"), "{why}");
    assert!(why.contains("one-time code"), "{why}");
}

#[test]
fn a_server_error_from_the_action_is_not_a_refusal() {
    let (o, _, _) = run(
        Flaws {
            transfer_crashes: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(
        why.contains("with a wrong password, could not be judged: it was answered 500"),
        "{why}"
    );
}

#[test]
fn a_check_page_that_cannot_be_read_leaves_it_not_assessed() {
    let (o, _, _) = run(
        Flaws {
            transfers_page_crashes: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(
        why.contains("its `check` page, /account/transfers, answered 500"),
        "{why}"
    );
}

#[test]
fn an_app_that_signs_the_person_out_after_a_wrong_password_is_read_from_a_new_sign_in() {
    let (o, sent, _) = run(
        Flaws {
            wrong_password_signs_out: true,
            ..Flaws::default()
        },
        3,
    );
    assert!(
        sent.iter().any(|id| id == "sensitive-0-wrong-check-again"),
        "the setup: the page was read again: {sent:?}"
    );
    assert!(found(&o).is_empty(), "{:?}", found(&o));
    assert!(
        credited_in_part(&o, SENSITIVE_WITHOUT_SIGN_IN.rule_id),
        "{}",
        unassessed(&o)
    );
}

#[test]
fn with_a_sign_up_an_account_made_for_it_is_used_and_not_the_first_user() {
    let (o, _, app) = run_with(Flaws::default(), &with_transfer(with_signup()), 3);
    assert!(
        credited_in_part(&o, SENSITIVE_WITHOUT_SIGN_IN.rule_id),
        "{}",
        unassessed(&o)
    );
    let scope = credits(&o).join(" ");
    assert!(scope.contains("sensitive.a@example.test"), "{scope}");
    assert!(
        app.transfer_owners()
            .iter()
            .all(|owner| owner == "sensitive.a@example.test"),
        "{:?}",
        app.transfer_owners()
    );
}

#[test]
fn without_an_entry_at_level_3_it_is_not_assessed_naming_it_and_nothing_is_asked() {
    let (o, sent, _) = run_with(Flaws::default(), &users(), 3);
    let why = unassessed(&o);
    assert!(why.contains("`[[stack.run.users.sensitive]]`"), "{why}");
    assert!(asked(&sent).is_empty(), "{sent:?}");
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn one_action_at_fault_beside_one_that_holds_is_a_finding_and_no_credit() {
    let mut users = with_transfer(users());
    users
        .sensitive
        .extend(with_share(super::super::fake_app::users()).sensitive);
    let (o, _, _) = run_with(
        Flaws {
            share_without_confirm: true,
            ..Flaws::default()
        },
        &users,
        3,
    );
    let found = found(&o);
    assert_eq!(found.len(), 1, "{}", unassessed(&o));
    assert!(
        found[0].description.contains("POST /account/share"),
        "{}",
        found[0].description
    );
    assert!(
        !found[0].description.contains("POST /account/transfer "),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty());
}

#[test]
fn a_try_whose_sign_in_is_not_shown_working_is_not_judged() {
    let (o, sent, app) = run(
        Flaws {
            transfer_skips_password: true,
            sensitive_sign_in_crashes: true,
            ..Flaws::default()
        },
        3,
    );
    // The setup: the sign-in crashed before the app saw it (its page was fetched, the sign-in itself never reached the
    // app's log), the session was then asked to show it was signed in, and nothing was taken in the wrong-password try.
    assert!(
        sent.iter().any(|id| id == "login-page-sensitive-0-wrong"),
        "{sent:?}"
    );
    assert!(
        !sent.iter().any(|id| id == "login-sensitive-0-wrong"),
        "{sent:?}"
    );
    assert!(
        sent.iter().any(|id| id == "sensitive-0-wrong-signed-in"),
        "{sent:?}"
    );
    assert!(!recorded(&app).contains("-0-wrong"), "{}", recorded(&app));
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(why.contains("the session was not shown signed in"), "{why}");
    assert!(
        !sent.iter().any(|id| id == "sensitive-0-wrong-action"),
        "{sent:?}"
    );
}

#[test]
fn one_action_that_holds_beside_one_not_judged_is_not_credited() {
    let mut users = with_transfer(users());
    users.sensitive.push(sensitive_action(
        "/account/nowhere",
        &[("password", "{password}"), ("note", "{marker}")],
        None,
    ));
    let (o, _, app) = run_with(Flaws::default(), &users, 3);
    // The setup: the transfer held (refused with the wrong password, taken with the right one).
    let notes = recorded(&app);
    assert!(
        notes.contains("-0-right") && !notes.contains("-0-wrong"),
        "{notes}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(why.contains("POST /account/nowhere did not show"), "{why}");
}

#[test]
fn a_password_page_that_crashes_is_not_judged_even_though_it_let_the_right_password_through() {
    // The page crashes every time, yet still lets the right password through: without the bar on its answer, the
    // share would be refused with the wrong password and taken with the right one, and credited.
    let (o, sent, _) = run_with(
        Flaws {
            confirm_crashes: true,
            ..Flaws::default()
        },
        &with_share(users()),
        3,
    );
    // The setup: the password page was asked, and the probe stopped there.
    assert!(
        sent.iter().any(|id| id == "sensitive-0-wrong-confirm"),
        "{sent:?}"
    );
    assert!(
        !sent.iter().any(|id| id == "sensitive-0-wrong-action"),
        "{sent:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    let why = unassessed(&o);
    assert!(
        why.contains("its `confirm` request, at /account/confirm-password, was answered 500"),
        "{why}"
    );
}
