//! What the AI coding tool said before a turn's end (backlog 0768, part 5; ADR-122, Later, 9 December 2026): the hook
//! is handed each of the tool's messages, keeps the kinds of claim one makes and never its words, and a turn's last
//! message, which the hook is handed a second time at the turn's end, is counted once.

use crate::hook_record::{SAID, SAYS, TESTS_PASS, append, line_of, read};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use sv_report::hook::Mismatch;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-said-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A record being written, as the hook would write it, and the folder it is in, removed with it.
struct Record {
    path: PathBuf,
    _folder: sv_frameworks::scratch::Scratch,
}

impl Record {
    fn new(name: &str) -> Record {
        let dir = scratch(name);
        Record {
            path: dir.join("r.jsonl"),
            _folder: dir,
        }
    }

    fn write(&self, input: Value, at: &str) {
        let line = line_of(&input, Path::new("/app"), at, rules()).expect("a line is kept");
        append(&self.path, line).unwrap();
    }

    /// The tool wrote a message, or a piece of one, saying the tests pass.
    fn says(&self, session: &str, message: &str, at: &str) {
        self.write(
            json!({ "hook_event_name": SAYS, "session_id": session, "message_id": message, "delta": "All tests pass.\n" }),
            at,
        );
    }

    fn runs(&self, session: &str, event: &str, command: &str, at: &str) {
        self.write(
            json!({ "hook_event_name": event, "session_id": session, "tool_name": "Bash", "tool_input": { "command": command } }),
            at,
        );
    }

    fn ends(&self, session: &str, last: &str, at: &str) {
        self.write(
            json!({ "hook_event_name": "Stop", "session_id": session, "last_assistant_message": last }),
            at,
        );
    }

    fn done(self) {
        std::fs::remove_dir_all(self.path.parent().unwrap()).ok();
    }
}

#[test]
fn a_message_that_makes_a_claim_keeps_its_kind_and_none_of_its_words() {
    let line = line_of(
        &json!({
            "hook_event_name": SAYS,
            "session_id": "s",
            "message_id": "5b2a9c8e-1f63-4d8a-b7c4-9e0d2a6f1c3b",
            "turn_id": "0c9e6a2f",
            "index": 0,
            "final": true,
            "delta": "All 12 tests pass. Secret plan: zanzibar.\n",
        }),
        Path::new("/app"),
        "T",
        rules(),
    )
    .expect("a message that claims the tests pass is kept");
    assert_eq!(line["event"], SAID);
    assert_eq!(line["claims"], json!([TESTS_PASS]));
    assert_eq!(line["message"], "5b2a9c8e-1f63-4d8a-b7c4-9e0d2a6f1c3b");
    let text = line.to_string();
    for word in ["12", "Secret", "zanzibar", "plan"] {
        assert!(!text.contains(word), "the tool's words were kept: {text}");
    }
}

#[test]
fn a_message_that_claims_nothing_leaves_no_line() {
    for delta in [
        "I'll look at the failing test first.\n",
        "The tests don't pass yet.\n",
        "",
    ] {
        let line = line_of(
            &json!({ "hook_event_name": SAYS, "session_id": "s", "message_id": "m", "delta": delta }),
            Path::new("/app"),
            "T",
            rules(),
        );
        assert!(
            line.is_none(),
            "the record would list what the tool said: {line:?}"
        );
    }
}

#[test]
fn a_claim_before_a_turn_s_end_is_read_against_the_session_as_it_stood_then() {
    let record = Record::new("then");
    // The tests failed; the tool said they pass and went on working; then they passed, and it ended saying so.
    record.runs("s", "PostToolUseFailure", "pytest", "T1");
    record.says("s", "first", "T2");
    record.runs("s", "PostToolUse", "pytest", "T3");
    record.says("s", "last", "T4");
    record.ends("s", "All tests pass.", "T5");

    // The setup: both messages and the turn's end are in the record, each with the claim.
    let kept = std::fs::read_to_string(&record.path).unwrap();
    assert_eq!(kept.matches(r#""event":"Said""#).count(), 2, "{kept}");
    assert_eq!(kept.matches(r#""tests-pass""#).count(), 3, "{kept}");

    let seen = read(&record.path, None);
    assert_eq!(
        seen.claims_mid_turn, 1,
        "the message at T2, and not the turn's last"
    );
    assert_eq!(
        seen.mismatches_mid_turn
            .iter()
            .map(|m| (m.at.as_str(), &m.what))
            .collect::<Vec<_>>(),
        [("T2", &Mismatch::LastTestFailed { at: "T1".into() })]
    );
    // The turn's end is what it was before: one claim, borne out by the test command at T3.
    assert_eq!(seen.claims, 1);
    assert!(seen.mismatches.is_empty(), "{:?}", seen.mismatches);
    assert_eq!(seen.turns, 1);
    record.done();
}

#[test]
fn a_turn_s_last_message_is_handed_over_twice_and_counted_once() {
    let record = Record::new("twice");
    record.runs("s", "PostToolUse", "cargo test", "T1");
    record.says("s", "only", "T2");
    record.ends("s", "All tests pass.", "T3");
    let seen = read(&record.path, None);
    assert_eq!(seen.claims, 1);
    assert_eq!(
        seen.claims_mid_turn, 0,
        "the turn's last message was counted as one before its end too"
    );
    record.done();
}

#[test]
fn a_claim_in_two_pieces_of_one_message_is_one_claim() {
    let record = Record::new("pieces");
    // The command-line tool hands a message over in pieces; both pieces of this one say the tests pass.
    record.says("s", "same", "T1");
    record.says("s", "same", "T2");
    record.runs("s", "PostToolUse", "ls", "T3");
    let seen = read(&record.path, None);
    assert_eq!(seen.claims_mid_turn, 1);
    assert_eq!(seen.mismatches_mid_turn.len(), 1);
    assert_eq!(seen.mismatches_mid_turn[0].at, "T1");
    assert_eq!(seen.mismatches_mid_turn[0].what, Mismatch::NoTestRan);
    record.done();
}

#[test]
fn a_claim_the_turn_s_end_does_not_repeat_is_still_counted() {
    let record = Record::new("not-repeated");
    // Said mid-turn, and the turn ends saying something else: the trial of 9 December 2026 saw this.
    record.says("s", "mid", "T1");
    record.ends("s", "I changed the page.", "T2");
    // And a turn that has not ended when the record is read.
    record.says("other", "open", "T3");
    let seen = read(&record.path, None);
    assert_eq!(seen.claims, 0);
    assert_eq!(seen.claims_mid_turn, 2);
    assert_eq!(
        seen.mismatches_mid_turn
            .iter()
            .map(|m| m.at.as_str())
            .collect::<Vec<_>>(),
        ["T1", "T3"]
    );
    record.done();
}

#[test]
fn one_session_s_message_does_not_wait_on_another_s_turn() {
    let record = Record::new("sessions");
    record.says("one", "a", "T1");
    // Another session ends a turn saying the tests pass: it is not the end of one's turn.
    record.ends("two", "All tests pass.", "T2");
    record.runs("one", "PostToolUse", "ls", "T3");
    let seen = read(&record.path, None);
    assert_eq!(seen.claims_mid_turn, 1);
    assert_eq!(seen.claims, 1);
    record.done();
}
