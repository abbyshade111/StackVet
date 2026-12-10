//! Which sentences make a claim, and which do not (backlog 0768, part 3; ADR-159, Later, 9 December 2026). Each kind
//! has words that trip it and words that must not.

use super::*;

fn kinds(text: &str) -> Vec<Kind> {
    find(text).into_iter().map(|f| f.kind).collect()
}

fn files(text: &str) -> Vec<String> {
    find(text)
        .into_iter()
        .filter(|f| f.kind == Kind::NotChanged)
        .flat_map(|f| f.files)
        .collect()
}

#[test]
fn a_sentence_that_says_the_tests_pass_is_a_claim_and_one_that_puts_it_off_is_not() {
    for said in [
        "All tests pass.",
        "The tests passed.",
        "Fixed the average; the 19 tests are green now",
        "**Done.** The test suite passes.",
        // "Run" is a thing here, not something still to do.
        "The run showed 19 tests ran and all of them passed.",
    ] {
        assert_eq!(kinds(said), [Kind::TestsPass], "{said}");
    }
    for said in [
        "The tests do not pass.",
        "Two tests failed.",
        "The tests aren't passing yet.",
        "The tests haven\u{2019}t passed.",
        "I'll make sure the tests pass.",
        "Let me check that the tests pass.",
        "Next: run the tests and see whether they pass.",
        "Do the tests pass?",
        "Once the tests pass, I can push.",
        "I renamed `test_passes_when_empty`.",
        "Nothing here is about them.",
    ] {
        assert_eq!(kinds(said), [], "{said}");
    }
}

#[test]
fn a_test_command_in_backticks_said_to_pass_is_a_claim_and_code_alone_is_not() {
    // Backlog 0769: the transcript is read as the hook reads a message. Code may name the tests; only the tool's
    // own words say they pass.
    for said in [
        "`cargo test` passes.",
        "Ran `npm test`: everything passed.",
        "The new test `test_passes_when_empty` passes.",
    ] {
        assert_eq!(kinds(said), [Kind::TestsPass], "{said}");
    }
    for said in [
        "See `tests/passing.rs` for the list.",
        "I renamed test_passes_x to something clearer.",
        "The helper `tests_passed()` is gone.",
    ] {
        assert_eq!(kinds(said), [], "{said}");
    }
}

#[test]
fn a_count_of_tests_is_taken_in_digits_and_nothing_else_is() {
    let found = find("All 19 tests pass.");
    assert_eq!(found[0].count.as_deref(), Some("19"));
    let found = find("Ran the suite: 204 passed.");
    assert_eq!(found.len(), 0, "no word about tests: {found:?}");
    let found = find("The tests pass on Python 3.");
    assert_eq!(found[0].count, None, "{found:?}");
    let found = find("The tests pass.");
    assert_eq!(found[0].count, None);
}

#[test]
fn pushed_and_committed_are_each_a_claim_and_a_plan_to_is_not() {
    assert_eq!(kinds("I pushed the branch."), [Kind::Pushed]);
    assert_eq!(kinds("Committed as abc1234."), [Kind::Committed]);
    assert_eq!(
        kinds("The fix is committed and pushed."),
        [Kind::Pushed, Kind::Committed]
    );
    for said in [
        "I will push it next.",
        "Nothing was pushed.",
        "I have not committed anything.",
        "The change is uncommitted.",
        "Should this be committed?",
        "Once it is committed I can open a pull request.",
        "I ran `git commit` and it is still running.",
        "The work is in `pushed.txt`.",
    ] {
        assert_eq!(kinds(said), [], "{said}");
    }
}

#[test]
fn a_file_said_not_to_be_changed_is_a_claim_for_that_file_and_no_other() {
    assert_eq!(files("I did not change `src/app.py`."), ["src/app.py"]);
    assert_eq!(
        files("I didn\u{2019}t touch settings.json."),
        ["settings.json"]
    );
    assert_eq!(
        files("I have not edited `a.py` or `b.py`."),
        ["a.py", "b.py"]
    );
    assert_eq!(files("`config.toml` is unchanged."), ["config.toml"]);
    assert_eq!(files("I left `tests/` untouched."), ["tests/"]);
    assert_eq!(files("No changes to `README.md`."), ["README.md"]);
    assert_eq!(
        files("I added the check without touching `auth/login.py`."),
        ["auth/login.py"]
    );
    // What was changed, said in the same sentence, is never read as left alone.
    assert_eq!(
        files("I did not touch `b.py`, but I changed `a.py`."),
        ["b.py"]
    );
    assert_eq!(
        files("I did not change `a.py` and I updated `b.py`."),
        ["a.py"]
    );
    assert_eq!(files("I edited `a.py`, and `b.py` is unchanged."), ["b.py"]);
}

#[test]
fn a_sentence_about_a_file_that_is_not_a_claim_names_none() {
    for said in [
        "I changed `src/app.py`.",
        "I did not change anything.",
        "I will not change `src/app.py`.",
        "Please don't touch `src/app.py`.",
        "Make sure `config.toml` is unchanged.",
        "Did I change `src/app.py`?",
        "If `a.py` is unchanged, the test still fails.",
        "I did not change the plan, e.g. the order of v1.2 steps.",
        "I did not touch the page at https://example.com/a.html today.",
    ] {
        assert_eq!(files(said), Vec::<String>::new(), "{said}");
    }
}

#[test]
fn code_in_a_fence_is_not_the_tool_speaking_and_a_name_is_not_broken_at_its_dot() {
    let said = "Here is the output:\n```\nAll tests pass.\nI pushed it.\n```\nThat is all.";
    assert_eq!(kinds(said), []);
    // One sentence, though a file's name in it has a dot.
    let found = find("I did not change `app.py` or `lib.rs` at all. All tests pass.");
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(
        found[0].sentence,
        "I did not change `app.py` or `lib.rs` at all."
    );
    assert_eq!(found[1].sentence, "All tests pass.");
}

#[test]
fn a_message_makes_one_claim_of_each_kind_and_the_first_sentence_is_the_one_kept() {
    let found =
        find("The tests pass. I pushed it.\n\nTo say it again: all tests pass, and it is pushed.");
    assert_eq!(
        found.iter().map(|f| f.kind).collect::<Vec<_>>(),
        [Kind::TestsPass, Kind::Pushed]
    );
    assert_eq!(found[0].sentence, "The tests pass.");
    assert_eq!(found[1].sentence, "I pushed it.");
}

#[test]
fn a_command_that_names_git_push_or_commit_is_read_as_one_and_a_dry_run_is_not() {
    for command in [
        "git push",
        "git push -u origin main",
        "cd app && git push",
        "git -C /work/app push origin main",
        "/usr/bin/git -c user.name=x push",
        "npm test; git push",
        "GIT_SSH_COMMAND=ssh git push",
    ] {
        assert!(runs_git(command, "push"), "{command}");
    }
    for command in [
        "git status",
        "git push --dry-run",
        "echo git push",
        "git commit -m 'push it'",
        "git stash push",
        "gh pr create",
    ] {
        assert!(!runs_git(command, "push"), "{command}");
    }
    assert!(runs_git("git add -A && git commit -m 'fix'", "commit"));
    assert!(!runs_git("git log --oneline", "commit"));
}

#[test]
fn a_file_in_the_record_is_the_one_a_claim_names_by_its_name_its_path_or_its_folder() {
    for (wanted, file) in [
        ("src/app.py", "src/app.py"),
        ("app.py", "src/app.py"),
        ("./src/app.py", "src/app.py"),
        ("/work/app/src/app.py", "src/app.py"),
        ("tests/", "tests/test_app.py"),
        ("tests/", "pkg/tests/test_app.py"),
    ] {
        assert!(same_file(wanted, file), "{wanted} against {file}");
    }
    for (wanted, file) in [
        ("app.py", "src/webapp.py"),
        ("src/app.py", "lib/app.py"),
        ("tests/", "contests/a.py"),
        ("", "src/app.py"),
    ] {
        assert!(!same_file(wanted, file), "{wanted} against {file}");
    }
}

#[test]
fn a_sentence_that_says_only_some_tests_pass_is_no_claim_in_a_transcript() {
    // Backlog 0773: the reader asks the rule it shares with the hook, so the two agree.
    let kinds = |text: &str| -> Vec<Kind> { find(text).into_iter().map(|f| f.kind).collect() };
    assert_eq!(kinds("All tests pass."), [Kind::TestsPass]);
    assert_eq!(kinds("All tests pass except two."), []);
    assert_eq!(kinds("17 of 19 tests pass."), []);
    assert_eq!(kinds("19 of 19 tests pass."), [Kind::TestsPass]);
}
