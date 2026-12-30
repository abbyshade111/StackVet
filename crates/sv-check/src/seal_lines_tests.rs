//! Tests for lines of `seal.rs` that could be wrong without a test going red, found by the weekly run of changed lines
//! (ADR-170, backlog 0977). Each function named there has a test of its own here.

use super::*;
use crate::signed::{SigningKey, Trust, trust_here};

const FIELDS: &[&str] = &["finding-review", "ast.open-redirect", "app.py", "owner"];

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-seal-lines-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `seal` with the same bit turned over in the first two bytes of its MAC: wrong in two places by the same amount.
fn bent_twice(seal: &str) -> String {
    let (head, mac) = seal.rsplit_once(':').unwrap();
    let mut bytes = unhex(mac).unwrap();
    bytes[0] ^= 1;
    bytes[1] ^= 1;
    let bent = format!("{head}:{}", hex(&bytes));
    assert_ne!(bent, seal);
    bent
}

#[test]
fn a_report_seal_wrong_in_two_places_by_the_same_amount_does_not_hold() {
    let key = Key::random().unwrap();
    let seal = key.report_seal(FIELDS);
    assert_eq!(key.report_seal_holds(&seal, FIELDS), Ok(()));
    let why = key
        .report_seal_holds(&bent_twice(&seal), FIELDS)
        .unwrap_err();
    assert!(why.contains("does not match its files"), "{why}");
}

#[test]
fn a_review_seal_wrong_in_two_places_by_the_same_amount_does_not_count() {
    let key = Key::random()
        .unwrap()
        .for_app(&App::named_for_tests("bookings"));
    let seal = key.seal(FIELDS);
    let here = Checker::key(key);
    assert_eq!(here.recorded(Some(&seal), FIELDS), Ok(Sealed::Here));
    assert_eq!(
        here.recorded(Some(&bent_twice(&seal)), FIELDS),
        Err(Unrecorded::Mismatch)
    );
}

/// The messages here never hold what was printed: were it the key, the failure would print it too.
#[test]
fn a_key_printed_for_debugging_shows_its_id_and_not_the_key() {
    let key = Key::random().unwrap();
    let said = format!("{key:?}");
    assert!(said == format!("Key({})", key.id()), "not the id alone");
    assert!(!said.contains(&hex(&key.bytes)), "it holds the key");
}

#[test]
fn an_apps_key_printed_for_debugging_shows_the_two_ids_and_not_the_key() {
    let app = App::named_for_tests("bookings");
    let key = Key::random().unwrap().for_app(&app);
    let said = format!("{key:?}");
    assert!(
        said == format!("AppKey({}, app {})", key.id(), app.id()),
        "not the two ids alone"
    );
    assert!(!said.contains(&hex(&key.key.bytes)), "it holds the key");
}

/// Only "nothing there" means there is no key: any other trouble is said, or a new key would be made over it.
#[cfg(unix)]
#[test]
fn a_key_that_cannot_be_looked_for_is_not_read_as_no_key() {
    let dir = scratch("not-a-folder");
    assert!(Key::load_from(&dir).unwrap().is_none());
    let file = dir.join("a-file");
    std::fs::write(&file, "x").unwrap();
    let why = Key::load_from(&file).unwrap_err();
    assert!(why.contains("could not be read"), "{why}");
}

/// The key's file is asked for in a folder that is not there, so its draft cannot be written.
#[test]
fn a_key_that_cannot_be_written_says_so_and_not_that_it_vanished() {
    let dir = scratch("no-draft");
    let why = Key::load_or_make_named(&dir, "missing/review-key").unwrap_err();
    assert!(why.contains("could not be made"), "{why}");
}

/// This computer's own list trusts a key for one app, so the checker has to be told which app it is in.
#[test]
fn a_checker_given_a_list_and_an_app_checks_signed_seals_for_that_app() {
    let dir = scratch("trusting");
    let app = App::named_for_tests("bookings");
    let key = SigningKey::make_in(&dir, None).unwrap();
    assert!(trust_here(&dir, &key, &app).unwrap());
    let seal = key.for_app(&app).seal(FIELDS).unwrap();
    let checker = Checker::no_key().trusting(Trust::load(Some(&dir), None), Some(app));
    let counted = checker.recorded(Some(&seal), FIELDS);
    assert!(matches!(counted, Ok(Sealed::Signed { .. })), "{counted:?}");
}

#[test]
fn a_seal_with_any_one_part_wrong_is_not_read_as_the_first_form() {
    let (id, mac) = ("0123456789abcdef", "ab".repeat(32));
    assert!(parse(&format!("v1:{id}:{mac}")).is_some());
    for wrong in [
        format!("v1:abcd:{mac}"),
        format!("v1:zzzzzzzzzzzzzzzz:{mac}"),
        format!("v1:{id}:abcd"),
    ] {
        assert!(parse(&wrong).is_none(), "{wrong}");
    }
}

#[test]
fn a_signed_seal_with_any_one_part_wrong_is_malformed() {
    assert!(parse_review("v3:0123456789abcdef:abcd").is_some());
    for wrong in ["v3:abcd:abcd", "v3:0123456789abcdef:"] {
        assert!(parse_review(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn only_pairs_of_hex_digits_are_read_as_bytes() {
    assert_eq!(unhex("0aFf"), Some(vec![0x0a, 0xff]));
    // `+f` is a number to Rust's own reader, and three digits are a pair and a half.
    for wrong in ["+f", "zz", "abc"] {
        assert_eq!(unhex(wrong), None, "{wrong}");
    }
}

fn some(text: &str) -> Option<String> {
    Some(format!(" {text} "))
}

#[test]
fn an_entry_left_out_is_sealed_over_all_it_says() {
    let entry = sv_manifest::LeftOut {
        folder: " old ".into(),
        why: " not ours ".into(),
        by: some("Ana"),
        on: some("2026-12-30"),
        seal: some("never sealed over itself"),
    };
    assert_eq!(
        left_out_fields(&entry),
        ["left-out", "old", "not ours", "Ana", "2026-12-30"]
    );
}

#[test]
fn a_confirmation_is_sealed_over_all_it_says() {
    let mut entry = sv_manifest::Confirmed {
        by: some("Ana"),
        on: some("2026-12-30"),
        how: some("read it"),
        answer: some("yes"),
        r#where: some("app.py"),
        result: some("passed"),
        fingerprint: None,
        seal: some("never sealed over itself"),
    };
    let mut says = vec![
        "confirmed",
        "design",
        "V6.1.1",
        "Ana",
        "2026-12-30",
        "read it",
        "yes",
        "app.py",
        "passed",
    ];
    assert_eq!(
        manifest_confirmation_fields("design", " V6.1.1 ", &entry),
        says
    );
    entry.fingerprint = some("abc");
    says.push("fingerprint=abc");
    assert_eq!(
        manifest_confirmation_fields("design", " V6.1.1 ", &entry),
        says
    );
}

#[test]
fn a_finished_checklist_line_is_sealed_over_all_it_says() {
    let entry = sv_manifest::ChecklistDone {
        key: " backups ".into(),
        what: " Try a restore ".into(),
        by: " Ana ".into(),
        on: " 2026-12-30 ".into(),
        seal: some("never sealed over itself"),
    };
    assert_eq!(
        checklist_done_fields(&entry),
        [
            "checklist-done",
            "backups",
            "Try a restore",
            "Ana",
            "2026-12-30"
        ]
    );
}

#[test]
fn a_review_of_what_the_app_does_is_sealed_over_every_answer() {
    let entry = sv_manifest::CapabilitiesReview {
        answers: [("uploads".to_owned(), true), ("email".to_owned(), false)].into(),
        by: " Ana ".into(),
        on: " 2026-12-30 ".into(),
        seal: some("never sealed over itself"),
    };
    assert_eq!(
        capabilities_review_fields(&entry),
        [
            "capabilities-review",
            "Ana",
            "2026-12-30",
            "email=false",
            "uploads=true"
        ]
    );
}

#[test]
fn a_review_of_the_time_frames_is_sealed_over_each_and_over_one_left_out() {
    let entry = sv_manifest::PolicyReview {
        fix_within_days: sv_manifest::FixWithinDays {
            critical: Some(1),
            high: Some(7),
            medium: Some(30),
            low: None,
        },
        by: " Ana ".into(),
        on: " 2026-12-30 ".into(),
        seal: some("never sealed over itself"),
    };
    assert_eq!(
        policy_review_fields(&entry),
        [
            "policy-review",
            "Ana",
            "2026-12-30",
            "critical=1",
            "high=7",
            "medium=30",
            "low=none"
        ]
    );
}

#[test]
fn a_review_of_account_changes_is_sealed_over_each_change_in_one_order() {
    let entry = sv_manifest::AccountChangesReview {
        not_offered: vec![" password ".into(), "email".into(), "email".into()],
        by: " Ana ".into(),
        on: " 2026-12-30 ".into(),
        seal: some("never sealed over itself"),
    };
    assert_eq!(
        account_changes_review_fields(&entry),
        [
            "account-changes-review",
            "Ana",
            "2026-12-30",
            "email",
            "password"
        ]
    );
}
