//! What is done around every check of the signed-in suite (`guard.rs`), and what its one list promises (`suite.rs`):
//! the architecture assessment of 8 October 2026, item 8, and backlog 0868. Until 29 December 2026 the first test here
//! read the source as text, to see that each call was wrapped by hand.

use super::guard::{ByHeader, Counted, Said, Silence, may_say_nothing, speaks};
use super::suite::{CHECKS, Run};
use super::*;
use std::path::Path;

#[test]
fn each_check_has_a_name_of_its_own_and_says_what_it_speaks_to() {
    let known = sv_frameworks::Frameworks::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/frameworks"),
    )
    .expect("the standards load");
    let mut names = std::collections::BTreeSet::new();
    for check in CHECKS {
        assert!(names.insert(check.name), "`{}` is listed twice", check.name);
        // One that may not fall silent has to say about what.
        assert!(
            check.silence == Silence::IsAnAnswer || !check.speaks_to.is_empty(),
            "`{}` speaks to nothing",
            check.name
        );
        for id in check.speaks_to {
            assert!(
                known.get(id).is_some(),
                "`{}` speaks to {id}, which is not a requirement",
                check.name
            );
        }
    }
    assert!(
        names.len() > 60,
        "the setup: the whole suite is in the list"
    );
}

#[test]
fn what_a_check_left_out_by_a_header_leaves_to_another_is_asked_there() {
    let mut any = false;
    for check in CHECKS {
        let ByHeader::LeftOutBut(others) = check.by_header else {
            continue;
        };
        any = true;
        for id in others {
            assert!(
                CHECKS
                    .iter()
                    .any(|c| matches!(c.by_header, ByHeader::Asked) && c.speaks_to.contains(id)),
                "`{}` leaves {id} to another check, and none asked on such a run speaks to it",
                check.name
            );
        }
    }
    assert!(any, "the setup: one check does");
}

/// An app that answers nothing, and a run of it with A signed in.
struct Nobody;

impl Http for Nobody {
    fn send(&mut self, _: &ProbeRequest) -> Option<ProbeResponse> {
        None
    }
}

fn ask(check: guard::Check, level: u8, by_header: bool) -> (Outcome, Option<Vec<&'static str>>) {
    let account = |user: &str| Account {
        user: user.to_owned(),
        password: "p".to_owned(),
    };
    let accounts = Accounts {
        a: account("a"),
        b: account("b"),
        admin: None,
        spare: String::new(),
        totp: None,
        admin_totp_secret: None,
        seed_values: BTreeMap::new(),
    };
    let policy = sv_manifest::PolicySection::default();
    let mut run = Run {
        users: std::borrow::Cow::Owned(UsersSection::default()),
        accounts: &accounts,
        terms: Terms {
            policy: &policy,
            slow: false,
            level,
            public_keys: &[],
        },
        oauth_client: None,
        a: SignedIn {
            session: Session::default(),
            set_at_login: Vec::new(),
            before_login: Vec::new(),
            landed: String::new(),
            answer: String::new(),
            limited: false,
        },
        confirm_path: None,
        signed_in_works: false,
        served_anonymously: Vec::new(),
        left_out: by_header.then(Vec::new),
        sat_unused: false,
        owned_read: None,
        carried: None,
        admins_pages: Vec::new(),
    };
    let mut out = Outcome::default();
    let mut nobody = Nobody;
    let mut http = Counted {
        inner: &mut nobody,
        asked: 0,
    };
    check.ask(&mut http, &mut run, &mut out);
    (out, run.left_out)
}

/// Asks the app once, and says nothing.
fn asks_and_is_silent(http: &mut Counted<'_>, _: &mut Run<'_>, _: &mut Outcome) {
    http.send(&get("x", "/", &Session::default()));
}

#[test]
#[should_panic(expected = "`silent` asked the app 1 time(s) and returned without naming any of")]
fn a_check_in_the_list_is_held_to_saying_what_it_found() {
    ask(
        speaks("silent", &["V6.4.1"], ByHeader::Asked, asks_and_is_silent),
        2,
        false,
    );
}

#[test]
fn a_check_whose_silence_is_an_answer_is_timed_and_not_held() {
    let check = may_say_nothing("quiet", &[], ByHeader::Asked, asks_and_is_silent);
    let (out, _) = ask(check, 2, false);
    assert!(out.not_assessed.is_empty(), "{:?}", out.not_assessed);
    let named: Vec<&str> = out.timings.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(named, ["the check `quiet`"]);
}

#[test]
fn a_check_for_level_3_is_asked_at_level_3_alone() {
    let check = may_say_nothing("third", &[], ByHeader::Asked, asks_and_is_silent).at_level_3();
    assert!(ask(check, 2, false).0.timings.is_empty());
    assert_eq!(ask(check, 3, false).0.timings.len(), 1);
}

#[test]
fn a_check_left_out_by_a_proxys_header_is_not_asked_and_says_what_was_not() {
    const IDS: &[&str] = &["V4.4.2", "V4.4.3"];
    let with = |by_header| may_say_nothing("one", IDS, by_header, asks_and_is_silent);
    for (by_header, asked, left) in [
        (ByHeader::Asked, 1, &[][..]),
        (ByHeader::LeftOut, 0, IDS),
        (ByHeader::LeftOutBut(&["V4.4.2"]), 0, &["V4.4.3"]),
    ] {
        let (out, left_out) = ask(with(by_header), 2, true);
        assert_eq!(out.timings.len(), asked, "{by_header:?}");
        assert_eq!(left_out.as_deref(), Some(left), "{by_header:?}");
        // Every other run asks it.
        let (out, left_out) = ask(with(by_header), 2, false);
        assert_eq!((out.timings.len(), left_out), (1, None), "{by_header:?}");
    }
    // One this run does not ask in any case is not named as left out.
    let (_, left_out) = ask(with(ByHeader::LeftOut).at_level_3(), 2, true);
    assert_eq!(left_out, Some(Vec::new()));
}

#[test]
fn a_check_that_names_what_it_asked_about_is_left_as_it_is() {
    let mut out = Outcome::default();
    let said = Said::mark(&out, 3);
    out.not_assessed
        .push(("V6.4.1".to_owned(), "a reason".to_owned()));
    said.held(&mut out, "a check", &["V6.4.1"], 5);
    assert_eq!(out.not_assessed.len(), 1);
}

#[test]
fn a_check_that_asked_nothing_may_say_nothing() {
    let mut out = Outcome::default();
    let said = Said::mark(&out, 3);
    said.held(&mut out, "a check", &["V6.4.1"], 3);
    assert!(out.not_assessed.is_empty());
}

#[test]
#[should_panic(expected = "asked the app 2 time(s) and returned without naming any of")]
fn a_check_that_asked_and_said_nothing_stops_a_test_build() {
    let mut out = Outcome::default();
    let said = Said::mark(&out, 3);
    // Something about another requirement is not an answer about this one.
    out.not_assessed
        .push(("V7.4.2".to_owned(), "another check's".to_owned()));
    said.held(&mut out, "a check", &["V6.4.1"], 5);
}

#[test]
fn the_connection_counts_what_is_asked_of_the_app_and_nothing_else() {
    let mut inner = Nobody;
    let mut counted = Counted {
        inner: &mut inner,
        asked: 0,
    };
    let request = get("x", "/", &Session::default());
    counted.send(&request);
    counted.send_together(&[request.clone(), request.clone()]);
    counted.mail("a@example.test", 1);
    counted.provider(&request);
    counted.model(&request);
    counted.now();
    assert_eq!(counted.asked, 3);
}
