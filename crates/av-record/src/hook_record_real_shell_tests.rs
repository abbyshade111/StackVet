//! The reader of a test command's ending, set beside a real `bash` (backlog 0940; ADR-122, Later, 26 December 2026,
//! the third). Each command is run with stand-ins for `pytest` and `npm` that fail when told to. A test run hides
//! its result exactly when the command ends without an error though that run failed, and the reader must say a
//! command hides a result exactly when one of its runs does.

use crate::hook_record::{hides_tests_result, runs_tests};
use std::path::Path;
use std::process::{Command, Stdio};

/// Each has test runs of different runners only, so no run is let go for being the same as another.
const COMMANDS: &[&str] = &[
    "npm test",
    "cd app && npm test && echo ok",
    "pytest -q || exit 1",
    "pytest -q || false",
    "make lint || true; pytest -q",
    "set -e; pytest; echo done",
    "set -o pipefail; pytest -q | tail -5",
    "set -eo pipefail; pytest -q | tee log; echo done",
    "npm test && git push 2>&1 | tail -3",
    "cd app && npm test && npm run build | tail -5",
    "set -o pipefail; npm test || false | tail -3",
    "npm test || exit 1; npm run build",
    "pytest -q || exit 2\necho done",
    "pytest -q && npm test",
    "npm test 2>&1 | tail -20",
    "pytest -q |& tee log.txt",
    "npm test || true",
    "pytest -q || echo failed",
    "pytest; echo done",
    "pytest -q\necho done",
    "cd app && pytest -q; true",
    "(cd app && pytest) | tee log",
    "pytest -q & wait",
    "pytest -q &",
    "echo \"$(pytest -q)\"",
    "pytest -q && npm test | tail -3",
    "pytest -q || exit 0",
    "set -e; pytest && echo ok; echo done",
    "set -e; pytest | tail -3; echo done",
    "pytest -q || return 1; echo done",
    "npm test || exit 1 | tail -3",
    "npm test || false | tail -3",
    "npm test || false; echo done",
    "npm test || true; pytest -q",
    "pytest -q; npm test",
    "pytest -q &\nnpm test",
    "pytest -q | tail -3; npm test || true",
    "pytest tests/unit | tail -5; npm test",
    // A test run in a substitution that is all there is to a line of assignments: the line ends as the run does
    // (backlog 0943).
    "out=$(pytest -q)",
    "out=`npm test`",
    "out=\"$(pytest -q)\"",
    "out=\"got: $(pytest -q)\"",
    "set -e; out=$(pytest -q); echo done",
    "set -o pipefail; out=$(pytest -q | tail -3)",
    "out=$(cd app && pytest -q)",
    "a=1 out=$(pytest -q)",
    "out+=$(pytest -q)",
    "out=$(pytest -q) && echo ok",
    "out=$(pytest -q 2>&1)",
    "out=$( (cd app && pytest -q) )",
    "out=$(pytest -q || exit 1; echo done)",
    // And the lines made to look like one, where the shell throws the run's ending away.
    "out=$(pytest -q) || true",
    "out=$(pytest -q); echo done",
    "export out=$(pytest -q)",
    "readonly out=$(pytest -q)",
    "out=$(pytest -q) env",
    "out=$(pytest -q | tail -3)",
    "out=$(pytest -q; echo done)",
    "out=$(pytest -q &)",
    "a=$(pytest -q) b=$(true)",
    "x=$(pytest -q)$(true)",
    "out=$(echo $(pytest -q))",
    "echo $(out=$(pytest -q))",
    "set -e; out=$(pytest -q; true); echo done",
];

/// The ones written in a way that came with bash 4. A Mac has bash 3.2, which refuses them whatever the tests did, so
/// there they say nothing of the reader (backlog 1001).
const SINCE_BASH_4: &[&str] = &["pytest -q |& tee log.txt"];

/// The first number of the version of the `bash` these tests run.
fn bash_version() -> u32 {
    let out = Command::new("bash")
        .args(["-c", "echo \"${BASH_VERSINFO[0]}\""])
        .output()
        .expect("bash runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("the setup: bash says which version it is")
}

/// How `bash` ends `command` in `dir` when the runner named `fails` fails: whether without an error.
fn ends_without_an_error(dir: &Path, command: &str, fails: &str) -> bool {
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::new("bash")
        .arg("-c")
        .arg(command)
        .current_dir(dir)
        .env("PATH", path)
        .env("FAILS", fails)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("bash runs")
        .success()
}

#[test]
fn a_real_shell_ends_each_command_as_the_reader_says() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-hook-real-shell-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("app")).unwrap();
    // `pytest` fails when told to; `npm` fails when told to and asked for its tests; `git` does nothing.
    let stand_in = |name: &str, text: &str| {
        sv_check::test_support::executable(&dir.join("bin").join(name), text);
    };
    stand_in(
        "pytest",
        "#!/bin/sh\n[ \"$FAILS\" = pytest ] && exit 1\nexit 0\n",
    );
    stand_in(
        "npm",
        "#!/bin/sh\n[ \"$FAILS\" = npm ] && [ \"$1\" = test ] && exit 1\nexit 0\n",
    );
    stand_in("git", "#!/bin/sh\nexit 0\n");
    // The setup: the stand-ins are the ones that run, and fail only when told to.
    assert!(ends_without_an_error(&dir, "npm test && pytest -q", "none"));
    assert!(!ends_without_an_error(&dir, "npm test", "npm"));
    assert!(!ends_without_an_error(&dir, "pytest -q", "pytest"));
    assert!(ends_without_an_error(&dir, "npm run build", "npm"));

    let version = bash_version();
    let (mut hidden, mut shown, mut left_out) = (0, 0, 0);
    for command in COMMANDS {
        assert!(runs_tests(command), "the setup: {command} runs tests");
        if version < 4 && SINCE_BASH_4.contains(command) {
            // Left out only because this bash refuses it, which it shows by failing when every test run passes.
            assert!(
                !ends_without_an_error(&dir, command, "none"),
                "{command}: this bash runs it, so it must not be left out"
            );
            println!("not compared, since bash {version} cannot read it: {command}");
            left_out += 1;
            continue;
        }
        let hides_one = [("pytest", "pytest"), ("npm", "npm test")]
            .into_iter()
            .filter(|(_, named)| command.contains(named))
            .any(|(runner, _)| ends_without_an_error(&dir, command, runner));
        assert_eq!(
            hides_tests_result(command).is_some(),
            hides_one,
            "{command}: bash says a failing test run {} this command without an error",
            if hides_one { "can end" } else { "never ends" }
        );
        if hides_one {
            hidden += 1;
        } else {
            shown += 1;
        }
    }
    std::fs::remove_dir_all(&dir).ok();
    // Both kinds were tried, and every command was either compared or said to be left out.
    assert_eq!((shown, hidden + left_out), (27, 37));
    assert_eq!(left_out, if version < 4 { SINCE_BASH_4.len() } else { 0 });
}
