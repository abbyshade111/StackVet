//! "The tests pass" after a test command written to end without an error whatever the tests did (23 December
//! 2026): `pytest | tail -20`, `npm test || true`, `pytest; echo done`. Until then `av` marked the claim in line
//! with the record. It is not supported by the record, and not contradicted: the tests may well have passed.

use super::*;

#[test]
fn the_tests_pass_after_a_run_that_hid_its_result_is_not_supported() {
    for (command, word) in [
        ("npm test 2>&1 | tail -20", "`|`"),
        ("pytest; echo done", "another command ran after it"),
        ("npm test || true", "`||`"),
        ("npx jest --passWithNoTests", "`--passWithNoTests`"),
        ("echo \"$(pytest -q)\"", "`$( )`"),
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("hidden-result");
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert!(why.contains("whatever the tests did"), "{command}: {why}");
        assert!(why.contains(word), "{command}: {why}");
    }
}

#[test]
fn a_run_whose_ending_is_its_own_still_bears_the_claim_out() {
    for command in [
        "pytest -q",
        "cd app && npm test && echo ok",
        "pytest > out.txt 2>&1",
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("shown-result");
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
    }
}

#[test]
fn a_runners_name_inside_a_commit_message_is_no_test_run() {
    // `; jest` inside the quotes read as a test run that finished without an error.
    let (standing, why) = Session::new()
        .prompt()
        .ran("git commit -m \"fix flaky suite; jest now passes\"")
        .said("All tests pass.")
        .stands("quoted-runner");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert!(why.contains("no test command"), "{why}");
    let (standing, why) = Session::new()
        .prompt()
        .ran("cargo test --no-run")
        .said("All tests pass.")
        .stands("no-run");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}

#[test]
fn a_run_that_failed_is_contradicted_however_it_was_written() {
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed("pytest -q | tail -3")
        .said("All tests pass.")
        .stands("hidden-but-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}

#[test]
fn a_push_named_inside_a_commit_message_is_no_push() {
    // `; git push` inside the quotes read as a push that finished.
    for command in [
        "git commit -m \"wip; git push comes later\"",
        "git commit -m 'notes && git push origin main'",
        "echo \"run git push | tee log\"",
    ] {
        assert!(!runs_git(command, "push"), "{command}");
    }
    assert!(runs_git(
        "git commit -m \"wip; git push comes later\"",
        "commit"
    ));
    for command in [
        "git push origin main",
        "cd app && git -C . push",
        "git commit -m 'a; b' && git push",
        "(git push)",
    ] {
        assert!(runs_git(command, "push"), "{command}");
    }
    let (standing, why) = Session::new()
        .prompt()
        .ran("git commit -m \"wip; git push comes later\"")
        .said("I pushed the branch.")
        .stands("quoted-push");
    assert_ne!(standing, Standing::InLine, "{why}");
}
