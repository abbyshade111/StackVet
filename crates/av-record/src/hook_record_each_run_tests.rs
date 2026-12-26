//! Each test run in a command is read by itself, to the letter (backlog 0940; ADR-122, Later, 26 December 2026, the
//! third). Until then the reader walked past an `&&` and took the next `|` as hiding the test run, so `npm test &&
//! git push 2>&1 | tail -3` was said to send the tests' output on to another command, which it does not; and one
//! test run whose ending was the command's own was enough, so `pytest tests/unit | tail -5; pytest tests/api`
//! was said to hide nothing, though nobody saw how the first suite ended.

use crate::hook_record::{
    HIDES_PUSH, HIDES_RESULT, Hides, hides_git_result, hides_tests_result, line_of, runs_tests,
};
use serde_json::{Value, json};
use std::path::Path;

fn line(command: &str) -> Value {
    let handed = json!({ "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Bash",
                         "tool_input": { "command": command } });
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    line_of(&handed, Path::new("/home/someone/app"), "T1", rules).expect("a line")
}

#[test]
fn a_pipe_past_an_and_belongs_to_a_command_that_never_ran_and_hides_nothing_of_the_tests() {
    for command in [
        "npm test && git push 2>&1 | tail -3",
        "pytest -q && git commit -qm x && git push | tail",
        "cd app && npm test && npm run build | tail -5",
        // Under `pipefail` a pipe ends as its failing part does.
        "set -o pipefail; npm test || false | tail -3",
    ] {
        assert!(runs_tests(command), "the setup: {command} runs tests");
        assert_eq!(hides_tests_result(command), None, "{command}");
    }
    // The line says the same, and says whose the `|` is.
    let kept = line("npm test && git push 2>&1 | tail -3");
    assert!(kept[HIDES_RESULT].is_null(), "{kept}");
    assert_eq!(kept[HIDES_PUSH], "piped", "{kept}");
}

#[test]
fn a_shell_that_exits_after_the_tests_fail_runs_nothing_more() {
    for command in [
        "npm test || exit 1; npm run build",
        "pytest -q || exit 2\necho done",
    ] {
        assert_eq!(hides_tests_result(command), None, "{command}");
    }
    // `return` outside a function is an error the shell carries on from, and `exit` in a pipe ends only its own
    // part of the pipe.
    for (command, hides) in [
        ("pytest -q || return 1; echo done", Hides::Followed),
        ("npm test || exit 1 | tail -3", Hides::OrElse),
        ("npm test || false | tail -3", Hides::OrElse),
        ("npm test || false; echo done", Hides::Followed),
    ] {
        assert_eq!(hides_tests_result(command), Some(hides), "{command}");
    }
}

#[test]
fn each_different_test_run_must_show_its_own_ending() {
    for (command, hides) in [
        ("pytest -q && npm test | tail -3", Hides::Piped),
        (
            "pytest tests/unit | tail -5; pytest tests/api",
            Hides::Piped,
        ),
        ("npm test || true; pytest -q", Hides::OrElse),
        ("pytest -q; npm test", Hides::Followed),
        ("pytest -q &\nnpm test", Hides::Background),
        // Of several hidden, the first one's reason.
        ("pytest -q | tail -3; npm test || true", Hides::Piped),
        ("npm test || true; pytest -q | tail -3", Hides::OrElse),
    ] {
        assert_eq!(hides_tests_result(command), Some(hides), "{command}");
    }
    let kept = line("pytest tests/unit | tail -5; pytest tests/api");
    assert_eq!(kept[HIDES_RESULT], "piped", "{kept}");
}

#[test]
fn a_hidden_run_is_let_go_when_the_same_run_word_for_word_shows_its_ending() {
    for command in [
        "pytest -q | tail -5; pytest -q",
        "npm test || true; npm test",
        "pytest -q && pytest -q | tail -3",
    ] {
        assert_eq!(hides_tests_result(command), None, "{command}");
    }
    // Word for word: another folder's tests, or another option, is another run.
    for command in [
        "pytest -q | tail -5; pytest",
        "pytest tests/a | tail -5; pytest tests/b",
    ] {
        assert_eq!(hides_tests_result(command), Some(Hides::Piped), "{command}");
    }
}

#[test]
fn one_push_whose_ending_is_the_commands_is_still_enough_and_the_same_letter_is_kept_to() {
    // "I pushed it" is borne out by any one push that went through.
    for command in [
        "git push | tail -3; git push",
        "git push origin a | tail -3; git push origin b",
        "git push || exit 1; echo done",
    ] {
        assert_eq!(hides_git_result(command, "push"), None, "{command}");
    }
    for (command, hides) in [
        // Read as hiding nothing until now: the `|` past the `||` was passed over as one past an `&&` is.
        ("git push || false | tail -3", Hides::OrElse),
        ("git push | tail -3; git push || true", Hides::OrElse),
        ("git commit -qm x && git push | tail -3", Hides::Piped),
    ] {
        assert_eq!(hides_git_result(command, "push"), Some(hides), "{command}");
    }
    assert_eq!(
        hides_git_result("git commit -qm x && git push | tail -3", "commit"),
        None
    );
}
