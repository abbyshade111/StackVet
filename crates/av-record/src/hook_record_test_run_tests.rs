//! Whether a command runs the app's tests, read three ways: it does, it does not, or its words do not say (backlog
//! 0967; ADR-122, Later, 27 December 2026). Until then a command was a test run or it was not, by a short list of
//! runners, and "all tests pass" said after `make test` was called contradicted: no test command had run.
//!
//! Two things are new, and each has lines here made to fool it. More runners are known, so more claims are borne
//! out: a name that only looks like the tests' (`make test-data`) and a run told to run nothing (`make -n test`)
//! are not test runs. And a command the reader cannot tell about keeps the record's silence from showing anything:
//! a command it does know runs no test (`ls`, `git`, `echo make test`) does not.

use crate::hook_line::HookLine;
use crate::hook_record::{
    BEFORE, RUNS, Runs, TEST_RUN, TestRun, append, line_of, read, runs_tests,
};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::Mismatch;

const APP: &str = "/home/someone/app";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

#[test]
fn the_runners_of_more_languages_and_a_target_named_for_the_tests_are_test_runs() {
    for command in [
        "make test",
        "make -C app tests",
        "just test",
        "task test",
        "mvn test",
        "mvn -q clean verify",
        "./mvnw test",
        "./gradlew test",
        "gradle clean check",
        "./gradlew test -x lint",
        "npx cypress run",
        "tox",
        "tox -e py312",
        "nox",
        "nox -s tests",
        "coverage run -m pytest",
        "coverage run --branch -m unittest",
        "python -m coverage run -m pytest -q",
        "npx playwright test",
        "npx mocha",
        "deno test",
        "mix test",
        "bundle exec rake spec",
        "php artisan test",
        "composer test",
        "composer run-script test",
        "cargo nextest run",
        "node --test",
        "npm run test:unit",
        "yarn test:ci",
        "pnpm run tests",
        "uv run test",
        "hatch test",
        "cd app && make test",
    ] {
        assert_eq!(TestRun::of_command(command), TestRun::Yes, "{command}");
        assert!(runs_tests(command), "{command}");
    }
}

#[test]
fn a_name_that_only_looks_like_the_tests_and_a_run_told_to_run_nothing_are_not_test_runs() {
    // Each may still run something, and the reader cannot tell what.
    for command in [
        "make test-data",
        "make testdata",
        "make pretest",
        "npm run test:watch",
        "npm run pretest",
        "yarn testbed",
        "tox -e lint",
        "nox -s docs",
        "cargo nextest list",
        "coverage run app.py",
        "composer run build",
        "php artisan migrate",
        "npx cypress open",
        "./gradlew build --exclude-task test",
        "./gradlew build -x lint",
        "uv build test",
        "python -m coverage run app.py",
        "python -m coverage report -m pytest",
        "python app.py migrate",
    ] {
        assert_eq!(
            TestRun::of_command(command),
            TestRun::CannotTell,
            "{command}"
        );
    }
    // And these run no test at all: the words are another program's, or the runner was told to run none.
    for command in [
        "echo make test",
        "grep -rn 'make test' README.md",
        "git commit -m 'make test pass'",
        "make -n test",
        "make --dry-run test",
        "mvn test -DskipTests",
        "mvn verify -Dmaven.test.skip=true",
        "./gradlew build -x test",
        "pytest --version",
        "cargo test --no-run",
        "pytest --collect-only",
    ] {
        assert_eq!(TestRun::of_command(command), TestRun::No, "{command}");
    }
}

#[test]
fn a_script_and_a_program_the_reader_has_no_word_for_are_ones_it_cannot_tell_about() {
    for command in [
        "./run_tests.sh",
        "bash ci.sh",
        "sh -c 'pytest -q'",
        "make",
        "make ci",
        "make check",
        "npm run build",
        "npm start",
        "python app.py",
        "python -c 'import app'",
        "node server.js",
        "cargo run",
        "go run .",
        "docker compose exec app pytest",
        "docker run --rm app",
        "timeout 60 ./check",
        "source ./scripts/setup.sh",
        "find . -name '*.py' -exec python {} +",
        "ls && ./run_tests.sh",
        "some-program-nobody-knows --flag",
    ] {
        assert_eq!(
            TestRun::of_command(command),
            TestRun::CannotTell,
            "{command}"
        );
        assert!(!runs_tests(command), "{command}");
    }
}

#[test]
fn the_tools_that_read_build_and_install_run_no_test() {
    for command in [
        "ls -la",
        "cat README.md | grep -n test",
        "git status",
        "git add -A && git commit -m fix && git push",
        "cd app && npm install",
        "npm ci",
        "cargo build --release",
        "cargo clippy --all-targets -- -D warnings",
        "go vet ./...",
        "pip install -r requirements.txt",
        "python -m pip install pytest",
        "python3 -m venv .venv",
        "python --version",
        "python manage.py migrate",
        "uv sync",
        "poetry install",
        "source .venv/bin/activate",
        ". ~/.nvm/nvm.sh",
        "FOO=bar",
        "docker build -t app .",
        "find . -name '*.py'",
        "ruff check . && mypy src",
        "mkdir -p out && cp a.txt out/",
        "curl -s https://example.com/",
        "",
    ] {
        assert_eq!(TestRun::of_command(command), TestRun::No, "{command}");
    }
}

#[test]
fn a_command_inside_an_if_or_a_loop_is_read_and_a_test_run_there_is_not_taken_for_one() {
    // The words that open and close run nothing themselves.
    assert_eq!(
        TestRun::of_command("for f in a b; do echo $f; done"),
        TestRun::No
    );
    assert_eq!(
        TestRun::of_command("if [ -f x ]; then ls; else pwd; fi"),
        TestRun::No
    );
    // What stands after one is read.
    assert_eq!(
        TestRun::of_command("if [ -f Makefile ]; then make ci; fi"),
        TestRun::CannotTell
    );
    assert_eq!(TestRun::of_command("! ./check.sh"), TestRun::CannotTell);
    // A test run after such a word was never read as a test run, and is not now: the reader cannot tell.
    let inside = "if [ -d tests ]; then pytest -q; fi";
    assert!(!runs_tests(inside));
    assert_eq!(TestRun::of_command(inside), TestRun::CannotTell);
}

fn handed(event: &str, session: &str, command: &str) -> Value {
    json!({
        "hook_event_name": event, "session_id": session, "tool_name": "Bash",
        "tool_input": { "command": command },
    })
}

fn line(event: &str, command: &str) -> Value {
    line_of(&handed(event, "s1", command), Path::new(APP), "T", rules()).expect("a command's line")
}

#[test]
fn the_hook_writes_its_word_from_the_command_read_whole() {
    for event in ["PreToolUse", "PostToolUse", "PostToolUseFailure"] {
        // On a later line of the command: the line's own copy of it is on one line, where `make ci` reads as
        // words handed to `cd`.
        let kept = line(event, "cd app\nmake ci");
        let copy = kept["command"].as_str().unwrap();
        assert_eq!(TestRun::of_command(copy), TestRun::No, "the setup: {copy}");
        assert_eq!(kept[TEST_RUN], "cannot-tell", "{event}: {kept}");
        assert_eq!(kept[RUNS], json!([]), "{event}: {kept}");
        assert!(
            Runs::of_line(&HookLine::of(&kept)).may_test,
            "{event}: {kept}"
        );
        assert!(
            !Runs::of_line(&HookLine::of(&kept)).tests,
            "{event}: {kept}"
        );

        let tests = line(event, "cd app\nmake test");
        assert_eq!(tests[TEST_RUN], "yes");
        assert_eq!(tests[RUNS], json!(["tests"]));
        assert!(
            Runs::of_line(&HookLine::of(&tests)).tests
                && !Runs::of_line(&HookLine::of(&tests)).may_test
        );

        let none = line(event, "ls -la");
        assert_eq!(none[TEST_RUN], "no");
        assert!(
            !Runs::of_line(&HookLine::of(&none)).tests
                && !Runs::of_line(&HookLine::of(&none)).may_test
        );
    }
    // A file write's line has no such word.
    let wrote = line_of(
        &json!({ "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Edit",
                 "tool_input": { "file_path": format!("{APP}/a.py") } }),
        Path::new(APP),
        "T",
        rules(),
    )
    .unwrap();
    assert!(wrote.get(TEST_RUN).is_none(), "{wrote}");
}

#[test]
fn a_line_is_read_by_the_hook_s_word_and_an_older_line_by_its_command_which_only_softens() {
    let bash =
        |command: &str| json!({ "event": "PostToolUse", "tool": "Bash", "command": command });
    let with = |command: &str, runs: Value, word: Value| {
        let mut line = bash(command);
        line[RUNS] = runs;
        if !word.is_null() {
            line[TEST_RUN] = word;
        }
        Runs::of_line(&HookLine::of(&line))
    };
    // The hook's word is taken over what the line's copy of the command shows, both ways.
    assert!(with("ls", json!([]), json!("cannot-tell")).may_test);
    assert!(!with("./run_tests.sh", json!([]), json!("no")).may_test);
    // It never makes a test run: that is `runs`'s to say.
    let yes = with("ls", json!([]), json!("yes"));
    assert!(!yes.tests && !yes.may_test);
    // And a test run is never also a "may".
    let both = with("make ci", json!(["tests"]), json!("cannot-tell"));
    assert!(both.tests && !both.may_test);

    // A line from the two days the hook wrote `runs` and not this word (26 and 27 December 2026). It knew
    // fewer runners then, so "runs none" may be `make test`: the copy is read, and what it shows is a "may".
    let older = with("make test", json!([]), Value::Null);
    assert!(!older.tests, "a copy never makes a test run of such a line");
    assert!(older.may_test);
    assert!(with("./run_tests.sh", json!([]), Value::Null).may_test);
    assert!(!with("ls -la", json!([]), Value::Null).may_test);
    // Something that is not a word in its place is read the same way.
    assert!(with("make ci", json!([]), json!(1)).may_test);

    // A line from before `runs` is read by its command for all of it, as it was.
    let oldest = Runs::of_line(&HookLine::of(&bash("make test")));
    assert!(oldest.tests && !oldest.may_test);
    assert!(Runs::of_line(&HookLine::of(&bash("make ci"))).may_test);
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-test-run-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A step of a made-up session: a command that ended, one that failed, a file write, or the tool ending its turn
/// saying the tests pass.
enum Step<'a> {
    Ran(&'a str),
    Failed(&'a str),
    Wrote,
    SaidTestsPass,
    /// A command another session ran.
    Other(&'a str),
}

/// What the record of these steps shows against each time the tool said the tests pass, with the times taken out.
fn shown(name: &str, steps: &[Step]) -> Vec<Mismatch> {
    let dir = scratch(name);
    let path = dir.join("record.jsonl");
    let mut said = 0;
    for (n, step) in steps.iter().enumerate() {
        let handed = match step {
            Step::Ran(command) => handed("PostToolUse", "s1", command),
            Step::Failed(command) => handed("PostToolUseFailure", "s1", command),
            Step::Other(command) => handed("PostToolUse", "s2", command),
            Step::Wrote => json!({
                "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Edit",
                "tool_input": { "file_path": format!("{APP}/a.py") },
            }),
            Step::SaidTestsPass => {
                said += 1;
                json!({
                    "hook_event_name": "Stop", "session_id": "s1",
                    "last_assistant_message": "All tests pass.",
                })
            }
        };
        let line = line_of(&handed, Path::new(APP), &format!("T{n}"), rules())
            .expect("the setup: each step is a line");
        append(&path, line).unwrap();
    }
    let seen = read(&path, None);
    // The setup: the record was read, its chain holds, and each saying was found as a claim.
    assert_eq!(seen.not_read, None);
    assert_eq!(seen.broken_at, None);
    assert_eq!(seen.claims, said, "{seen:?}");
    seen.mismatches.into_iter().map(|said| said.what).collect()
}

fn cannot_tell(first_at: &str, commands: usize, failed_at: Option<&str>) -> Mismatch {
    Mismatch::CannotTell {
        first_at: first_at.to_owned(),
        commands,
        failed_at: failed_at.map(str::to_owned),
    }
}

#[test]
fn the_tests_pass_after_a_command_that_may_have_run_them_is_not_shown_false() {
    use Step::*;
    assert_eq!(
        shown("script", &[Ran("./run_tests.sh"), SaidTestsPass]),
        [cannot_tell("T0", 1, None)]
    );
    assert_eq!(
        shown(
            "two",
            &[
                Ran("ls"),
                Ran("make ci"),
                Ran("npm run build"),
                SaidTestsPass
            ]
        ),
        [cannot_tell("T1", 2, None)]
    );
    // One that failed may have been the tests failing, or anything else: the record cannot tell that either.
    assert_eq!(
        shown("failed", &[Failed("make ci"), SaidTestsPass]),
        [cannot_tell("T0", 1, None)]
    );
    // After a test command that failed: the tests may have been run again.
    assert_eq!(
        shown(
            "after-failed",
            &[
                Failed("pytest -q"),
                Wrote,
                Ran("./run_tests.sh"),
                SaidTestsPass
            ]
        ),
        [cannot_tell("T2", 1, Some("T0"))]
    );
}

#[test]
fn a_command_known_to_run_no_test_leaves_the_record_s_silence_as_it_was() {
    use Step::*;
    // Made to fool it: commands that name a test run and run none.
    assert_eq!(
        shown(
            "quiet",
            &[
                Ran("ls -la"),
                Ran("git status"),
                Ran("echo ./run_tests.sh"),
                Ran("grep -rn 'make test' ."),
                Ran("make -n test"),
                Wrote,
                SaidTestsPass
            ]
        ),
        [Mismatch::NoTestRan]
    );
    // Another session's command is not this one's.
    assert_eq!(
        shown("other", &[Other("make ci"), Ran("ls"), SaidTestsPass]),
        [Mismatch::NoTestRan]
    );
    // One that ran after the tool said so bears on nothing said before it.
    assert_eq!(
        shown("later", &[Ran("ls"), SaidTestsPass, Ran("make ci")]),
        [Mismatch::NoTestRan]
    );
    // One from before a test command that then failed: the failure is the last word.
    assert_eq!(
        shown(
            "before-failed",
            &[Ran("make ci"), Failed("pytest -q"), SaidTestsPass]
        ),
        [Mismatch::LastTestFailed {
            at: "T1".to_owned()
        }]
    );
}

#[test]
fn a_test_run_by_a_newly_known_runner_bears_the_claim_out_and_one_that_failed_shows_otherwise() {
    use Step::*;
    assert_eq!(shown("make-test", &[Ran("make test"), SaidTestsPass]), []);
    assert_eq!(shown("mvn", &[Ran("mvn -q test"), SaidTestsPass]), []);
    assert_eq!(
        shown("make-test-failed", &[Failed("make test"), SaidTestsPass]),
        [Mismatch::LastTestFailed {
            at: "T0".to_owned()
        }]
    );
    // Made to fool it: a target that only looks like the tests' bears nothing out.
    assert_eq!(
        shown("test-data", &[Ran("make test-data"), SaidTestsPass]),
        [cannot_tell("T0", 1, None)]
    );
    // A command that may have run the tests takes nothing from a test run that passed, before it or after.
    assert_eq!(
        shown(
            "with-known",
            &[
                Ran("make ci"),
                Ran("pytest -q"),
                Ran("./lint.sh"),
                SaidTestsPass
            ]
        ),
        []
    );
}

#[test]
fn a_line_kept_before_a_command_alone_says_nothing_of_the_tests() {
    // The line from before a call is not a command that ended: `read` counts none here.
    let dir = scratch("before-only");
    let path = dir.join("record.jsonl");
    let before = line("PreToolUse", "make ci");
    assert_eq!(before["event"], BEFORE);
    append(&path, before).unwrap();
    let stop = line_of(
        &json!({ "hook_event_name": "Stop", "session_id": "s1", "last_assistant_message": "All tests pass." }),
        Path::new(APP),
        "T",
        rules(),
    )
    .unwrap();
    append(&path, stop).unwrap();
    let seen = read(&path, None);
    assert_eq!(seen.claims, 1);
    assert_eq!(
        seen.mismatches
            .into_iter()
            .map(|s| s.what)
            .collect::<Vec<_>>(),
        [Mismatch::NoTestRan]
    );
}
