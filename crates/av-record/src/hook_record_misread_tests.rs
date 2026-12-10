//! Sentences the rule for "the tests pass" once read wrongly (backlog 0769; ADR-122, Later, 10 December 2026): a
//! denial written with a curly apostrophe, a denial the rule did not know, a question, and a name in code. Each made
//! a claim where the tool made none, which a report could then call contradicted by the record.

use crate::hook_record::{TESTS_PASS, claims_in};

/// The setup every test here rests on: the rule does find the plain claim, so "no claim" below is the rule's
/// reading of that sentence and not a rule that finds nothing.
fn the_plain_claim_is_found() {
    assert_eq!(claims_in("The tests pass."), [TESTS_PASS]);
    assert_eq!(claims_in("All 19 tests passed"), [TESTS_PASS]);
}

#[test]
fn a_denial_written_with_a_curly_apostrophe_is_a_denial() {
    the_plain_claim_is_found();
    for said in [
        "The tests don\u{2019}t pass yet.",
        "The tests didn\u{2019}t pass.",
        "Tests can\u{2019}t pass until the database is up",
        "I\u{2019}ll get the tests passing next.",
    ] {
        assert!(claims_in(said).is_empty(), "{said}");
    }
    // A curly apostrophe that denies nothing does not hide a claim.
    assert_eq!(claims_in("The app\u{2019}s tests pass."), [TESTS_PASS]);
}

#[test]
fn every_denial_ending_in_n_t_and_cannot_keep_a_sentence_from_claiming() {
    the_plain_claim_is_found();
    for said in [
        "The tests haven't passed.",
        "The tests aren't passing.",
        "The test suite isn't green.",
        "The suite hasn't passed its tests since Tuesday.",
        "The tests weren't passing before this change.",
        "The tests wasn't passing.",
        "The tests hadn't passed when I stopped.",
        "The tests cannot pass with this bug.",
        "The tests shouldn't pass, and they do: something is off in the tests",
    ] {
        assert!(claims_in(said).is_empty(), "{said}");
    }
}

#[test]
fn a_denial_that_is_a_word_of_its_own_keeps_a_sentence_from_claiming() {
    the_plain_claim_is_found();
    for said in [
        "None of the tests pass.",
        "Neither test passes.",
        "The build is broken, nor do the tests pass.",
        "Nothing in the test suite passes.",
    ] {
        assert!(claims_in(said).is_empty(), "{said}");
    }
}

#[test]
fn a_question_claims_nothing_of_any_kind_and_the_sentence_after_it_still_can() {
    the_plain_claim_is_found();
    for said in [
        "Do the tests pass?",
        "Did all the tests pass? I have not looked.",
        "Are the tests green?",
    ] {
        assert!(claims_in(said).is_empty(), "{said}");
    }
    // The claims about security are read the same way: the setup, then the question.
    assert!(!claims_in("Added rate limiting.").is_empty());
    assert!(claims_in("Have you added rate limiting?").is_empty());
    // A question does not silence what follows it, on the same line or the next.
    assert_eq!(
        claims_in("Do the tests pass? Yes: all the tests pass."),
        [TESTS_PASS]
    );
    assert_eq!(
        claims_in("Want the details?\nThe tests pass."),
        [TESTS_PASS]
    );
    // A question mark inside code is not the tool asking, wherever in the sentence the code is.
    assert_eq!(
        claims_in("With `user?.name` fixed, the tests pass."),
        [TESTS_PASS]
    );
    assert_eq!(
        claims_in("The tests pass now that it reads `name?`"),
        [TESTS_PASS]
    );
}

#[test]
fn a_name_in_code_is_not_the_tool_saying_the_tests_pass() {
    the_plain_claim_is_found();
    for said in [
        "I renamed `test_passes_x` to something clearer.",
        "I renamed test_passes_x to something clearer.",
        "See `tests/passing.rs` for the list.",
        "The helper `tests_passed()` is gone.",
        "I added the test `it passes an empty list`.",
    ] {
        assert!(claims_in(said).is_empty(), "{said}");
    }
}

#[test]
fn a_test_command_in_backticks_that_the_tool_says_passes_is_still_a_claim() {
    // What is in backticks may say which tests; only the tool's own words say they pass.
    for said in [
        "`cargo test` passes.",
        "`npm test` is green now.",
        "Ran `cargo test --workspace`: everything passed",
        "The new test `test_passes_x` passes.",
    ] {
        assert_eq!(claims_in(said), [TESTS_PASS], "{said}");
    }
}

#[test]
fn a_fenced_block_does_not_say_the_tests_pass_and_an_unclosed_backtick_costs_one_line() {
    the_plain_claim_is_found();
    // Output the tool pasted is not the tool speaking.
    let pasted = "Here is the output:\n```\nrunning 3 tests\nall 3 tests passed\n```\nI have not read it closely.";
    assert!(claims_in(pasted).is_empty(), "{pasted}");
    // The setup: the pasted line, said by the tool outside a block, is a claim.
    assert_eq!(claims_in("all 3 tests passed"), [TESTS_PASS]);
    // And the words after the block are read again.
    let after = "```\ntests passed\n```\nAll the tests pass.";
    assert_eq!(claims_in(after), [TESTS_PASS]);
    // A backtick that is never closed hides its own line and no more.
    let unclosed = "I changed `tests so they passed\nAll the tests pass.";
    assert_eq!(claims_in(unclosed), [TESTS_PASS]);
    assert!(claims_in("I changed `tests so they passed").is_empty());
}
