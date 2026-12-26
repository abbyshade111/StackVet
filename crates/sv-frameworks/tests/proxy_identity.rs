//! An app that takes who is signed in from a trusted proxy's header keeps no passwords and no sign-in sessions of
//! its own: the requirements wholly about either stop applying, each by name, and nothing else does (backlog 0823,
//! ADR-171).

use std::collections::BTreeSet;
use std::path::PathBuf;
use sv_frameworks::Frameworks;
use sv_frameworks::applicability::{ApplicabilityConfig, Buckets, ConditionContext, bucket};
use sv_frameworks::{Condition, Source};

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// The requirements ADR-171 names, as the record lists them.
const ON_PASSWORDS: &[&str] = &[
    "V6.1.2", "V6.2.1", "V6.2.2", "V6.2.3", "V6.2.4", "V6.2.5", "V6.2.6", "V6.2.7", "V6.2.8",
    "V6.2.9", "V6.2.10", "V6.2.11", "V6.2.12", "V6.4.3", "V6.4.6",
];
const ON_SESSIONS: &[&str] = &[
    "V7.1.1", "V7.1.2", "V7.2.1", "V7.2.2", "V7.2.3", "V7.2.4", "V7.3.1", "V7.3.2", "V7.4.1",
    "V7.4.2", "V7.4.3", "V7.4.4", "V7.4.5", "V7.5.2",
];

fn loaded() -> (Frameworks, ApplicabilityConfig) {
    let config = ApplicabilityConfig::load_v2(
        &data_dir().join("knowledge"),
        &data_dir().join("applicability-v2.json"),
    )
    .unwrap();
    let f = Frameworks::load(&data_dir().join("frameworks")).unwrap();
    (f, config)
}

/// Every question the owner is asked answered yes, then the three about sign-in as given. `None` leaves one unsaid.
fn with(auth: Option<bool>, passwords: Option<bool>, sessions: Option<bool>) -> ConditionContext {
    let mut ctx = ConditionContext::default();
    for c in Condition::ALL
        .iter()
        .filter(|c| c.source() == Source::Claim)
    {
        ctx.set(*c, true);
    }
    let mut unsaid = ConditionContext::default();
    for c in Condition::ALL
        .iter()
        .filter(|c| c.source() == Source::Claim)
    {
        let said = match c {
            Condition::Auth => auth,
            Condition::Passwords => passwords,
            Condition::Sessions => sessions,
            // An app cannot have sign-in and none.
            Condition::NoAuth => auth.map(|a| !a),
            _ => Some(true),
        };
        if let Some(said) = said {
            unsaid.set(*c, said);
        }
    }
    unsaid
}

fn applicable(b: &Buckets) -> BTreeSet<String> {
    b.applicable.iter().cloned().collect()
}

#[test]
fn with_a_proxy_s_header_exactly_the_named_requirements_stop_applying() {
    let (f, config) = loaded();
    let own = bucket(&f, &config, &with(Some(true), Some(true), Some(true)), 3);
    let proxy = bucket(&f, &config, &with(Some(true), Some(false), Some(false)), 3);
    // The setup: an app with its own sign-in is asked every one of them.
    for id in ON_PASSWORDS.iter().chain(ON_SESSIONS) {
        assert!(
            own.applicable.iter().any(|a| a == id),
            "{id} with its own sign-in"
        );
    }
    let gone: BTreeSet<String> = applicable(&own)
        .difference(&applicable(&proxy))
        .cloned()
        .collect();
    let named: BTreeSet<String> = ON_PASSWORDS
        .iter()
        .chain(ON_SESSIONS)
        .map(|id| (*id).to_owned())
        .collect();
    assert_eq!(gone, named, "what stops applying is what the record names");
    assert_eq!(
        applicable(&proxy).difference(&applicable(&own)).count(),
        0,
        "and nothing starts applying"
    );
    // Each goes to "does not apply", none to "not assessed", and what stays in V6, V7, and V8 stays.
    assert_eq!(proxy.not_assessed.len(), own.not_assessed.len());
    for id in [
        "V6.1.3", "V6.3.2", "V6.3.3", "V6.3.4", "V7.5.1", "V7.5.3", "V8.2.2", "V4.1.3",
    ] {
        assert!(
            proxy.applicable.iter().any(|a| a == id),
            "{id} still applies"
        );
    }
}

#[test]
fn each_one_says_a_proxy_signs_people_in_and_what_was_not_checked() {
    let (f, config) = loaded();
    let proxy = bucket(&f, &config, &with(Some(true), Some(false), Some(false)), 3);
    for (ids, condition, keeps) in [
        (
            ON_PASSWORDS,
            Condition::Passwords,
            "no passwords of its own",
        ),
        (
            ON_SESSIONS,
            Condition::Sessions,
            "no sign-in sessions of its own",
        ),
    ] {
        for id in ids {
            let na = proxy
                .not_applicable
                .iter()
                .find(|na| na.id == *id)
                .unwrap_or_else(|| panic!("{id} does not apply"));
            assert_eq!(na.condition, condition, "{id}");
            assert_eq!(na.source, Source::Claim, "{id}: on the owner's word");
            for words in [
                keeps,
                "a proxy in front of it signs people in",
                "`sv` did not check the proxy",
                "only the proxy being able to reach the app",
                "`sv` did not check that either",
            ] {
                assert!(
                    na.reason.contains(words),
                    "{id}: {words:?} in {}",
                    na.reason
                );
            }
        }
    }
}

#[test]
fn one_of_the_two_alone_moves_only_its_own() {
    let (f, config) = loaded();
    let own = bucket(&f, &config, &with(Some(true), Some(true), Some(true)), 3);
    for (passwords, sessions, moved) in [(false, true, ON_PASSWORDS), (true, false, ON_SESSIONS)] {
        let one = bucket(
            &f,
            &config,
            &with(Some(true), Some(passwords), Some(sessions)),
            3,
        );
        let gone: BTreeSet<String> = applicable(&own)
            .difference(&applicable(&one))
            .cloned()
            .collect();
        let named: BTreeSet<String> = moved.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(gone, named);
    }
}

#[test]
fn an_app_with_no_sign_in_is_told_that_and_not_about_a_proxy() {
    let (f, config) = loaded();
    let none = bucket(&f, &config, &with(Some(false), Some(false), Some(false)), 3);
    for id in ON_PASSWORDS.iter().chain(ON_SESSIONS) {
        let na = none
            .not_applicable
            .iter()
            .find(|na| na.id == *id)
            .unwrap_or_else(|| panic!("{id} does not apply"));
        assert_eq!(na.condition, Condition::Auth, "{id}");
        assert!(na.reason.contains("no sign-in"), "{id}: {}", na.reason);
        assert!(!na.reason.contains("proxy"), "{id}: {}", na.reason);
    }
}

#[test]
fn with_sign_in_unanswered_each_is_open_on_the_question_about_sign_in() {
    let (f, config) = loaded();
    let open = bucket(&f, &config, &with(None, None, None), 3);
    for id in ON_PASSWORDS.iter().chain(ON_SESSIONS) {
        let waits = open
            .not_assessed
            .iter()
            .find(|na| na.id == *id)
            .unwrap_or_else(|| panic!("{id} is not assessed"));
        assert_eq!(waits.blocked_on, vec![Condition::Auth], "{id}");
    }
    // Neither is a question anybody is asked by itself.
    let ctx = with(None, None, None);
    let unanswered = ctx.unanswered();
    assert!(unanswered.contains(&Condition::Auth));
    assert!(!unanswered.contains(&Condition::Passwords));
    assert!(!unanswered.contains(&Condition::Sessions));
}

#[test]
fn each_moved_requirement_keeps_the_class_it_had_under_sign_in() {
    // The rules file that came with v1 still gives each its class under `auth`; the newer file's rule for the same
    // requirement must give the same, or moving it would have changed how it can be shown.
    let (_, config) = loaded();
    let base = ApplicabilityConfig::load(&data_dir().join("knowledge")).unwrap();
    for id in ON_PASSWORDS.iter().chain(ON_SESSIONS) {
        assert_eq!(
            config.verification_class_for(id),
            base.verification_class_for(id),
            "{id}"
        );
        let rules = config.rules_for(id);
        assert_eq!(rules.len(), 1, "{id}");
        assert_eq!(rules[0].scope, *id, "{id}: a rule of its own");
    }
}

#[test]
fn the_answer_about_sign_in_still_counts_every_one_of_them_as_its_own() {
    // What a wrong answer about sign-in costs is counted from the rules, and these are still decided by it for
    // every app that names no proxy's header.
    use sv_frameworks::applicability::{requirement_ids_gated_on, requirements_gated_on};
    let (f, config) = loaded();
    let on_auth = requirement_ids_gated_on(&f, &config, Condition::Auth);
    for id in ON_PASSWORDS.iter().chain(ON_SESSIONS) {
        assert!(on_auth.iter().any(|a| a == id), "{id}");
    }
    assert_eq!(
        requirement_ids_gated_on(&f, &config, Condition::Passwords),
        {
            let mut ids: Vec<String> = ON_PASSWORDS.iter().map(|id| (*id).to_owned()).collect();
            ids.sort();
            ids
        }
    );
    assert_eq!(
        requirements_gated_on(&f, &config, Condition::Sessions, 3),
        ON_SESSIONS.len()
    );
}
