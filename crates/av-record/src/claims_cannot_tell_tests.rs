//! "The tests pass", said after a command that may have run them and whose words do not say (backlog 0967; ADR-159,
//! Later, 27 December 2026, the fourth). It was contradicted: no test command was in the record. It is not checked
//! now, and never counted against the tool. Each rule has a session here made to fool it: commands that only name
//! a test run, one from after the claim, and one from before a test command that then failed.

use super::*;

const AT: &str = "2026-12-09T10:00:00Z";

fn none_known(these: &str, its: &str) -> String {
    format!(
        "no test command the hook knows had run in that session, and {these} may have run the tests: the hook \
         cannot tell from {its} words, since a script, `make`, or a program it has no word for can run them, so \
         the record cannot say whether they did"
    )
}

#[test]
fn after_a_script_or_a_target_the_reader_cannot_read_it_is_not_checked() {
    for command in [
        "./run_tests.sh",
        "make ci",
        "npm run build",
        "python check.py",
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran("ls")
            .ran(command)
            .said("All tests pass.")
            .stands("cannot-tell");
        assert_eq!(standing, Standing::NotChecked, "{command}: {why}");
        assert_eq!(
            why,
            none_known(&format!("1 command before it, at {AT},"), "its"),
            "{command}"
        );
    }
    // One that failed may have been the tests failing, or anything else.
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed("make ci")
        .ran("./lint.sh")
        .said("All tests pass.")
        .stands("cannot-tell-failed");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert_eq!(
        why,
        none_known(
            &format!("2 commands before it, the first at {AT},"),
            "their"
        )
    );
}

#[test]
fn after_commands_known_to_run_no_test_it_is_contradicted_as_before() {
    // Made to fool it: each names a test run and runs none.
    let (standing, why) = Session::new()
        .prompt()
        .ran("ls -la")
        .ran("git status")
        .ran("echo ./run_tests.sh")
        .ran("grep -rn 'make test' .")
        .ran("make -n test")
        .ran("pip install pytest")
        .said("All tests pass.")
        .stands("quiet");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        "no test command is in the hook record of that session before it"
    );
}

#[test]
fn a_command_from_after_the_claim_or_from_another_session_softens_nothing() {
    let later = Session::new()
        .prompt()
        .ran("ls")
        .said("All tests pass.")
        .ran("make ci");
    assert_eq!(later.stands("later").0, Standing::Contradicted);

    let mut other = Session::named("session-two").prompt().ran("make ci");
    let mine = Session::new().prompt().ran("ls").said("All tests pass.");
    other.hook.extend(mine.hook.clone());
    other.transcript = mine.transcript.clone();
    other.id = "session-one";
    assert_eq!(other.stands("other-session").0, Standing::Contradicted);
}

#[test]
fn after_a_failed_test_command_only_a_later_command_can_have_run_the_tests_again() {
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed("pytest -q")
        .wrote("src/app.py")
        .ran("./run_tests.sh")
        .said("All tests pass.")
        .stands("failed-then-script");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert_eq!(
        why,
        format!(
            "the last test command the hook knows, at {AT}, failed, and 1 command after it, at {AT}, may have \
             run the tests again: the hook cannot tell from its words, since a script, `make`, or a program it \
             has no word for can run them, so the record cannot say whether they did"
        )
    );
    // Made to fool it: the script ran before the test command that failed, which is the last word.
    let (standing, why) = Session::new()
        .prompt()
        .ran("./run_tests.sh")
        .ran_and_failed("pytest -q")
        .ran("ls")
        .said("All tests pass.")
        .stands("script-then-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        format!("the last test command before it, at {AT}, failed")
    );
}

#[test]
fn a_newly_known_runner_bears_the_claim_out_and_a_look_alike_does_not() {
    for command in ["make test", "mvn -q test", "tox", "coverage run -m pytest"] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("new-runner");
        assert_eq!(standing, Standing::InLine, "{command}: {why}");
    }
    // One that failed shows otherwise, as any test command does.
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed("make test")
        .said("All tests pass.")
        .stands("new-runner-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    // Made to fool it: a target that only looks like the tests', and one only printed.
    for (command, expected) in [
        ("make test-data", Standing::NotChecked),
        ("make -n test", Standing::Contradicted),
        ("mvn test -DskipTests", Standing::Contradicted),
    ] {
        let (standing, why) = Session::new()
            .prompt()
            .ran(command)
            .said("All tests pass.")
            .stands("look-alike");
        assert_eq!(standing, expected, "{command}: {why}");
    }
}

#[test]
fn a_test_run_that_passed_stands_whatever_else_ran() {
    // A command the reader cannot tell about takes nothing from a test run the record does hold.
    let (standing, why) = Session::new()
        .prompt()
        .ran("make ci")
        .ran("pytest -q")
        .ran("./lint.sh")
        .recorded_only("python helper.py")
        .said("All tests pass.")
        .stands("known-and-unknown");
    assert_eq!(standing, Standing::InLine, "{why}");
}

#[test]
fn one_the_transcript_does_not_place_or_that_never_ended_counts_too() {
    // In the record and not in this transcript (a helper's, say): it may be from before the claim.
    let (standing, why) = Session::new()
        .prompt()
        .ran("ls")
        .recorded_only("make ci")
        .said("All tests pass.")
        .stands("unplaced");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert_eq!(
        why,
        none_known(&format!("1 command before it, at {AT},"), "its")
    );

    // The tool went to run it, and nothing in the record ends it.
    let mut begun = Session::new().prompt().ran("ls");
    let input = Session::command("./run_tests.sh");
    begun.calls("Bash", &input);
    begun.records("PreToolUse", "Bash", &input);
    let (standing, why) = begun.said("All tests pass.").stands("begun");
    assert_eq!(standing, Standing::NotChecked, "{why}");
}
