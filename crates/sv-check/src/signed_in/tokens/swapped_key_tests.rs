//! The app's own token signed with its public key as if that were a password (V9.1.2, ADR-178).

use super::super::fake_app::*;
use super::*;

const PUBLIC: &str = "-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----";

/// A run against an app whose tokens are signed with a private key, with `keys` in its files, the first the one it checks
/// with as it holds it: what the check found, and its step.
fn signed_by_a_key_pair(
    flaws: Flaws,
    keys: &[&str],
    in_files: &[&str],
) -> (Vec<Finding>, Vec<String>) {
    let mut app = FakeApp::new(flaws);
    app.jwt_lifetime = Some(3600);
    app.public_keys = keys.iter().map(|k| (*k).to_owned()).collect();
    let in_files: Vec<String> = in_files.iter().map(|k| (*k).to_owned()).collect();
    let acc = accounts();
    for account in [&acc.a, &acc.b] {
        app.users
            .insert(account.user.clone(), (account.password.clone(), false));
    }
    let out = super::super::run_within(
        &mut app,
        &users(),
        &acc,
        true,
        Terms {
            policy: &Default::default(),
            slow: false,
            level: 2,
            public_keys: &in_files,
        },
        &std::cell::Cell::new(0),
        None,
    );
    // The setup: the real token opened the page alone, so a refusal of another says something.
    assert!(
        out.steps
            .iter()
            .any(|s| s.contains("own sign-in token alone") && s.ends_with("opened")),
        "{:?}",
        out.steps
    );
    let ours = APP_TOKEN_KEY_SWAPPED.rule_id;
    assert!(
        !out.verified.iter().any(|v| v.check_id == ours),
        "never credit"
    );
    let steps = out
        .steps
        .into_iter()
        .filter(|s| s.starts_with("signed the app's own"))
        .collect();
    (
        out.findings
            .into_iter()
            .filter(|f| f.rule_id == ours)
            .collect(),
        steps,
    )
}

fn swapped() -> Flaws {
    Flaws {
        jwt_key_swapped: true,
        ..Default::default()
    }
}

#[test]
fn an_app_that_takes_a_token_signed_with_its_public_key_is_found_whichever_way_it_holds_the_key() {
    let with_line = format!("{PUBLIC}\n");
    for held in [PUBLIC, &with_line] {
        let (found, _) = signed_by_a_key_pair(swapped(), &[held], &["another key", PUBLIC]);
        assert_eq!(found.len(), 1, "{found:?}");
        let said = &found[0].description;
        assert!(said.contains("(RS256)") && !said.contains("MIIB"), "{said}");
    }
}

#[test]
fn a_correct_app_is_not_accused() {
    let (found, steps) = signed_by_a_key_pair(Flaws::default(), &[PUBLIC], &[PUBLIC]);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        steps.len() == 1 && steps[0].ends_with("refused"),
        "{steps:?}"
    );
}

#[test]
fn an_app_that_checks_no_signature_is_told_of_that_and_not_of_this() {
    let flaws = Flaws {
        jwt_signature_ignored: true,
        ..Default::default()
    };
    let (found, steps) = signed_by_a_key_pair(flaws, &[PUBLIC], &[PUBLIC]);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        steps.len() == 1 && steps[0].contains("made-up password: opened"),
        "{steps:?}"
    );
}

#[test]
fn nothing_is_sent_without_a_key_pair_or_a_public_key_and_at_most_five_keys_are_tried() {
    assert!(signed_by_a_key_pair(swapped(), &[PUBLIC], &[]).1.is_empty());
    // A token signed with a password is not this check's.
    assert!(
        signed_by_a_key_pair(Flaws::default(), &[], &[PUBLIC])
            .1
            .is_empty()
    );
    let (found, _) = signed_by_a_key_pair(swapped(), &[PUBLIC], &["1", "2", "3", "4", "5", PUBLIC]);
    assert!(found.is_empty(), "the sixth key is not tried");
    let (found, _) = signed_by_a_key_pair(swapped(), &[PUBLIC], &["1", "2", "3", "4", PUBLIC]);
    assert_eq!(found.len(), 1, "the fifth is");
}
