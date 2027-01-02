//! A test run, or a push, inside `$( )` or backticks that is all there is to a line of assignments shows its ending:
//! the shell ends `out=$(pytest -q)` as `pytest` ended (backlog 0943; ADR-122, Later, 26 December 2026, the fifth).
//! Until then every run inside a substitution was read as hidden. The lines made to look like such an assignment,
//! where the shell does throw the ending away, are still read as hidden; `hook_record_real_shell_tests.rs` sets both
//! kinds beside a real `bash`.

use crate::hook_record::{Hides, hides_git_result, hides_tests_result, line_of, runs_tests};
use serde_json::{Value, json};
use std::path::Path;

fn line(command: &str) -> Value {
    let handed = json!({ "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Bash",
                         "tool_input": { "command": command } });
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    line_of(&handed, Path::new("/home/someone/app"), "T1", rules).expect("a line")
}

#[test]
fn a_test_run_that_is_all_a_line_of_assignments_holds_shows_its_ending() {
    for command in [
        "out=$(pytest -q)",
        "out=`npm test`",
        "out=\"$(pytest -q)\"",
        "out=\"got: $(pytest -q)\"",
        "a=1 out=$(pytest -q)",
        "out+=$(pytest -q)",
        "_out2=$(pytest -q 2>&1)",
        "out=$(cd app && pytest -q)",
        "out=$( (cd app && pytest -q) )",
        // What follows the assignment is read as it is after any command.
        "out=$(pytest -q) && echo ok",
        "set -e; out=$(pytest -q); echo done",
        "out=$(pytest -q) || exit 1",
        // And what follows the run inside the substitution, to the substitution's end.
        "set -o pipefail; out=$(pytest -q | tail -3)",
        "out=$(pytest -q || exit 1; echo done)",
    ] {
        assert!(runs_tests(command), "the setup: {command}");
        assert_eq!(hides_tests_result(command), None, "{command}");
        assert!(line(command).get("hides_result").is_none(), "{command}");
    }
}

/// Made to fool it: each looks like an assignment from a test run, and the shell ends each without an error whatever
/// the tests did.
#[test]
fn a_line_made_to_look_like_such_an_assignment_still_hides_the_result() {
    for (command, why) in [
        // The command the substitution stands in is not only assignments.
        ("export out=$(pytest -q)", Hides::Substituted),
        ("readonly out=$(pytest -q)", Hides::Substituted),
        ("local out=$(pytest -q)", Hides::Substituted),
        ("declare -r out=$(pytest -q)", Hides::Substituted),
        ("out=$(pytest -q) env", Hides::Substituted),
        ("echo \"out=$(pytest -q)\"", Hides::Substituted),
        ("echo out=$(pytest -q)", Hides::Substituted),
        // Not a name the shell assigns to, so the word is a command of its own.
        ("1out=$(pytest -q)", Hides::Substituted),
        ("out-put=$(pytest -q)", Hides::Substituted),
        ("=$(pytest -q)", Hides::Substituted),
        // Two substitutions: the shell keeps the last one's ending only.
        ("a=$(pytest -q) b=$(true)", Hides::Substituted),
        ("x=$(pytest -q)$(true)", Hides::Substituted),
        // A substitution inside another, or the assignment itself inside one.
        ("out=$(echo $(pytest -q))", Hides::Substituted),
        ("echo $(out=$(pytest -q))", Hides::Substituted),
        // The run is not the substitution's last word on how it ended.
        ("out=$(pytest -q &)", Hides::Substituted),
        // A substitution left unfinished, so the first command that nothing joins to a next is in another one:
        // the commands walked must be the run's own substitution and no more.
        ("out=$(pytest -q &&) && c=$(true)", Hides::Substituted),
        ("out=$(pytest -q | tail -3)", Hides::Piped),
        ("out=$(pytest -q; echo done)", Hides::Followed),
        ("out=$(pytest -q || true)", Hides::OrElse),
        // A `set -e` written outside does not hold inside a substitution.
        ("set -e; out=$(pytest -q; true); echo done", Hides::Followed),
        // What follows the assignment.
        ("out=$(pytest -q) || true", Hides::OrElse),
        ("out=$(pytest -q); echo done", Hides::Followed),
        ("out=$(pytest -q) | tail -3", Hides::Piped),
        ("out=$(pytest -q) &", Hides::Background),
        // And the option that passes with no tests is said before anything else, as outside a substitution.
        ("out=$(npx jest --passWithNoTests)", Hides::PassWithNoTests),
    ] {
        assert!(runs_tests(command), "the setup: {command}");
        assert_eq!(hides_tests_result(command), Some(why), "{command}");
        assert_eq!(
            line(command)["hides_result"],
            json!(why.word()),
            "{command}"
        );
    }
}

/// Three forms a real `bash` ends as the test run did, and the reader still calls hidden: it errs on the careful
/// side. They are here so a change that reads one of them rightly is seen to, and one that reads the forms above
/// wrongly is not excused by them.
#[test]
fn three_forms_the_shell_shows_are_still_read_as_hidden_on_the_careful_side() {
    for command in [
        // The last of two substitutions: its ending is the line's.
        "a=$(true) b=$(pytest -q)",
        // An array's assignment.
        "a=($(pytest -q))",
        // A `set -e` written inside the substitution.
        "out=$(set -e; pytest -q; true)",
    ] {
        assert!(runs_tests(command), "the setup: {command}");
        assert!(hides_tests_result(command).is_some(), "{command}");
    }
}

#[test]
fn a_push_that_is_all_a_line_of_assignments_holds_shows_its_ending_too() {
    for command in [
        "out=$(git push origin main)",
        "out=`git push origin main 2>&1`",
        "out=$(git push origin main) && echo pushed",
    ] {
        assert_eq!(hides_git_result(command, "push"), None, "{command}");
        assert!(line(command).get("hides_push").is_none(), "{command}");
    }
    // A commit is read by the same rule.
    assert_eq!(hides_git_result("out=$(git commit -m fix)", "commit"), None);
    assert_eq!(
        hides_git_result("export out=$(git commit -m fix)", "commit"),
        Some(Hides::Substituted)
    );
    for (command, why) in [
        ("echo \"$(git push origin main)\"", Hides::Substituted),
        ("export out=$(git push origin main)", Hides::Substituted),
        ("out=$(git push origin main) || true", Hides::OrElse),
        ("out=$(git push origin main 2>&1 | tail -3)", Hides::Piped),
        ("out=$(git push origin main); echo done", Hides::Followed),
    ] {
        assert_eq!(hides_git_result(command, "push"), Some(why), "{command}");
        assert_eq!(line(command)["hides_push"], json!(why.word()), "{command}");
    }
}
