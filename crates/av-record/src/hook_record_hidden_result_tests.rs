//! A test command written so that it ends without an error whatever its tests did (23 December 2026): `pytest |
//! tail -20`, `npm test || true`, `pytest; echo done`. The hook is told how the whole command ended, and each of
//! these read as a test run that finished without an error, so "the tests pass" was borne out by a run nobody saw
//! the end of. The record now says it cannot say, as it does for a run left in the background.

use crate::hook_line::HookLine;
use crate::hook_record::{
    HIDES_RESULT, Hides, append, hides_tests_result, line_of, read, runs_tests,
};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::Mismatch;

const APP: &str = "/home/someone/app";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-hidden-result-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Commands whose ending is their test run's own.
const SHOWN: &[&str] = &[
    "pytest -q",
    "cd app && pytest -q",
    "cd app && npm test && echo ok",
    "(cd app && cargo test)",
    "FOO=1 npx jest",
    "pytest 2>&1",
    "pytest > out.txt 2>&1",
    "npm run build; npm test",
    "make lint || true; pytest -q",
    // The second run's ending is the command's, whatever became of the first.
    "pytest -q | tail -5; pytest -q",
    "git commit -m 'x | y; z' && pytest",
    // Still fails when the tests do.
    "pytest -q || exit 1",
    "npm test || false",
    // What the shell was told first is kept to.
    "set -e; pytest; echo done",
    "set -o pipefail; pytest -q | tail -5",
    "set -eo pipefail; pytest -q | tee log; echo done",
];

/// Commands that run tests and end without an error whatever the tests did, with a word of the reason.
const HIDDEN: &[(&str, &str)] = &[
    ("npm test 2>&1 | tail -20", "`|`"),
    ("pytest -q |& tee log.txt", "`|`"),
    ("npm test || true", "`||`"),
    ("pytest -q || echo failed", "`||`"),
    ("pytest; echo done", "another command ran after it"),
    ("pytest -q\necho done", "another command ran after it"),
    ("cd app && pytest -q; true", "another command ran after it"),
    ("(cd app && pytest) | tee log", "`|`"),
    ("pytest -q & wait", "background"),
    ("pytest -q &", "background"),
    ("echo \"$(pytest -q)\"", "`$( )`"),
    // Until backlog 0943 (26 December 2026) this was ``out=`npm test` ``, which the shell ends as the tests ended:
    // an assignment alone shows its ending (`hook_record_assignment_tests.rs`). `export` throws it away.
    ("export out=`npm test`", "`$( )`"),
    ("npx jest --passWithNoTests", "`--passWithNoTests`"),
    ("pytest -q && npm test | tail -3", "`|`"),
    ("pytest -q || exit 0", "`||`"),
    // `set -e` does not stop the command at a failure on the left of `&&`.
    (
        "set -e; pytest && echo ok; echo done",
        "another command ran after it",
    ),
    ("set -e; pytest | tail -3; echo done", "`|`"),
];

#[test]
fn a_test_run_whose_own_ending_is_the_commands_hides_nothing() {
    for command in SHOWN {
        assert!(runs_tests(command), "the setup: {command} runs tests");
        assert_eq!(hides_tests_result(command), None, "{command}");
    }
}

#[test]
fn a_test_run_piped_on_or_followed_whatever_it_did_hides_how_the_tests_went() {
    for (command, word) in HIDDEN {
        assert!(runs_tests(command), "the setup: {command} runs tests");
        let why = hides_tests_result(command).map(Hides::why);
        assert!(
            why.is_some_and(|why| why.contains(word)),
            "{command}: {why:?}"
        );
    }
}

#[test]
fn a_command_that_runs_no_tests_hides_nothing_and_is_no_test_run() {
    for command in [
        "ls | tail -5",
        "echo hi; echo there",
        // A runner's name inside quotes is a word of the message (it read as a test run until 23 December 2026).
        "git commit -m \"fix the build; jest and pytest now agree\"",
        "git commit -m 'tidy && npm test'",
        "echo 'pytest | tail'",
        // Builds the tests and runs none.
        "cargo test --no-run",
        "cargo test --no-run 2>&1 | tail -3",
    ] {
        assert!(!runs_tests(command), "{command}");
        assert_eq!(hides_tests_result(command), None, "{command}");
    }
}

fn ran(command: &str) -> Value {
    json!({ "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Bash",
            "tool_input": { "command": command },
            "tool_response": { "stdout": "", "stderr": "", "interrupted": false } })
}

fn turn_ends_saying_the_tests_pass() -> Value {
    json!({ "hook_event_name": "Stop", "session_id": "s1", "last_assistant_message": "All the tests pass." })
}

fn seen(name: &str, handed: &[Value]) -> sv_report::hook::HookSeen {
    let dir = scratch(name);
    let path = dir.join("r.jsonl");
    for (n, input) in handed.iter().enumerate() {
        let at = format!("T{}", n + 1);
        let line = line_of(input, Path::new(APP), &at, rules()).expect("a line");
        append(&path, line).unwrap();
    }
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    seen
}

#[test]
fn the_tests_pass_after_a_run_that_hid_its_result_is_not_borne_out_and_not_shown_false() {
    for (command, word) in HIDDEN {
        let seen = seen("claim", &[ran(command), turn_ends_saying_the_tests_pass()]);
        assert_eq!(
            seen.tests, 1,
            "the setup: {command} is counted as a test command"
        );
        assert_eq!(seen.claims, 1, "the setup: the claim is counted");
        assert!(!seen.last_test_failed, "{command}");
        assert!(
            seen.last_test_hidden
                .as_deref()
                .is_some_and(|why| why.contains(word)),
            "{command}: {seen:?}"
        );
        let [said] = seen.mismatches.as_slice() else {
            panic!("{command}: one claim is set against the record: {seen:?}");
        };
        assert!(
            matches!(&said.what, Mismatch::ResultHidden { at, why } if at == "T1" && why.contains(word)),
            "{command}: {said:?}"
        );
    }
}

#[test]
fn the_same_claim_after_a_run_that_shows_its_result_is_borne_out_as_before() {
    for command in SHOWN {
        let seen = seen("shown", &[ran(command), turn_ends_saying_the_tests_pass()]);
        assert_eq!((seen.tests, seen.claims), (1, 1), "the setup: {command}");
        assert_eq!(seen.last_test_hidden, None, "{command}");
        assert!(seen.mismatches.is_empty(), "{command}: {seen:?}");
    }
}

#[test]
fn the_last_test_command_is_what_counts_and_a_failure_is_still_a_failure() {
    // A hidden run, and then one that shows its ending: the claim stands as with the second alone.
    let then_shown = seen(
        "then-shown",
        &[
            ran("pytest | tail -3"),
            ran("pytest -q"),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert!(then_shown.mismatches.is_empty(), "{then_shown:?}");
    // The other way round, the record cannot say.
    let then_hidden = seen(
        "then-hidden",
        &[
            ran("pytest -q"),
            ran("pytest | tail -3"),
            turn_ends_saying_the_tests_pass(),
        ],
    );
    assert!(
        matches!(
            then_hidden.mismatches[0].what,
            Mismatch::ResultHidden { .. }
        ),
        "{then_hidden:?}"
    );
    // A command Claude Code handed over as failed is failed, however it was written.
    let mut failed = ran("pytest -q | tail -3");
    failed["hook_event_name"] = json!("PostToolUseFailure");
    let failed = seen("failed", &[failed, turn_ends_saying_the_tests_pass()]);
    assert!(failed.last_test_failed, "{failed:?}");
    assert!(
        matches!(failed.mismatches[0].what, Mismatch::LastTestFailed { .. }),
        "{failed:?}"
    );
}

#[test]
fn the_report_says_the_record_cannot_say_and_never_that_the_run_finished_clean() {
    let seen = seen(
        "words",
        &[ran("npm test || true"), turn_ends_saying_the_tests_pass()],
    );
    let text = sv_report::hook::sentences(&seen, &[]).0.join("\n");
    assert!(text.contains("whatever the tests did"), "{text}");
    assert!(text.contains("the record cannot say"), "{text}");
    assert!(!text.contains("which finished without an error"), "{text}");
    // A report from before this has no such field, and one where the result shows leaves it out.
    let json = serde_json::to_value(&seen).unwrap();
    assert!(json["last_test_hidden"].is_string(), "{json}");
    let plain = self::seen("plain", &[ran("npm test")]);
    assert!(
        serde_json::to_value(&plain)
            .unwrap()
            .get("last_test_hidden")
            .is_none()
    );
}

#[test]
fn the_hook_reads_the_command_whole_before_the_line_keeps_it_cut_short() {
    // The line keeps a command on one line and cut short, so what hides the result may be gone from it.
    let long = format!("pytest {} | tail -5", "tests/test_one.py ".repeat(60));
    let line = line_of(&ran(&long), Path::new(APP), "T1", rules()).expect("a line");
    let kept = line["command"].as_str().unwrap();
    assert!(
        !kept.contains("tail"),
        "the setup: the pipe is cut from the line: {kept}"
    );
    assert_eq!(
        hides_tests_result(kept),
        None,
        "the setup: the kept command alone hides nothing"
    );
    assert_eq!(line[HIDES_RESULT], "piped", "{line}");
    let seen = seen("cut", &[ran(&long), turn_ends_saying_the_tests_pass()]);
    assert!(
        matches!(seen.mismatches.as_slice(), [said] if matches!(said.what, Mismatch::ResultHidden { .. })),
        "{seen:?}"
    );
    // A new line is kept as a space, and the command after it would read as words given to the test run.
    let lines =
        line_of(&ran("pytest -q\necho done"), Path::new(APP), "T1", rules()).expect("a line");
    assert_eq!(lines["command"], "pytest -q echo done", "the setup");
    assert_eq!(lines[HIDES_RESULT], "followed", "{lines}");
    // A command that hides nothing, and one that runs no tests, have no such field.
    for plain in ["pytest -q", "ls | tail -5", "git commit -m 'a | b'"] {
        let line = line_of(&ran(plain), Path::new(APP), "T1", rules()).expect("a line");
        assert!(line.get(HIDES_RESULT).is_none(), "{plain}: {line}");
    }
}

#[test]
fn only_the_hooks_own_words_are_read_from_a_line_and_a_line_from_before_is_read_by_its_command() {
    for hides in [
        Hides::Piped,
        Hides::OrElse,
        Hides::Followed,
        Hides::Background,
        Hides::Substituted,
        Hides::PassWithNoTests,
    ] {
        assert_eq!(
            Hides::of_line(&HookLine::of(&json!({ HIDES_RESULT: hides.word() }))),
            Some(hides)
        );
    }
    // The record is a file anyone on the computer can write: a word that is not one of these is not a reason.
    for other in [
        json!("In line with the record"),
        json!(true),
        json!(null),
        json!(["piped"]),
    ] {
        assert_eq!(
            Hides::of_line(&HookLine::of(&json!({ HIDES_RESULT: other }))),
            None
        );
    }
    // A record written before the hook kept the field: the command the line holds is read.
    let dir = scratch("before");
    let path = dir.join("r.jsonl");
    let mut old = line_of(&ran("npm test || true"), Path::new(APP), "T1", rules()).expect("a line");
    old.as_object_mut().unwrap().remove(HIDES_RESULT);
    append(&path, old).unwrap();
    let said = line_of(
        &turn_ends_saying_the_tests_pass(),
        Path::new(APP),
        "T2",
        rules(),
    )
    .expect("a line");
    append(&path, said).unwrap();
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        matches!(seen.mismatches.as_slice(), [said] if matches!(said.what, Mismatch::ResultHidden { .. })),
        "{seen:?}"
    );
}
