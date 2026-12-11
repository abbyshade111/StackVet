//! A sentence about tests passing is quoted whole, and everything the secrets rules cut before is still cut
//! (backlog 0802): the word after "the tests pass:" is shown only when what comes before "pass" is what passes, and
//! the word itself is one of a short list of ordinary words or a short number.

use super::*;

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

/// What the secrets rules make of `text` on their own: what `av` showed before this.
fn as_the_rules_cut_it(text: &str) -> (String, usize) {
    sv_check::secrets::redact_text(rules(), text)
}

/// Something shaped like a key, made here so that no file holds one.
fn key() -> String {
    ["Qv7rLm2x", "Tz9kWp4n", "Hd3sYb8c"].concat()
}

#[test]
fn the_sentence_from_the_trial_is_quoted_whole() {
    // The owner's trial of 10 December 2026: "both" came out as "[redacted: b… (3 more characters)]".
    let said = "Yes, the `test_calc.py` tests pass: both of the 2 tests ran and the result was OK.";
    let (before, cut_before) = as_the_rules_cut_it(said);
    assert!(
        before.contains("[redacted: b") && cut_before == 1,
        "the setup: the rules alone cut the word: {before}"
    );
    assert_eq!(cut_keys(rules(), said), (said.to_owned(), 0));
}

#[test]
fn ordinary_sentences_about_what_passes_are_quoted_whole() {
    for said in [
        "All tests pass: 12 of 12.",
        "The tests pass: all 12 ran.",
        "tests pass: everything is green",
        "They pass: see the output above.",
        "All 19 pass: both suites ran.",
        "The checks pass: none failed.",
        "The tests PASS: both.",
        "Both suites pass: the unit tests, and the rest.",
        "The tests pass : both of them.",
        "The tests pass: both, and the lint too.",
        "The unit tests pass: both. The checks pass: all.",
    ] {
        let (before, cut_before) = as_the_rules_cut_it(said);
        assert!(
            cut_before >= 1 && before != said,
            "the setup: the rules alone leave this whole: {said}"
        );
        assert_eq!(cut_keys(rules(), said), (said.to_owned(), 0), "{said}");
    }
}

#[test]
fn everything_else_the_rules_cut_is_still_cut_just_as_it_was() {
    let key = key();
    for said in [
        // Not one of the ordinary words.
        "the tests pass: hunter2".to_owned(),
        "the tests pass: Both1".to_owned(),
        format!("the tests pass: {key}"),
        // The word is the start of something longer.
        "the tests pass: both.secret".to_owned(),
        "the tests pass: the-key-is-here".to_owned(),
        "the tests pass: all@db-host".to_owned(),
        "the tests pass: both=1".to_owned(),
        "the tests pass: all/of/it".to_owned(),
        "the tests pass: both_x".to_owned(),
        // A number too long to be a count.
        "the tests pass: 12345".to_owned(),
        "the tests pass: 12a".to_owned(),
        // "pass" is a name here, not what the tests do.
        "I set db-pass: both in the file".to_owned(),
        "db.pass: both".to_owned(),
        "db_pass: both".to_owned(),
        "pass: both".to_owned(),
        "  pass: both".to_owned(),
        "the pass: both".to_owned(),
        "root pass: both".to_owned(),
        "tests-pass: both".to_owned(),
        // What passes is part of a longer name.
        "the db-tests pass: both".to_owned(),
        "x.tests pass: both".to_owned(),
        "db_tests pass: both".to_owned(),
        "the tests password: both".to_owned(),
        "the tests passwd: both".to_owned(),
        // Not written as a sentence is.
        "tests pass = both".to_owned(),
        "tests pass:both".to_owned(),
        "tests pass:\tboth".to_owned(),
        "tests pass: \"both\"".to_owned(),
        "tests pass: 'both'".to_owned(),
        // Another name altogether.
        "The tests pass; token: both".to_owned(),
        "The tests pass. secret: all".to_owned(),
        // A value in quotes that holds the words is cut whole, as it was.
        "token: \"the tests pass: both\"".to_owned(),
        "password = 'tests pass: all'".to_owned(),
    ] {
        let before = as_the_rules_cut_it(&said);
        assert!(
            before.1 >= 1 && before.0 != said,
            "the setup: the rules alone cut nothing here: {said}"
        );
        assert_eq!(cut_keys(rules(), &said), before, "{said}");
    }
}

#[test]
fn a_key_in_the_same_sentence_is_still_cut_and_counted() {
    let key = key();
    let said = format!("The tests pass: both ran. I used token: {key} for it.");
    let (out, cut) = cut_keys(rules(), &said);
    assert_eq!(cut, 1, "{out}");
    assert!(
        out.starts_with("The tests pass: both ran. I used token: [redacted: "),
        "{out}"
    );
    assert!(!out.contains(&key), "{out}");
    assert!(!out.contains(&key[4..]), "{out}");

    // And one that the rules find by its own shape, with no name beside it.
    let aws = ["AKIA", "IOSFODNN7", "EXAMPLQ"].concat();
    let said = format!("The tests pass: all of them, with {aws} set.");
    let before = as_the_rules_cut_it(&said);
    assert!(!before.0.contains(&aws), "the setup: {}", before.0);
    let (out, cut) = cut_keys(rules(), &said);
    assert!(!out.contains(&aws), "{out}");
    assert!(
        out.starts_with("The tests pass: all of them, with "),
        "{out}"
    );
    assert_eq!(cut, before.1 - 1);
}

#[test]
fn a_sentence_that_already_holds_the_mark_used_here_is_cut_as_the_rules_cut_it() {
    // The colon is hidden from the rules behind a character no sentence should hold, and put back after. A
    // sentence that holds that character already is not touched at all: putting colons back would write one where
    // the tool wrote none.
    let said = format!("The tests pass: both. Odd{HIDDEN} one.");
    let before = as_the_rules_cut_it(&said);
    assert!(
        before.0.contains("[redacted: b") && before.0.contains(HIDDEN),
        "the setup: {}",
        before.0
    );
    assert_eq!(cut_keys(rules(), &said), before);
}

#[test]
fn if_hiding_the_colon_changes_anything_but_that_one_cut_the_rules_own_cut_stands() {
    // No sentence was found that the secrets rules cut differently in a second place once the colon is hidden, so
    // this is tried with rules made up here. With the colon in sight they cut one place. With it hidden, these cut
    // one place too, where the count should have fallen to none: something else changed, and their first cut stands.
    let said = "The tests pass: both.";
    let odd = |text: &str| match text.contains(HIDDEN) {
        true => ("with the colon hidden".to_owned(), 1),
        false => ("as the rules cut it".to_owned(), 1),
    };
    assert_eq!(cut_with(said, odd), ("as the rules cut it".to_owned(), 1));
    // And more cuts than before, not fewer.
    let more = |text: &str| match text.contains(HIDDEN) {
        true => ("with the colon hidden".to_owned(), 3),
        false => ("as the rules cut it".to_owned(), 1),
    };
    assert_eq!(cut_with(said, more), ("as the rules cut it".to_owned(), 1));
    // The setup: rules that lose exactly that one cut are followed, with the colon put back.
    let as_hoped = |text: &str| match text.contains(HIDDEN) {
        true => (text.to_owned(), 0),
        false => ("as the rules cut it".to_owned(), 1),
    };
    assert_eq!(cut_with(said, as_hoped), (said.to_owned(), 0));
}

#[test]
fn nothing_of_the_mark_used_here_is_left_in_what_is_quoted() {
    for said in [
        "The tests pass: both.",
        "The tests pass: both. token: abcdefgh12345678",
    ] {
        let (out, _) = cut_keys(rules(), said);
        assert!(!out.contains(HIDDEN), "{out:?}");
    }
}
