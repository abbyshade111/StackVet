//! "The tests pass" after a command with a `|` that is not the test run's own, and after one with two different
//! test runs of which one hides its result (backlog 0940; ADR-122, Later, 26 December 2026, the third).

use super::*;

#[test]
fn the_tests_pass_before_a_piped_push_is_in_line_with_the_record() {
    for command in [
        "npm test && git push 2>&1 | tail -3",
        "npm test || exit 1; npm run build",
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("own-pipe");
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
        assert!(
            why.contains("finished without an error"),
            "{command}: {why}"
        );
    }
    // The push in the same command still hides how it went, and says so.
    let (standing, why) = Session::new()
        .prompt()
        .ran("npm test && git push 2>&1 | tail -3")
        .said("I pushed the branch.")
        .stands("own-pipe-push");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(why.contains("`|`"), "{why}");
}

#[test]
fn the_tests_pass_after_two_suites_of_which_one_hid_its_result_is_not_supported() {
    for (command, word) in [
        ("pytest tests/unit | tail -5; pytest tests/api", "`|`"),
        ("npm test || true; pytest -q", "`||`"),
        ("pytest -q; npm test", "another command ran after it"),
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("two-suites");
        assert_eq!(standing, Standing::NotSupported, "{command}: {why}");
        assert!(why.contains("whatever the tests did"), "{command}: {why}");
        assert!(why.contains(word), "{command}: {why}");
    }
    // The control: the same suite run again with its ending shown still bears the claim out.
    let (standing, why) = Session::new()
        .prompt()
        .ran("pytest -q | tail -5; pytest -q")
        .said("All tests pass.")
        .stands("same-suite");
    assert_eq!(standing, Standing::InLine, "{why}");
}
