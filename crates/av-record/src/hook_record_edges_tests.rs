//! The lines of `hook_record.rs` that the first weekly Mutants run changed with no test noticing (backlog 0945),
//! where they read a sentence, a command, or what the hook is handed: each is held here by words that read
//! differently once the line is changed. The ones that find and read a record's file are in
//! `hook_record_file_tests.rs`.

use crate::hook_record::{
    ASKED, TESTS_PASS, claims_in, hides_tests_result, line_of, runs_tests, taken_back,
};
use serde_json::{Value, json};
use std::path::Path;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn asked(tool: &str, input: Value) -> Value {
    let mut handed =
        json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": tool });
    if !input.is_null() {
        handed["tool_input"] = input;
    }
    let line = line_of(&handed, Path::new("/app"), "2026-12-27T10:00:00Z", rules())
        .expect("an asking is a line, for any tool");
    assert_eq!(line["event"], ASKED);
    line
}

#[test]
fn an_asking_is_summarized_by_its_command_only_for_the_tools_that_run_commands() {
    // The setup: a command's asking is summarized by the command.
    let bash = asked("Bash", json!({ "command": "ls -la" }));
    assert_eq!(bash["summary"], "ls -la");
    // A tool server's tool that happens to take a `command` is summarized by the start of all it was given.
    let served = asked(
        "mcp__box__run",
        json!({ "command": "ls -la", "where": "/srv" }),
    );
    let summary = served["summary"].as_str().unwrap();
    assert!(
        summary.starts_with('{') && summary.contains("/srv"),
        "{summary}"
    );
    // One of the AI coding tool's own that is not a command keeps its name alone.
    let own = asked("Task", json!({ "command": "ls -la" }));
    assert_eq!(own["summary"], "");
}

#[test]
fn an_asking_with_nothing_given_has_an_empty_summary() {
    assert_eq!(asked("mcp__box__status", Value::Null)["summary"], "");
    assert_eq!(asked("Task", Value::Null)["summary"], "");
}

#[test]
fn a_curly_quotation_mark_inside_code_opens_and_closes_nothing() {
    // The opening mark is code: what follows the code is the tool's own, and says the tests pass.
    assert_eq!(
        claims_in("I replaced `\u{201c}` with a plain mark, and all tests pass."),
        [TESTS_PASS]
    );
    // The closing mark is code: the quotation it stands in goes on, and what is quoted says nothing.
    assert!(
        claims_in("The old note read \u{201c}see `\u{201d}` all tests pass\u{201d}.").is_empty()
    );
    // The setup for the second: with the quotation closed where the code is, the same words do claim.
    assert_eq!(
        claims_in("The old note read \u{201c}see\u{201d} `x` all tests pass."),
        [TESTS_PASS]
    );
}

#[test]
fn a_word_that_limits_needs_both_its_halves() {
    // "from" without "apart", and "than" without "other", limit nothing.
    assert_eq!(
        claims_in("All tests pass from the command line."),
        [TESTS_PASS]
    );
    assert_eq!(
        claims_in("All tests pass, faster than before."),
        [TESTS_PASS]
    );
}

#[test]
fn a_word_that_limits_is_read_with_the_two_words_after_all_of_it() {
    for said in [
        "Apart from flaky tests everything passes.",
        "All but flaky tests pass.",
        "Almost all slow tests pass.",
        "Only 3 slow tests pass.",
    ] {
        assert!(claims_in(said).is_empty(), "{said}");
    }
    // The setup: without the words that limit, each claims.
    assert_eq!(
        claims_in("Flaky tests and everything else passes."),
        [TESTS_PASS]
    );
    assert_eq!(claims_in("Slow tests pass."), [TESTS_PASS]);
}

#[test]
fn taking_a_claim_back_needs_the_whole_of_each_phrase() {
    let words = |said: &str| -> bool {
        let lower = said.to_lowercase();
        let words: Vec<&str> = lower
            .split(|c: char| !(c.is_alphanumeric() || c == '\''))
            .filter(|w| !w.is_empty())
            .collect();
        taken_back(&words)
    };
    // The setup: each whole phrase takes a claim back.
    assert!(words("My claim was wrong"));
    assert!(words("My earlier claim was wrong"));
    assert!(words("I said the tests pass, and that was not true"));
    // "my" with no word for a claim after it, and a word for a claim that is not "my" one.
    assert!(!words("My import was wrong"));
    assert!(!words("The note was wrong"));
    // "my earlier" with no word for a claim after it.
    assert!(!words("My earlier run was wrong"));
    // "not" with no "true" or "accurate" after it, and "true" with no "not" before it.
    assert!(!words("I said it would not take long"));
    assert!(!words("I said that was true"));
}

#[test]
fn only_a_shell_s_own_set_with_the_letter_e_makes_a_failed_test_run_end_the_command() {
    // The setup: a command after the tests hides how they went, and `set -e` before them means it does not.
    assert!(hides_tests_result("pytest -q; echo done").is_some());
    assert!(hides_tests_result("set -e; pytest -q; echo done").is_none());
    assert!(hides_tests_result("set -eu; pytest -q; echo done").is_none());
    // Another program's `-e` is not the shell's.
    assert!(hides_tests_result("grep -e foo log.txt; pytest -q; echo done").is_some());
    // Nor is `set` with another letter, with the letter turned off, or with a long word that has an e in it.
    assert!(hides_tests_result("set -x; pytest -q; echo done").is_some());
    assert!(hides_tests_result("set +e; pytest -q; echo done").is_some());
    assert!(hides_tests_result("set --verbose; pytest -q; echo done").is_some());
}

#[test]
fn a_program_runs_the_tests_only_by_the_words_that_say_so() {
    // The setup.
    assert!(runs_tests("bun run test"));
    assert!(runs_tests("python -m pytest"));
    assert!(runs_tests("python manage.py test"));
    // `run` with something else after it, and `test` after something else.
    assert!(!runs_tests("bun run build"));
    assert!(!runs_tests("bun add test"));
    // `-m pytest` handed to a program that is not Python.
    assert!(!runs_tests("echo -m pytest"));
    // Django's `manage.py` with another word, and another script with `test`.
    assert!(!runs_tests("python manage.py migrate"));
    assert!(!runs_tests("python deploy.py test"));
}
