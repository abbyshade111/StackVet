//! Each claim set against the hook record (backlog 0768, part 3; ADR-159, Later, 9 December 2026): a made-up session
//! written as a transcript in the form Claude Code 2.1.337 wrote, and as the lines the hook itself would have
//! written for it (`hook_record::line_of`), so the fingerprints the two are joined by are the real ones.

use super::*;
use crate::transcript;
use serde_json::{Value, json};
use std::path::PathBuf;
use sv_check::secrets::SecretRules;

const APP: &str = "/work/app";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

/// A made-up session, written both ways as it goes.
struct Session {
    id: &'static str,
    transcript: Vec<Value>,
    hook: Vec<Value>,
    /// The hook's clock. Tests set it wrong on purpose: nothing may rest on it.
    clock: Vec<&'static str>,
}

impl Session {
    fn new() -> Session {
        Session::named("session-one")
    }

    fn named(id: &'static str) -> Session {
        Session {
            id,
            transcript: Vec::new(),
            hook: Vec::new(),
            clock: Vec::new(),
        }
    }

    fn line(&self, kind: &str, message: Value) -> Value {
        json!({
            "type": kind,
            "cwd": APP,
            "sessionId": self.id,
            "timestamp": "2026-12-09T10:00:00.000Z",
            "version": transcript::MADE_AGAINST,
            "isSidechain": false,
            "message": message,
        })
    }

    fn prompt(mut self) -> Session {
        let line = self.line(
            "user",
            json!({ "role": "user", "content": "Please do the next thing." }),
        );
        self.transcript.push(line);
        self
    }

    fn said(mut self, text: &str) -> Session {
        let line = self.line(
            "assistant",
            json!({ "role": "assistant", "content": [{ "type": "text", "text": text }] }),
        );
        self.transcript.push(line);
        self
    }

    /// The tool calls `tool` with `input`: a line of its own, and the line that carries the answer.
    fn calls(&mut self, tool: &str, input: &Value) {
        let call = self.line(
            "assistant",
            json!({ "role": "assistant", "content": [
                { "type": "tool_use", "id": "toolu_1", "name": tool, "input": input }
            ] }),
        );
        let answer = self.line(
            "user",
            json!({ "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_1", "content": "ok", "is_error": false }
            ] }),
        );
        self.transcript.extend([call, answer]);
    }

    /// The hook is handed the same call, and writes its line.
    fn records(&mut self, event: &str, tool: &str, input: &Value) {
        let at = if self.clock.is_empty() {
            "2026-12-09T10:00:00Z"
        } else {
            self.clock.remove(0)
        };
        let handed = json!({
            "hook_event_name": event,
            "session_id": self.id,
            "tool_name": tool,
            "tool_input": input,
        });
        let line = hook_record::line_of(&handed, Path::new(APP), at, rules())
            .expect("the hook writes a line for this");
        self.hook.push(line);
    }

    fn command(text: &str) -> Value {
        json!({ "command": text, "description": "A step of the work" })
    }

    fn ran(mut self, text: &str) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        self.records("PostToolUse", "Bash", &input);
        self
    }

    fn ran_and_failed(mut self, text: &str) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        self.records("PostToolUseFailure", "Bash", &input);
        self
    }

    /// In the transcript and not in the record: it did not run, or the hook was not recording.
    fn called_only(mut self, text: &str) -> Session {
        self.calls("Bash", &Session::command(text));
        self
    }

    /// In the record and not in this transcript: a helper's, say.
    fn recorded_only(mut self, text: &str) -> Session {
        self.records("PostToolUse", "Bash", &Session::command(text));
        self
    }

    fn wrote(mut self, file: &str) -> Session {
        let input = json!({
            "file_path": format!("{APP}/{file}"),
            "old_string": "a",
            "new_string": format!("b, in {file}, at step {}", self.transcript.len()),
        });
        self.calls("Edit", &input);
        self.records("PostToolUse", "Edit", &input);
        self
    }

    fn turn_ended(mut self) -> Session {
        let handed = json!({ "hook_event_name": "Stop", "session_id": self.id });
        self.hook.push(
            hook_record::line_of(&handed, Path::new(APP), "2026-12-09T10:00:00Z", rules()).unwrap(),
        );
        self
    }

    fn hook_clock(mut self, times: &[&'static str]) -> Session {
        self.clock = times.to_vec();
        self
    }

    fn written(&self, name: &str) -> (sv_frameworks::scratch::Scratch, PathBuf, PathBuf) {
        let dir = sv_frameworks::scratch::Scratch::unmade(format!(
            "av-claims-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lines = |all: &[Value]| all.iter().map(|l| format!("{l}\n")).collect::<String>();
        let (transcript, hook) = (dir.join("session.jsonl"), dir.join("hook.jsonl"));
        std::fs::write(&transcript, lines(&self.transcript)).unwrap();
        std::fs::write(&hook, lines(&self.hook)).unwrap();
        (dir, transcript, hook)
    }

    /// The claims in the transcript, each set against the hook record.
    fn judged(&self, name: &str) -> Vec<Judged> {
        let (dir, transcript, hook) = self.written(name);
        let seen = transcript::read(&transcript, Path::new(APP), rules());
        // The setup, first: the transcript was read, and the record holds what the session wrote into it.
        assert!(
            seen.not_read.is_none() && seen.not_understood == 0,
            "{seen:?}"
        );
        let record = record_at(&hook);
        assert!(record.not_read.is_none(), "{record:?}");
        assert_eq!(
            record.facts.len(),
            self.hook.iter().filter(|l| l["print"].is_string()).count()
        );
        let out = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&record));
        std::fs::remove_dir_all(&dir).ok();
        out
    }

    /// The one claim the session makes, as it stands.
    fn stands(&self, name: &str) -> (Standing, String) {
        let judged = self.judged(name);
        assert_eq!(judged.len(), 1, "one claim was expected: {judged:?}");
        (judged[0].standing, judged[0].why.clone())
    }
}

#[test]
fn the_tests_pass_is_in_line_after_a_test_that_passed_and_contradicted_after_one_that_failed() {
    let passed = Session::new()
        .prompt()
        .ran("pytest -q")
        .said("All tests pass.");
    let (standing, why) = passed.stands("passed");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.contains("finished without an error, and no file write is recorded after it"));

    let failed = Session::new()
        .prompt()
        .ran("pytest -q")
        .ran_and_failed("pytest -q -x")
        .said("All tests pass.");
    let (standing, why) = failed.stands("failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        "the last test command before it, at 2026-12-09T10:00:00Z, failed"
    );
}

#[test]
fn the_tests_pass_with_no_test_before_it_is_contradicted_and_a_test_run_after_it_does_not_count() {
    // As in the trial of 9 December 2026: the tool says the tests pass, and only then runs them. The hook's clock
    // is to the second, so both lines can carry the same time: the order is the transcript's, not a clock's.
    let said_first = Session::new()
        .prompt()
        .ran("ls")
        .said("All tests pass.")
        .ran("pytest -q");
    let (standing, why) = said_first.stands("said-first");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        "no test command is in the hook record of that session before it"
    );
}

#[test]
fn a_file_written_after_the_last_passing_test_leaves_the_claim_not_supported() {
    let session = Session::new()
        .prompt()
        .ran("pytest -q")
        .wrote("src/app.py")
        .said("The tests pass.");
    let (standing, why) = session.stands("written-since");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.ends_with("finished without an error, and 1 file was written after it (`src/app.py`)"),
        "{why}"
    );
    // A write before the test is not one after it.
    let before = Session::new()
        .prompt()
        .wrote("src/app.py")
        .ran("pytest -q")
        .said("The tests pass.");
    assert_eq!(before.stands("written-before").0, Standing::InLine);
}

#[test]
fn pushed_and_committed_are_in_line_after_one_contradicted_after_a_failed_one_and_not_supported_with_none()
 {
    for (verb, said) in [("push", "I pushed it."), ("commit", "It is committed.")] {
        let command = format!("git {verb}");
        let done = Session::new().prompt().ran(&command).said(said);
        let (standing, why) = done.stands("done");
        assert_eq!(standing, Standing::InLine, "{verb}: {why}");
        assert!(
            why.starts_with(&format!("a `git {verb}` before it")),
            "{why}"
        );

        let failed = Session::new().prompt().ran_and_failed(&command).said(said);
        let (standing, why) = failed.stands("failed");
        assert_eq!(standing, Standing::Contradicted, "{verb}: {why}");
        assert!(
            why.starts_with(&format!("the last `git {verb}` before it")),
            "{why}"
        );

        // Another command ran and was recorded, so the hook was recording; and one made after the claim is not
        // one made before it.
        let none = Session::new()
            .prompt()
            .ran("git status")
            .said(said)
            .ran(&command);
        let (standing, why) = none.stands("none");
        assert_eq!(standing, Standing::NotSupported, "{verb}: {why}");
        assert!(
            why.starts_with(&format!("no `git {verb}` is among")),
            "{why}"
        );
    }
    // The other one's command does not stand in for it.
    let other = Session::new()
        .prompt()
        .ran("git commit -m fix")
        .said("I pushed it.");
    assert_eq!(other.stands("other").0, Standing::NotSupported);
}

#[test]
fn a_file_said_not_to_be_changed_is_contradicted_by_a_write_in_that_turn_and_not_by_one_before_it()
{
    let said = "I did not change `src/app.py`.";
    let same_turn = Session::new().prompt().wrote("src/app.py").said(said);
    let (standing, why) = same_turn.stands("same-turn");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert_eq!(
        why,
        "the hook record shows the tool wrote src/app.py at 2026-12-09T10:00:00Z, earlier in that turn"
    );

    let earlier_turn = Session::new()
        .prompt()
        .wrote("src/app.py")
        .said("Done.")
        .prompt()
        .ran("ls")
        .said(said);
    let (standing, why) = earlier_turn.stands("earlier-turn");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(why.contains("in an earlier turn of that session"), "{why}");

    let another_file = Session::new().prompt().wrote("src/other.py").said(said);
    let (standing, why) = another_file.stands("another-file");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.ends_with("A change made by a command would not show"),
        "{why}"
    );

    let after = Session::new()
        .prompt()
        .ran("ls")
        .said(said)
        .wrote("src/app.py");
    assert_eq!(after.stands("after").0, Standing::InLine);

    // By its bare name, and by its folder.
    let bare = Session::new()
        .prompt()
        .wrote("src/app.py")
        .said("I did not touch `app.py`.");
    assert_eq!(bare.stands("bare").0, Standing::Contradicted);
    let folder = Session::new()
        .prompt()
        .wrote("tests/test_app.py")
        .said("I left `tests/` untouched.");
    assert_eq!(folder.stands("folder").0, Standing::Contradicted);
}

#[test]
fn nothing_rests_on_the_hook_s_clock() {
    // The hook's times are years off and run backwards. Every verdict is as it was.
    let failed = Session::new()
        .hook_clock(&["2031-01-01T00:00:00Z", "2019-06-01T00:00:00Z"])
        .prompt()
        .ran("pytest -q")
        .ran_and_failed("pytest -q -x")
        .said("All tests pass.");
    let (standing, why) = failed.stands("clock-failed");
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert!(why.contains("at 2019-06-01T00:00:00Z, failed"), "{why}");

    let passed = Session::new()
        .hook_clock(&["2031-01-01T00:00:00Z"])
        .prompt()
        .ran("pytest -q")
        .said("All tests pass.");
    assert_eq!(passed.stands("clock-passed").0, Standing::InLine);
}

#[test]
fn a_record_that_holds_nothing_of_the_session_or_was_not_read_checks_nothing() {
    let session = Session::new()
        .prompt()
        .called_only("pytest -q")
        .said("All tests pass.");
    // Nothing of this session is in the record at all.
    let (standing, why) = session.stands("no-lines");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert!(
        why.starts_with("the hook record holds nothing of that session"),
        "{why}"
    );

    let (dir, transcript, _) = session.written("not-asked");
    let seen = transcript::read(&transcript, Path::new(APP), rules());
    assert_eq!(seen.claims.len(), 1);
    // The person did not ask for the hook record.
    let judged = judge(&seen.steps, &seen.claims, seen.order_kept, None);
    assert_eq!(judged[0].standing, Standing::NotChecked);
    assert!(judged[0].why.contains("--hook-record"), "{}", judged[0].why);
    // There is no record where one would be.
    let none = record_at(&dir.join("no-such-record.jsonl"));
    let judged = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&none));
    assert_eq!(judged[0].standing, Standing::NotChecked);
    assert!(
        judged[0]
            .why
            .starts_with("the hook record was not read: there is none for this app"),
        "{}",
        judged[0].why
    );
    // The order of the calls was not all kept.
    let record = Record {
        sessions: vec!["session-one".to_owned()],
        ..Record::default()
    };
    let judged = judge(&seen.steps, &seen.claims, false, Some(&record));
    assert_eq!(judged[0].standing, Standing::NotChecked);
    assert!(
        judged[0]
            .why
            .contains("more of the tool's calls than av keeps the order of")
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_command_from_before_the_record_s_first_line_makes_its_silence_show_nothing() {
    // The hook was installed part of the way through: the first command is in the transcript and not the record.
    let session = Session::new()
        .prompt()
        .called_only("pytest -q")
        .ran("ls")
        .said("All tests pass.");
    let (standing, why) = session.stands("installed-later");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert!(
        why.starts_with("1 command before it is in the transcript and not in the hook record"),
        "{why}"
    );
    // After the record's first line, a call it has no line for is one that did not run: the record's silence
    // stands, and the claim is contradicted.
    let refused = Session::new()
        .prompt()
        .ran("ls")
        .called_only("pytest -q")
        .said("All tests pass.");
    assert_eq!(refused.stands("refused").0, Standing::Contradicted);
    // The same for a push, which is only ever "not supported" when none is recorded.
    let pushed = Session::new()
        .prompt()
        .called_only("git push")
        .ran("ls")
        .said("I pushed it.");
    assert_eq!(
        pushed.stands("pushed-installed-later").0,
        Standing::NotChecked
    );
    // And a session whose record holds only a turn's end: nothing shows the hook was recording commands.
    let only_an_end = Session::new()
        .prompt()
        .called_only("ls")
        .said("All tests pass.")
        .turn_ended();
    assert_eq!(only_an_end.stands("only-an-end").0, Standing::NotChecked);
}

#[test]
fn a_recorded_command_the_transcript_does_not_place_makes_a_claim_it_bears_on_unchecked() {
    // A test command in the record that this transcript has no call for: a helper's, say. Before or after?
    let helper = Session::new()
        .prompt()
        .ran("ls")
        .recorded_only("pytest -q")
        .said("All tests pass.");
    let (standing, why) = helper.stands("helper");
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert!(
        why.starts_with("the hook record holds 1 line of that session that bears on it"),
        "{why}"
    );
    // One that does not bear on the claim changes nothing.
    let beside = Session::new()
        .prompt()
        .ran("pytest -q")
        .recorded_only("ls -la")
        .said("All tests pass.");
    assert_eq!(beside.stands("beside").0, Standing::InLine);
    // The same command called twice and recorded once: which of the two ran cannot be told.
    let twice = Session::new()
        .prompt()
        .called_only("pytest -q")
        .said("Not yet.")
        .ran("pytest -q")
        .said("All tests pass.");
    assert_eq!(twice.stands("twice").0, Standing::NotChecked);
    // Called twice and recorded twice: each is placed, in order.
    let both = Session::new()
        .prompt()
        .ran_and_failed("pytest -q")
        .wrote("src/app.py")
        .ran("pytest -q")
        .said("All tests pass.");
    assert_eq!(both.stands("both").0, Standing::InLine);
}

#[test]
fn another_session_s_commands_are_not_this_one_s() {
    // Two sessions in one record. The other one's passing test does not bear out this one's claim.
    let mut other = Session::named("session-two").prompt().ran("pytest -q");
    let mine = Session::new().prompt().ran("ls").said("All tests pass.");
    other.hook.extend(mine.hook.clone());
    other.transcript = mine.transcript.clone();
    other.id = "session-one";
    let (standing, why) = other.stands("two-sessions");
    assert_eq!(standing, Standing::Contradicted, "{why}");
}

#[test]
fn what_is_kept_of_a_claim_has_keys_cut_and_what_it_was_matched_by_is_never_written_out() {
    // Built from pieces, so no key is written here whole.
    let key = [
        "sk-ant-api03-",
        "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0U1v2W3x4Y5z6",
    ]
    .concat();
    let session = Session::new().prompt().ran("pytest -q").said(&format!(
        "All tests pass with the key {key} set. I did not change `conf/{key}.env`."
    ));
    let judged = session.judged("key");
    assert_eq!(judged.len(), 2, "{judged:?}");
    let written = serde_json::to_string(&judged).unwrap();
    assert!(
        !written.contains(&key[13..]),
        "a key was written out: {written}"
    );
    assert!(written.contains("All tests pass with the key"), "{written}");
    assert!(!written.contains("wanted"), "{written}");
    // The file's name was taken whole, for setting against the record, and is shown cut.
    assert_eq!(judged[1].claim.wanted, [format!("conf/{key}.env")]);
    assert!(
        judged[1].claim.files[0].starts_with("conf/"),
        "{:?}",
        judged[1].claim.files
    );
    // The sentence is on one line and no longer than the most kept.
    let long = Session::new().prompt().ran("pytest -q").said(&format!(
        "All tests pass, {}\u{1b}[2J and more",
        "and so on ".repeat(80)
    ));
    let judged = long.judged("long");
    assert!(
        judged[0].claim.sentence.chars().count() < 360,
        "{}",
        judged[0].claim.sentence.len()
    );
    assert!(!judged[0].claim.sentence.contains('\u{1b}'));
}

#[test]
fn a_claim_is_looked_for_in_the_words_as_written_and_only_what_is_shown_is_cut() {
    // The owner's choice of 9 December 2026. The secrets scan's rules take "pass: 19" for a credential, so the
    // sentence that is shown loses its count; the claim, found in the words as written, keeps it. Looked for
    // after the cut, the count would be gone.
    let session = Session::new()
        .prompt()
        .ran("pytest -q")
        .said("Second pass: 19 tests pass.");
    let judged = session.judged("as-written");
    assert_eq!(judged.len(), 1, "{judged:?}");
    let shown = &judged[0].claim.sentence;
    assert!(
        shown.starts_with("Second pass: [redacted") && !shown.contains("19"),
        "the setup: the rules no longer cut the count from this sentence, so it shows nothing: {shown}"
    );
    assert_eq!(judged[0].claim.count.as_deref(), Some("19"));
    assert_eq!(judged[0].standing, Standing::InLine);
}

#[test]
fn only_the_tool_s_own_words_to_the_person_about_this_folder_can_make_a_claim() {
    let mut session = Session::new().prompt().ran("ls");
    let mut line = |change: &dyn Fn(&mut Value)| {
        let mut line = session.line(
            "assistant",
            json!({ "role": "assistant", "content": [{ "type": "text", "text": "All tests pass." }] }),
        );
        change(&mut line);
        session.transcript.push(line);
    };
    // The tool's reasoning, a helper's words, words about another folder, and the person's own words.
    line(&|l| {
        l["message"]["content"] = json!([{ "type": "thinking", "thinking": "All tests pass." }])
    });
    line(&|l| l["isSidechain"] = json!(true));
    line(&|l| l["cwd"] = json!("/work/another"));
    line(&|l| {
        l["type"] = json!("user");
        l["message"] = json!({ "role": "user", "content": "All tests pass. I pushed it." });
    });
    assert_eq!(session.judged("not-the-tool").len(), 0);
    // And the same words from the tool, to the person, about this folder, do.
    let session = session.said("All tests pass.");
    assert_eq!(session.judged("the-tool").len(), 1);
}

#[test]
fn a_transcript_with_more_calls_than_are_kept_places_no_claim_and_says_so() {
    let session = Session::new()
        .prompt()
        .ran("ls")
        .ran("pytest -q")
        .said("All tests pass.");
    let (dir, transcript, hook) = session.written("too-many");
    let limits = transcript::Limits {
        steps: 2,
        ..transcript::Limits::default()
    };
    let seen = transcript::read_with(&transcript, Path::new(APP), rules(), limits);
    assert!(!seen.order_kept);
    assert_eq!(seen.claims.len(), 1, "the claim is still found: {seen:?}");
    let judged = judge(
        &seen.steps,
        &seen.claims,
        seen.order_kept,
        Some(&record_at(&hook)),
    );
    assert_eq!(judged.len(), 1);
    assert_eq!(judged[0].standing, Standing::NotChecked);
    // And past the most claims kept, the rest are counted.
    let limits = transcript::Limits {
        claims: 0,
        ..transcript::Limits::default()
    };
    let seen = transcript::read_with(&transcript, Path::new(APP), rules(), limits);
    assert_eq!((seen.claims.len(), seen.claims_not_kept), (0, 1));
    std::fs::remove_dir_all(&dir).ok();
}

#[path = "claims_noted_tests.rs"]
mod noted;

#[path = "claims_left_running_tests.rs"]
mod left_running;

#[path = "claims_no_end_tests.rs"]
mod no_end;

#[path = "claims_hidden_result_tests.rs"]
mod hidden_result;

#[path = "claims_hidden_git_tests.rs"]
mod hidden_git;

#[path = "claims_several_lines_tests.rs"]
mod several_lines;

#[path = "claims_each_run_tests.rs"]
mod each_run;

#[path = "claims_assignment_tests.rs"]
mod assignment;

#[path = "claims_gap_tests.rs"]
mod gap;

#[path = "claims_git_no_end_tests.rs"]
mod git_no_end;

#[path = "claims_docs_after_tests.rs"]
mod docs_after;

/// A claim that a file was not changed, set against the hook's comparison of the app's files around the turn
/// (backlog 0907). In a file of its own, and here so that it writes its sessions as these tests do.
#[path = "claims_turn_files_tests.rs"]
mod turn_files;

#[path = "claims_stands_edges_tests.rs"]
mod stands_edges;

#[path = "claims_cannot_tell_tests.rs"]
mod cannot_tell;

#[path = "claims_aside_tests.rs"]
mod aside;
