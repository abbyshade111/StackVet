//! Where a turn begins, as the transcript reader notes it (backlog 0785 and 0786; ADR-159, "Later, 11 December
//! 2026: what two practice sessions showed"). A turn begins when the person writes to the tool. Claude Code also
//! writes lines of its own in the same form: what a tool answered, a summary of the session so far, a reminder, and
//! a helper's report coming back. None of those is the person writing. Every line here is made up, with the fields
//! Claude Code 2.1.345 wrote in the practice sessions of 11 December 2026.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

/// A line in the form of one the person wrote, holding `content`, with `more` fields beside it.
fn person_line(content: Value, more: Value) -> Value {
    let mut line = json!({
        "type": "user",
        "cwd": APP,
        "sessionId": "session-one",
        "timestamp": "2026-12-11T10:00:00.000Z",
        "version": "2.1.345",
        "isSidechain": false,
        "uuid": "u",
        "message": { "role": "user", "content": content },
    });
    for (key, value) in more.as_object().expect("an object") {
        line[key] = value.clone();
    }
    line
}

/// A line in which the tool called its editor on a file.
fn wrote_a_file() -> Value {
    json!({
        "type": "assistant",
        "cwd": APP,
        "sessionId": "session-one",
        "timestamp": "2026-12-11T10:00:01.000Z",
        "version": "2.1.345",
        "isSidechain": false,
        "uuid": "u",
        "message": { "role": "assistant", "content": [{
            "type": "tool_use", "id": "toolu_made_up", "name": "Write",
            "input": { "file_path": "/work/app/settings.py", "content": "x = 1\n" },
        }]},
    })
}

/// How many turns the reader notes in these lines, and how many calls, so that a count of turns is never taken
/// from a file the reader did not follow.
fn turns_and_calls(name: &str, lines: &[Value]) -> (usize, usize) {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-transcript-turn-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("session.jsonl");
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    let seen = read(&file, Path::new(APP), rules());
    std::fs::remove_dir_all(&dir).ok();
    let turns = seen
        .steps
        .iter()
        .filter(|step| matches!(step, Step::Turn { .. }))
        .count();
    let calls = seen
        .steps
        .iter()
        .filter(|step| matches!(step, Step::Call { .. }))
        .count();
    (turns, calls)
}

#[test]
fn the_person_writing_begins_a_turn_and_an_answer_to_a_call_does_not() {
    let prompt = || person_line(json!("please do the next thing"), json!({}));
    let answer = person_line(
        json!([{ "type": "tool_result", "tool_use_id": "toolu_made_up", "content": "written" }]),
        json!({}),
    );
    let (turns, calls) = turns_and_calls(
        "person",
        &[
            prompt(),
            wrote_a_file(),
            answer,
            wrote_a_file(),
            prompt(),
            wrote_a_file(),
        ],
    );
    assert_eq!(calls, 3, "the setup: every call was noted");
    assert_eq!(turns, 2, "one turn for each time the person wrote");
}

#[test]
fn a_summary_of_the_session_so_far_does_not_begin_a_turn() {
    let prompt = person_line(json!("please do the next thing"), json!({}));
    // As Claude Code 2.1.345 wrote one: a line in the person's form, marked as a summary.
    let summary = person_line(
        json!(
            "This session is being continued from a previous conversation that ran out of context."
        ),
        json!({ "isCompactSummary": true, "isVisibleInTranscriptOnly": true, "turnOrigin": "host_synthetic" }),
    );
    let (turns, calls) = turns_and_calls(
        "summary",
        &[prompt, wrote_a_file(), summary, wrote_a_file()],
    );
    assert_eq!(calls, 2, "the setup: every call was noted");
    assert_eq!(turns, 1, "the summary is not the person writing");
}

#[test]
fn a_line_claude_code_wrote_on_its_own_does_not_begin_a_turn() {
    let prompt = person_line(json!("please do the next thing"), json!({}));
    // A reminder, and a helper's report coming back: both carry `isMeta`.
    let reminder = person_line(
        json!("a reminder"),
        json!({ "isMeta": true, "turnCompanion": true }),
    );
    let report = person_line(
        json!("Another Claude session sent a message: All 3 tests pass."),
        json!({ "isMeta": true, "turnOrigin": "peer", "origin": { "kind": "peer", "handback": true } }),
    );
    let (turns, calls) = turns_and_calls(
        "meta",
        &[
            prompt,
            wrote_a_file(),
            reminder,
            wrote_a_file(),
            report,
            wrote_a_file(),
        ],
    );
    assert_eq!(calls, 3, "the setup: every call was noted");
    assert_eq!(turns, 1, "neither line is the person writing");
}
