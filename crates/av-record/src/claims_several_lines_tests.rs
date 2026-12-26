//! A claim after a command of several lines whose test run, commit, or push is on a later line (backlog 0942;
//! ADR-122, Later, 26 December 2026, the second). The hook's line keeps a command on one line, so a reader that went
//! by that copy took `cd app` + `pytest -q` for one `cd`, and said of "the tests pass" that no test command was in
//! the record: contradicted, wrongly. A reader now goes by the hook's own word for what the command runs, written
//! from the command whole.

use super::*;

impl Session {
    /// The record as a hook from before 26 December 2026 wrote it: the same lines, without the hook's word for
    /// what each command runs.
    fn written_by_an_older_hook(mut self) -> Session {
        for line in &mut self.hook {
            if let Some(line) = line.as_object_mut() {
                line.remove(hook_record::RUNS);
            }
        }
        self
    }
}

const TESTED: &str = "cd app\nnpm ci\npytest -q";
const PUSHED: &str = "git add -A\ngit commit -m fix\ngit push origin main";

#[test]
fn the_tests_pass_after_a_test_run_on_a_later_line_is_in_line_with_the_record() {
    let session = || Session::new().prompt().ran(TESTED).said("All tests pass.");
    let (standing, why) = session().stands("later-line-tests");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.contains("finished without an error"), "{why}");
    // The control: the same session as an older hook wrote it reads as it did, which is the fault this closes.
    let (standing, why) = session()
        .written_by_an_older_hook()
        .stands("later-line-tests-older");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        "no test command is in the hook record of that session before it"
    );
}

#[test]
fn a_test_run_on_a_later_line_that_failed_or_hid_its_result_is_read_as_any_other() {
    let (standing, why) = Session::new()
        .prompt()
        .ran_and_failed(TESTED)
        .said("All tests pass.")
        .stands("later-line-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert!(why.starts_with("the last test command before it"), "{why}");
    let (standing, why) = Session::new()
        .prompt()
        .ran("cd app\npytest -q\necho done")
        .said("All tests pass.")
        .stands("later-line-hidden");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(why.contains("another command ran after it"), "{why}");
}

#[test]
fn pushed_and_committed_after_a_command_of_several_lines_are_in_line_with_the_record() {
    for (said, verb) in [
        ("I pushed the branch.", "push"),
        ("I committed the fix.", "commit"),
    ] {
        let session = || Session::new().prompt().ran(PUSHED).said(said);
        let (standing, why) = session().stands("later-line-git");
        // The push is the command's last line, so its ending is the command's. The commit is followed by the
        // push whatever it did, so it rests on the hook's notes, and there are none here.
        if verb == "push" {
            assert_eq!(standing, Standing::InLine, "{why}");
            assert!(why.starts_with("a `git push` before it"), "{why}");
        } else {
            assert_eq!(standing, Standing::NotSupported, "{why}");
            assert!(
                why.starts_with("the last `git commit` before it")
                    && why.contains("another command ran after it whatever it did"),
                "{why}"
            );
        }
        // The control: as an older hook wrote it, neither is read as one at all.
        let (standing, why) = session()
            .written_by_an_older_hook()
            .stands("later-line-git-older");
        assert_eq!(standing, Standing::NotSupported, "{why}");
        assert!(why.contains(&format!("no `git {verb}` is")), "{why}");
    }
}

#[test]
fn a_command_that_only_names_a_test_run_on_a_later_line_bears_nothing_out() {
    let (standing, why) = Session::new()
        .prompt()
        .ran("echo start\necho \"next: pytest -q\"")
        .said("All tests pass.")
        .stands("later-line-named-only");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        "no test command is in the hook record of that session before it"
    );
}
