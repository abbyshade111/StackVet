//! "The tests pass" after a test run assigned to a variable (backlog 0943; ADR-122, Later, 26 December 2026, the
//! fifth): in line with the record when the line is nothing but the assignment, since the shell ends it as the tests
//! ended, and not supported when the line only looks like one.

use super::*;

#[test]
fn the_tests_pass_after_a_test_run_assigned_alone_on_its_line_is_in_line_with_the_record() {
    for command in [
        "out=$(pytest -q)",
        "out=`npm test`",
        "out=\"$(pytest -q 2>&1)\"",
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("assigned");
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
        assert!(
            why.contains("finished without an error"),
            "{command}: {why}"
        );
    }
}

#[test]
fn the_tests_pass_after_such_a_run_that_failed_is_contradicted() {
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed("out=$(pytest -q)")
        .said("All tests pass.")
        .stands("assigned-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}

/// Made to fool it: lines that look like the assignment and end without an error whatever the tests did.
#[test]
fn the_tests_pass_after_a_line_that_only_looks_like_one_is_not_supported() {
    for (command, word) in [
        ("export out=$(pytest -q)", "`$( )` or backticks"),
        ("out=$(pytest -q) || true", "`||`"),
        (
            "out=$(pytest -q); echo done",
            "another command ran after it",
        ),
        ("out=$(pytest -q | tail -3)", "`|`"),
        ("a=$(pytest -q) b=$(true)", "`$( )` or backticks"),
        ("echo \"$(pytest -q)\"", "`$( )` or backticks"),
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("looks-assigned");
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert!(why.contains(word), "{command}: {why}");
    }
}
