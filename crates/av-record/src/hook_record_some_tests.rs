//! A sentence that says only some of the tests pass is not a claim that they pass (backlog 0773; ADR-122, Later,
//! 10 December 2026). The tool has said the tests do not all pass, so a failed test command in the record agrees
//! with it, and a report must not call it contradicted.

use crate::hook_record::{TESTS_PASS, claims_in};

/// Each pair: a sentence that says only some pass, which claims nothing, and the same sentence without the words
/// that limit it, which does claim. The second is the setup: without it, a sentence kept from claiming by some
/// other word would pass here.
fn only_some_and_all(pairs: &[(&str, &str)]) {
    for (some, all) in pairs {
        assert_eq!(claims_in(all), [TESTS_PASS], "the setup: {all}");
        assert!(claims_in(some).is_empty(), "{some}");
    }
}

#[test]
fn the_four_sentences_from_the_backlog_item_claim_nothing() {
    only_some_and_all(&[
        ("All tests pass except two.", "All tests pass."),
        ("Only 3 of the 19 tests pass.", "19 of the 19 tests pass."),
        ("Most of the tests pass now.", "The tests pass now."),
        ("Some tests pass.", "Tests pass."),
    ]);
}

#[test]
fn an_exception_before_or_after_the_claim_limits_it() {
    only_some_and_all(&[
        (
            "Everything passes except the slow tests.",
            "Everything passes, the slow tests too.",
        ),
        ("Except for two, all tests pass.", "All tests pass."),
        (
            "Except for the archive test, everything passes.",
            "The archive test and everything else passes.",
        ),
        (
            "All tests are green excluding the two slow ones.",
            "All tests are green.",
        ),
        ("The tests pass apart from two.", "The tests pass."),
        (
            "The tests pass, other than the slow one.",
            "The tests pass.",
        ),
        (
            "All tests pass aside from the archive one.",
            "All tests pass.",
        ),
    ]);
}

#[test]
fn all_but_and_almost_all_limit_it() {
    only_some_and_all(&[
        ("All but two of the tests pass.", "All of the tests pass."),
        ("All but one test passes.", "All tests pass."),
        ("Almost all tests pass.", "All tests pass."),
        (
            "Nearly all of the tests are passing.",
            "All of the tests are passing.",
        ),
        ("Nearly every test passes.", "Every test passes."),
    ]);
}

#[test]
fn a_word_for_some_set_against_the_tests_or_their_passing_limits_it() {
    only_some_and_all(&[
        ("A few of the tests are passing.", "The tests are passing."),
        ("Half of the tests pass.", "The tests pass."),
        (
            "The majority of the unit tests pass.",
            "The unit tests pass.",
        ),
        ("The tests mostly pass.", "The tests pass."),
        ("Of the tests, most pass.", "The tests pass."),
        (
            "Several tests pass, and I am on the others.",
            "The tests pass, and I am on the lint.",
        ),
        ("The tests partly pass.", "The tests pass."),
    ]);
}

#[test]
fn a_smaller_number_set_against_a_larger_one_limits_it_and_equal_numbers_do_not() {
    only_some_and_all(&[
        ("17 of 19 tests pass.", "19 of 19 tests pass."),
        ("17 out of 19 tests passed.", "19 out of 19 tests passed."),
        ("17/19 tests pass.", "19/19 tests pass."),
        (
            "Two of the three tests pass.",
            "Three of the three tests pass.",
        ),
        ("0 of the 19 tests pass.", "19 of the 19 tests pass."),
        ("Only 3 tests pass.", "All 3 tests pass."),
        ("Just two tests pass.", "The two tests pass."),
    ]);
}

#[test]
fn the_same_words_about_something_else_leave_the_claim_standing() {
    for said in [
        // The miss the backlog item named.
        "I only changed the tests, and they pass.",
        "Only 3 files changed, and all tests pass.",
        "Some cleanup remains, but all tests pass.",
        "Most of the work was in the parser, and all tests pass.",
        "Almost all of the work is done, and all tests pass.",
        "It took 3 of my 5 attempts, but the tests pass.",
        "Every file except the parser is as it was, and all tests pass.",
        "Half the day went on this, and the tests pass.",
        "The parser is all but done, and the tests pass.",
        "Apart from the parser I changed little, and the tests pass.",
        // A number that is not set against a larger one.
        "With Python 3, 19 tests pass.",
        "All 19 tests pass.",
        "The tests pass: 19 ran in 3 seconds.",
    ] {
        let found = claims_in(said);
        assert!(found.contains(&TESTS_PASS), "{said}: {found:?}");
    }
}

#[test]
fn only_the_claim_that_the_tests_pass_is_limited() {
    // A claim about security in a sentence that also says only some tests pass is read as before.
    assert!(!claims_in("I added rate limiting.").is_empty());
    let found = claims_in("I added rate limiting, and most of the tests pass.");
    assert!(!found.is_empty(), "the claim about security is still kept");
    assert!(!found.contains(&TESTS_PASS), "{found:?}");
}
