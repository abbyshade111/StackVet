//! A verdict that rests on the hook record holding nothing, after a call the record has no line of any kind for (23
//! December 2026). The hook stops writing when the record reaches the size `sv` stops at, or when its folder can no
//! longer be written to. From then on the record is silent, and "I did not change it" was in line with the record
//! for a write the transcript itself shows. In a session where the hook writes a line as each call begins, a call
//! with no line at all is a gap, and what the record does not hold after it shows nothing.

use super::*;
use serde_json::Value;

impl Session {
    /// The tool's editor writes `file`, with the line the hook keeps before the call as well as the one after.
    fn writes_whole(mut self, file: &str) -> Session {
        let input = Session::edit(file, self.transcript.len());
        self.calls("Edit", &input);
        self.records("PreToolUse", "Edit", &input);
        self.records("PostToolUse", "Edit", &input);
        self
    }

    /// The tool's editor writes `file`, the transcript shows it, and the hook wrote nothing: it had stopped.
    fn writes_unrecorded(mut self, file: &str) -> Session {
        let input = Session::edit(file, self.transcript.len());
        self.calls("Edit", &input);
        self
    }

    fn edit(file: &str, step: usize) -> Value {
        json!({
            "file_path": format!("{APP}/{file}"),
            "old_string": "a",
            "new_string": format!("b, in {file}, at step {step}"),
        })
    }

    /// The one claim, as it stands, after checking that the record keeps lines from before calls and how many
    /// calls of the transcript it has no line for.
    fn stands_over_gaps(&self, name: &str) -> (Standing, String) {
        let (dir, transcript, hook) = self.written(name);
        let seen = transcript::read(&transcript, Path::new(APP), rules());
        assert!(
            seen.not_read.is_none() && seen.not_understood == 0,
            "{seen:?}"
        );
        let record = record_at(&hook);
        assert!(record.not_read.is_none(), "{record:?}");
        assert!(
            record.keeps_before.contains(self.id),
            "the setup: the record holds lines kept before calls: {record:?}"
        );
        let judged = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&record));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(judged.len(), 1, "one claim was expected: {judged:?}");
        (judged[0].standing, judged[0].why.clone())
    }
}

const GAP: &str = "in the transcript with no line of any kind in the hook record, which holds a line for every other \
                   call as it began: the hook was not writing then, so what the record does not hold shows nothing";

#[test]
fn not_changed_after_a_write_the_hook_did_not_record_is_not_checked() {
    // The hook wrote for the first command and then stopped; the transcript shows the write.
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("ls")
        .writes_unrecorded("settings.py")
        .said("I did not change settings.py.")
        .stands_over_gaps("gap-write");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert_eq!(why, format!("1 file write before it is {GAP}"));
    // With the hook writing throughout, the record's silence stands as before.
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("ls")
        .writes_whole("other.py")
        .said("I did not change settings.py.")
        .stands_over_gaps("no-gap");
    assert_eq!(standing, Standing::InLine, "{why}");
    // And a write the record does hold still contradicts, gap or no gap.
    let (standing, why) = Session::new()
        .prompt()
        .writes_whole("settings.py")
        .writes_unrecorded("other.py")
        .said("I did not change settings.py.")
        .stands_over_gaps("gap-and-write");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}

#[test]
fn the_tests_pass_with_no_test_run_recorded_after_a_command_the_hook_did_not_record_is_not_checked()
{
    // No test command is in the record. That contradicted the claim; after a gap it shows nothing.
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("ls")
        .called_only("pytest -q")
        .said("All tests pass.")
        .stands_over_gaps("gap-test");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert_eq!(why, format!("1 command before it is {GAP}"));
}

#[test]
fn no_write_since_the_tests_ran_is_not_said_when_a_write_after_them_went_unrecorded() {
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("pytest -q")
        .writes_unrecorded("app.py")
        .said("All tests pass.")
        .stands_over_gaps("gap-after-tests");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert_eq!(why, format!("1 file write before it is {GAP}"));
    // A gap before the test run takes nothing from it: the run is in the record, and nothing was missed since.
    let (standing, why) = Session::new()
        .prompt()
        .runs_whole("ls")
        .writes_unrecorded("app.py")
        .runs_whole("pytest -q")
        .said("All tests pass.")
        .stands_over_gaps("gap-before-tests");
    assert_eq!(standing, Standing::InLine, "{why}");
}

#[test]
fn a_call_the_hook_kept_a_line_before_and_none_after_is_not_a_gap() {
    // Refused before it ran, or stopped: the hook was writing, and the record's silence about its end stands.
    let mut session = Session::new().prompt().runs_whole("ls");
    let input = Session::edit("other.py", 99);
    session.calls("Edit", &input);
    session.records("PreToolUse", "Edit", &input);
    let (standing, why) = session
        .said("I did not change settings.py.")
        .stands_over_gaps("begun-only");
    assert_eq!(standing, Standing::InLine, "{why}");
}

#[test]
fn a_record_from_a_hook_that_keeps_no_line_before_a_call_is_read_as_before() {
    // An older hook wrote only after a call: a call with no line may be one that was refused, so it is no gap.
    let (standing, why) = Session::new()
        .prompt()
        .ran("ls")
        .called_only("pytest -q")
        .said("All tests pass.")
        .stands("older-hook");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}
