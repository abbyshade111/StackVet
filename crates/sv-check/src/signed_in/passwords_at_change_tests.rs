//! The rules for a new password, asked where a password is changed (backlog 1055).

use super::fake_app::*;
use super::tests::{run_signing_up, with_signup};
use super::*;

/// The pretend app, and the id of every request sent to it.
struct Noting(FakeApp, std::collections::BTreeSet<String>);

impl Http for Noting {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.1.insert(r.id.clone());
        self.0.send(r)
    }
    fn send_together(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        self.0.send_together(rs)
    }
    fn mail(&mut self, to: &str, at_least: usize) -> Option<Vec<String>> {
        self.0.mail(to, at_least)
    }
    fn now(&mut self) -> u64 {
        self.0.now()
    }
    fn wait(&mut self, seconds: u64) {
        self.0.wait(seconds);
    }
}

/// `run_signing_up`, and the id of every request sent.
fn run_noting(flaws: Flaws) -> (Outcome, std::collections::BTreeSet<String>) {
    let mut app = Noting(FakeApp::new(flaws), Default::default());
    let mut acc = accounts();
    acc.admin = None;
    acc.totp = None;
    let o = run(&mut app, &with_signup(), &acc, false, &Default::default());
    (o, app.1)
}

const SHORT: &str = SHORT_PASSWORD.rule_id;
const COMMON_ONE: &str = COMMON_PASSWORD.rule_id;

/// What the report's line for `rule` says was looked at.
fn scope<'a>(o: &'a Outcome, rule: &str) -> &'a str {
    let mut credits = o.verified.iter().filter(|v| v.check_id == rule);
    let credit = credits
        .next()
        .unwrap_or_else(|| panic!("{rule} is not credited: {:#?}", o.steps));
    assert!(credits.next().is_none(), "{rule} is credited twice");
    assert!(credit.in_part, "{rule}");
    &credit.scope
}

fn found<'a>(o: &'a Outcome, rule: &str) -> &'a Finding {
    let mut all = o.findings.iter().filter(|f| f.rule_id == rule);
    let one = all
        .next()
        .unwrap_or_else(|| panic!("{rule} is not found: {:#?}", o.steps));
    assert!(all.next().is_none(), "{rule} is found twice");
    assert!(
        !verified_ids(o).contains(&rule),
        "{rule} both found and credited"
    );
    one
}

const AT_CHANGE: &str = "when a password is changed";

#[test]
fn an_app_that_refuses_them_in_both_places_is_credited_for_both() {
    let o = run_signing_up(Flaws::default());
    assert!(o.findings.is_empty(), "{:#?}", o.findings);
    for rule in [SHORT, COMMON_ONE] {
        let said = scope(&o, rule);
        assert!(
            said.contains("at sign-up") && said.contains(AT_CHANGE),
            "{said}"
        );
    }
    for word in [COMMON, COMMON_MORE[0], COMMON_MORE[1]] {
        assert_eq!(scope(&o, COMMON_ONE).matches(word).count(), 2, "{word}");
    }
}

#[test]
fn a_change_that_takes_what_sign_up_refuses_is_found() {
    for (flaws, short, common) in [
        (
            Flaws {
                change_takes_short: true,
                ..Default::default()
            },
            true,
            false,
        ),
        (
            Flaws {
                change_takes_common: true,
                ..Default::default()
            },
            false,
            true,
        ),
        (
            Flaws {
                change_takes_short: true,
                change_takes_common: true,
                ..Default::default()
            },
            true,
            true,
        ),
    ] {
        let (o, sent) = run_noting(flaws);
        for (rule, taken, word) in [(SHORT, short, "7-character"), (COMMON_ONE, common, COMMON)] {
            if taken {
                let f = found(&o, rule);
                assert!(f.title.ends_with(AT_CHANGE), "{}", f.title);
                assert!(f.description.contains(word), "{}", f.description);
                // Each answer it names is one the app gave.
                for id in &f.evidence {
                    assert!(sent.contains(id), "{id}");
                }
            } else {
                assert!(scope(&o, rule).contains(AT_CHANGE));
            }
        }
        assert_eq!(
            o.findings.len(),
            usize::from(short) + usize::from(common),
            "{:#?}",
            o.findings
        );
    }
}

/// One finding says both places, since one list is missing.
#[test]
fn an_app_that_takes_them_in_both_places_has_one_finding_for_each_rule() {
    let o = run_signing_up(Flaws {
        short_password_ok: true,
        common_password_ok: true,
        ..Default::default()
    });
    for rule in [SHORT, COMMON_ONE] {
        let said = &found(&o, rule).description;
        assert!(
            said.contains("sign up with") && said.contains("change its password to"),
            "{said}"
        );
    }
}

/// Fixed where a password is changed and not at sign-up, it is still a fault.
#[test]
fn a_refusal_at_the_change_does_not_hide_what_sign_up_took() {
    let mut o = Outcome::default();
    o.findings.push(finding(
        &SHORT_PASSWORD,
        "at sign-up",
        Severity::Medium,
        String::new(),
    ));
    passwords_at_change::refused(&SHORT_PASSWORD, "at the change".to_owned(), &mut o);
    assert!(o.verified.is_empty() && o.findings.len() == 1);
}

/// Made to fool it: every weak password is refused, and so is every other, since the app takes one change and no more.
#[test]
fn an_app_that_takes_one_change_only_is_not_credited_for_refusing_the_rest() {
    let o = run_signing_up(Flaws {
        change_only_once: true,
        change_takes_short: true,
        change_takes_common: true,
        ..Default::default()
    });
    assert!(o.findings.is_empty(), "{:#?}", o.findings);
    for rule in [SHORT, COMMON_ONE] {
        let said = scope(&o, rule);
        assert!(
            said.contains("at sign-up") && !said.contains(AT_CHANGE),
            "{said}"
        );
    }
    let why = |o: &Outcome, ids: &str| {
        let mut all = o.not_assessed.iter().filter(|(i, _)| i == ids);
        all.next().map(|(_, why)| why.clone()).unwrap_or_default()
    };
    let said = why(&o, "V6.2.1, V6.2.4");
    assert!(said.contains("took no other"), "{said:?}");
    // The change itself was still shown to work.
    assert!(verified_ids(&o).contains(&CHANGE_PASSWORD.rule_id));
}

/// Another rule refuses the common ones' random look-alike: only the short one's refusal can be told.
#[test]
fn a_rule_that_refuses_the_random_one_too_says_nothing_of_the_common_ones() {
    let o = run_signing_up(Flaws {
        long_minimum: true,
        ..Default::default()
    });
    assert!(scope(&o, SHORT).contains("32-character one was accepted"));
    assert!(!verified_ids(&o).contains(&COMMON_ONE));
    assert!(
        o.not_assessed
            .iter()
            .any(|(ids, why)| ids == "V6.2.4" && why.contains(AT_CHANGE)),
        "{:#?}",
        o.not_assessed
    );
}

/// With no sign-up, the change is the only place a new password can be tried.
#[test]
fn without_a_sign_up_the_change_answers_alone() {
    let o = run_against(Flaws::default(), &users());
    for rule in [SHORT, COMMON_ONE] {
        let said = scope(&o, rule);
        assert!(
            said.contains(AT_CHANGE) && !said.contains("sign-up"),
            "{said}"
        );
    }
    let o = run_against(
        Flaws {
            change_takes_common: true,
            ..Default::default()
        },
        &users(),
    );
    assert!(found(&o, COMMON_ONE).description.contains(COMMON));
}

/// Where it is not known which password an account has, none is tried on it.
#[test]
fn a_change_that_did_not_go_as_it_should_is_followed_by_no_other() {
    for flaws in [
        Flaws {
            change_keeps_old: true,
            ..Default::default()
        },
        Flaws {
            change_without_current: true,
            ..Default::default()
        },
        Flaws {
            change_does_nothing: true,
            ..Default::default()
        },
    ] {
        let (o, sent) = run_noting(flaws);
        let asked = sent.iter().any(|id| id.starts_with("change-password-to-"));
        assert!(!asked, "{:#?}", o.steps);
    }
    // The setup: a correct app is asked.
    let (_, sent) = run_noting(Flaws::default());
    assert!(sent.contains("change-password-to-short"));
}
