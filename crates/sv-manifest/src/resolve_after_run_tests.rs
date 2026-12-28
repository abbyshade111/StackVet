//! Which requirements apply, decided again with what a run showed the app to do (backlog 0963; ADR-015, Later, 27
//! December 2026). A run's "yes" is read as the code's is: it adds requirements and takes none away, it is never
//! written down as the code's, and it bears no answer out.

use super::*;

fn manifest(text: &str) -> Manifest {
    Manifest::parse(text, Path::new("stackvet.toml")).expect("the setup: a manifest that parses")
}

const BY_PROXY: &str = "manifest-version = 1\n[app]\nname = \"Header app\"\n\n[capabilities]\nauth = true\n\
    uploads = false\npayments = true\n\n[stack.auth]\nvia = \"proxy-header\"\nheader = \"Tailscale-User-Login\"\n";

fn claim(resolved: &[ResolvedClaim], condition: Condition) -> &ResolvedClaim {
    resolved
        .iter()
        .find(|r| r.condition == condition)
        .unwrap_or_else(|| panic!("{condition:?} is resolved: {resolved:#?}"))
}

#[test]
fn with_nothing_shown_it_is_the_first_decision() {
    let m = manifest(BY_PROXY);
    let code = |c: Condition| match c {
        Condition::Uploads => Some(true),
        Condition::Email => Some(false),
        _ => None,
    };
    let (first_ctx, first) = resolve(&m, &code);
    let (ctx, again) = resolve_after_run(&m, &code, &|_| false);
    assert_eq!(format!("{again:?}"), format!("{first:?}"));
    for condition in Condition::ALL.iter().copied() {
        assert_eq!(
            ctx.get(condition),
            first_ctx.get(condition),
            "{condition:?}"
        );
    }
    assert!(first.iter().all(|r| !r.shown_by_run));
    // The setup the rest stands on: the two lines about a proxy take the session requirements away.
    assert_eq!(first_ctx.get(Condition::Sessions), Some(false));
    assert_eq!(
        claim(&first, Condition::Sessions).state,
        ClaimState::Unverifiable
    );
}

#[test]
fn a_no_the_run_shows_wrong_is_contradicted_and_said_to_be_the_run_s() {
    let m = manifest(BY_PROXY);
    let (ctx, resolved) = resolve_after_run(&m, &|_| None, &|c| c == Condition::Sessions);
    let sessions = claim(&resolved, Condition::Sessions);
    assert_eq!(sessions.claimed, Some(false));
    assert_eq!(sessions.effective, Some(true));
    assert_eq!(sessions.state, ClaimState::Contradicted);
    assert!(sessions.shown_by_run);
    // Never written down as the code's: the code showed nothing.
    assert_eq!(sessions.found_in_code, None);
    assert_eq!(ctx.get(Condition::Sessions), Some(true));

    // Made to fool it: the run showed a session, which says nothing of passwords.
    let passwords = claim(&resolved, Condition::Passwords);
    assert_eq!(passwords.effective, Some(false));
    assert_eq!(passwords.state, ClaimState::Unverifiable);
    assert!(!passwords.shown_by_run);
    assert_eq!(ctx.get(Condition::Passwords), Some(false));

    // A "no" the code agreed with is contradicted too, and the code's own answer stays as it was.
    let (ctx, resolved) =
        resolve_after_run(&m, &|c| (c == Condition::Uploads).then_some(false), &|c| {
            c == Condition::Uploads
        });
    let uploads = claim(&resolved, Condition::Uploads);
    assert_eq!(uploads.found_in_code, Some(false));
    assert_eq!(uploads.state, ClaimState::Contradicted);
    assert_eq!(ctx.get(Condition::Uploads), Some(true));
}

#[test]
fn a_silence_the_run_answers_is_a_yes() {
    // Nobody said whether the app sends email, and a scan that found nothing does not break that silence.
    let m = manifest(BY_PROXY);
    let (first_ctx, first) = resolve(&m, &|_| None);
    assert_eq!(first_ctx.get(Condition::Email), None, "the setup");
    assert_eq!(
        claim(&first, Condition::Email).state,
        ClaimState::Unanswered
    );
    let (ctx, resolved) = resolve_after_run(&m, &|_| None, &|c| c == Condition::Email);
    assert_eq!(ctx.get(Condition::Email), Some(true));
    let email = claim(&resolved, Condition::Email);
    assert_eq!(email.state, ClaimState::Contradicted);
    assert_eq!(email.claimed, None);
    assert!(email.shown_by_run);
}

#[test]
fn a_run_that_agrees_with_a_yes_bears_nothing_out() {
    // stackvet.toml says the app takes payments, and nothing in the code shows it: taken on its word, and no more
    // after a run that saw it.
    let m = manifest(BY_PROXY);
    for code in [None, Some(false), Some(true)] {
        let found = |c: Condition| if c == Condition::Payments { code } else { None };
        let (_, first) = resolve(&m, &found);
        let (ctx, again) = resolve_after_run(&m, &found, &|c| c == Condition::Payments);
        let (before, after) = (
            claim(&first, Condition::Payments),
            claim(&again, Condition::Payments),
        );
        assert_eq!(after.state, before.state, "{code:?}");
        assert_eq!(after.found_in_code, code);
        assert_eq!(ctx.get(Condition::Payments), Some(true));
    }
}

#[test]
fn an_answer_only_the_code_gives_is_a_yes_once_the_run_shows_it() {
    // `saml` is nobody's to answer: the code does.
    let m = manifest(BY_PROXY);
    assert!(
        resolve(&m, &|_| None)
            .1
            .iter()
            .all(|r| r.condition != Condition::Saml),
        "the setup: no line of stackvet.toml answers it"
    );
    for (code, state) in [
        (None, ClaimState::Contradicted),
        (Some(false), ClaimState::Contradicted),
        (Some(true), ClaimState::Confirmed),
    ] {
        let (ctx, resolved) = resolve_after_run(
            &m,
            &|c| if c == Condition::Saml { code } else { None },
            &|c| c == Condition::Saml,
        );
        assert_eq!(ctx.get(Condition::Saml), Some(true), "{code:?}");
        let saml = claim(&resolved, Condition::Saml);
        assert_eq!(saml.state, state, "{code:?}");
        assert_eq!(saml.found_in_code, code);
        assert!(saml.shown_by_run);
    }
    // And with nothing shown, the code's "no" is a no, as it was.
    let (ctx, _) = resolve_after_run(&m, &|c| (c == Condition::Saml).then_some(false), &|_| false);
    assert_eq!(ctx.get(Condition::Saml), Some(false));
}

#[test]
fn an_app_that_names_no_proxy_keeps_sessions_by_its_answer_about_sign_in_or_by_the_run() {
    let no_sign_in = manifest(
        "manifest-version = 1\n[app]\nname = \"Open app\"\n\n[capabilities]\nauth = false\n",
    );
    let (ctx, _) = resolve_after_run(&no_sign_in, &|_| None, &|_| false);
    assert_eq!(ctx.get(Condition::Sessions), Some(false), "the setup");
    let (ctx, _) = resolve_after_run(&no_sign_in, &|_| None, &|c| c == Condition::Sessions);
    assert_eq!(ctx.get(Condition::Sessions), Some(true));
    assert_eq!(ctx.get(Condition::Passwords), Some(false));
}
