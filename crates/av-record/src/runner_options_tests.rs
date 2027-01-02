//! A runner told by its own options to run nothing, or to end without an error whatever its tests did (backlog 1081).
//! What each option does was tried with the real programs, and one failing test; the record's entry names them.

use crate::hook_line::HookLine;
use crate::hook_record::{Hides, TestRun, hides_tests_result, runs_tests};

#[test]
fn a_runner_told_to_run_nothing_ran_no_test() {
    for (runs, runs_none) in [
        (
            "pytest -q",
            &[
                "--collectonly",
                "--setup-plan",
                "--setup-only",
                "--fixtures",
                "--markers",
                "--cache-show",
                "-V",
            ][..],
        ),
        ("python3 -m pytest", &["--setup-plan", "--co", "-V"]),
        ("npx jest", &["--showConfig", "--clearCache", "--listTests"]),
        ("npx mocha", &["--dry-run", "-V"]),
        ("npx vitest", &["list", "-v"]),
        ("yarn vitest", &["list"]),
        ("npm test", &["-- --dry-run", "-- --listTests", "-h"]),
        ("yarn test", &["--dry-run"]),
        ("rspec", &["--dry-run", "--dry", "-v", "--init"]),
        ("bundle exec rspec", &["--dry-run"]),
        (
            "vendor/bin/phpunit",
            &[
                "--list-tests",
                "--list-suites",
                "--list-tests-xml=x.xml",
                "--list-groups",
            ],
        ),
        ("php artisan test", &["--list-tests"]),
        (
            "go test ./...",
            &["-n", "-c", "-list .", "-list=.", "--list=."],
        ),
        (
            "ctest",
            &["-N", "--show-only", "--show-only=json-v1", "--print-labels"],
        ),
        ("mvn test", &["-v", "--version"]),
        ("./gradlew test", &["--dry-run", "-m", "-v"]),
        (
            "rake test",
            &[
                "-n",
                "--dry-run",
                "--dry",
                "-P",
                "-T",
                "--tasks",
                "-D",
                "-W",
                "-V",
            ],
        ),
        ("dotnet test", &["--list-tests", "-t"]),
        ("swift test", &["list", "-l", "--list-tests"]),
        ("mix test", &["--dry-run"]),
        (
            "make test",
            &[
                "-n",
                "-kn",
                "--dry-run",
                "--dry",
                "--just-print",
                "-t",
                "--touch",
                "-q",
                "-v",
                "-h",
                "--version",
            ],
        ),
        ("just test", &["-n", "--dry-run", "--show"]),
        ("task test", &["-n", "--dry", "--summary", "--status"]),
        ("cargo test", &["--no-run", "-- --list"]),
    ] {
        assert!(runs_tests(runs), "the setup: {runs}");
        for option in runs_none {
            let line = format!("{runs} {option}");
            assert_eq!(TestRun::of_command(&line), TestRun::No, "{line}");
        }
    }
}

/// What looks like one of those and is not: the option of another runner, a value, a longer word, and one taken back.
#[test]
fn a_runner_that_runs_its_tests_is_still_one() {
    for line in [
        // `-V` says more to these, and they run the tests: read as the version until this, so that "the tests pass"
        // was called contradicted.
        "ctest -V",
        "ctest -VV",
        "ctest --output-on-failure -V",
        "mvn -V test",
        "./gradlew test -V",
        // npm keeps this one, and runs the script all the same.
        "npm test --dry-run",
        "go test -count=1 ./...",
        "go test -v ./... -args -n",
        "go test -coverprofile=c.out ./...",
        "npx mocha --dry-run=false",
        "npx jest --showConfig=false",
        "pytest -n 4",
        "pytest -m list",
        "make -C n test",
        "make -Cn test",
        "make -j4 test",
        "make -j 4 -k test",
        "make --file --dry-run test",
        "make test V=1",
        "dotnet test -- -t",
        "npx vitest run",
        "rake test --trace",
    ] {
        assert_eq!(TestRun::of_command(line), TestRun::Yes, "{line}");
    }
    // The folder is named for the tests, and the target is not: what it runs is not said.
    assert_eq!(
        TestRun::of_command("make -C tests all"),
        TestRun::CannotTell
    );
    assert_eq!(TestRun::of_command("make -C tests"), TestRun::CannotTell);
}

#[test]
fn a_runner_told_to_end_well_whatever_its_tests_did_hides_its_result() {
    for (line, hides) in [
        ("make -i test", Hides::IgnoresFailures),
        ("make -ik test", Hides::IgnoresFailures),
        ("make --ignore-errors test", Hides::IgnoresFailures),
        ("make --ign test", Hides::IgnoresFailures),
        ("make test -i", Hides::IgnoresFailures),
        ("mvn test -fn", Hides::IgnoresFailures),
        ("mvn --fail-never test", Hides::IgnoresFailures),
        (
            "mvn test -Dmaven.test.failure.ignore",
            Hides::IgnoresFailures,
        ),
        (
            "mvn test -Dmaven.test.failure.ignore=true",
            Hides::IgnoresFailures,
        ),
        ("rspec --failure-exit-code 0", Hides::IgnoresFailures),
        ("rspec --failure-exit-code=0", Hides::IgnoresFailures),
        ("npx jest --testFailureExitCode=0", Hides::IgnoresFailures),
        (
            "npm test -- --testFailureExitCode 0",
            Hides::IgnoresFailures,
        ),
        (
            "npx mocha --pass-on-failing-test-suite",
            Hides::IgnoresFailures,
        ),
        ("npm test --if-present", Hides::IfPresent),
        (
            "npm run test:unit --workspaces --if-present",
            Hides::IfPresent,
        ),
        ("npx jest --passWithNoTests", Hides::PassWithNoTests),
        (
            "npx playwright test --pass-with-no-tests",
            Hides::PassWithNoTests,
        ),
    ] {
        assert!(runs_tests(line), "the setup: {line}");
        assert_eq!(hides_tests_result(line), Some(hides), "{line}");
    }
    for line in [
        "make -k test",
        "make -Iinclude test",
        "make -C i test",
        "mvn test -Dmaven.test.failure.ignore=false",
        "mvn test -fae",
        "rspec --failure-exit-code 3",
        "npx jest --testFailureExitCode=2",
        "npx mocha --pass-on-failing-test-suite=false",
        // After the dashes it is the script's own.
        "npm test -- --if-present",
    ] {
        assert!(runs_tests(line), "the setup: {line}");
        assert_eq!(hides_tests_result(line), None, "{line}");
    }
}

/// The hook writes a word for each, and a reader takes it back; any other word is none.
#[test]
fn each_new_reason_has_a_word_of_its_own() {
    use serde_json::json;
    for hides in [Hides::IfPresent, Hides::IgnoresFailures] {
        let line = json!({ crate::hook_record::HIDES_RESULT: hides.word() });
        assert_eq!(Hides::of_line(&HookLine::of(&line)), Some(hides));
    }
    let line = json!({ crate::hook_record::HIDES_RESULT: "ignores-failure" });
    assert_eq!(Hides::of_line(&HookLine::of(&line)), None);
}

#[test]
fn a_command_after_true_or_ran_nothing() {
    use crate::claims::runs_git;
    assert_eq!(TestRun::of_command("true || pytest -q"), TestRun::No);
    assert!(!runs_git("true || git push", "push"));
    assert!(!runs_git("true || git commit -m x", "commit"));
    // The same command where it does run bears it out still.
    assert!(runs_tests("true || pytest -q; pytest -q"));
    assert_eq!(hides_tests_result("true || pytest -q; pytest -q"), None);
    assert!(runs_git("true && git push", "push"));
}
