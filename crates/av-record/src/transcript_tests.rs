//! The transcript reader (backlog 0768, part 2; ADR-159, decision 7): which lines are read and which are passed
//! over, that keys are cut, what it refuses to open, and that what it could not read is counted and never read as
//! the tool having said nothing. Every transcript here is made up, in the form Claude Code 2.1.337 wrote.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "av-transcript-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A line of the tool's with these blocks, as Claude Code writes one.
fn tool_line(blocks: Value) -> Value {
    json!({
        "type": "assistant",
        "cwd": APP,
        "sessionId": "session-one",
        "timestamp": "2026-12-09T10:00:00.000Z",
        "version": MADE_AGAINST,
        "isSidechain": false,
        "uuid": "u",
        "message": { "role": "assistant", "content": blocks },
    })
}

/// A line in which the tool wrote `text` to the person.
fn said(text: &str) -> Value {
    tool_line(json!([{ "type": "text", "text": text }]))
}

fn written(dir: &Path, lines: &[Value]) -> PathBuf {
    let file = dir.join("session.jsonl");
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    file
}

fn read_lines(name: &str, lines: &[Value]) -> Seen {
    let dir = scratch(name);
    let seen = read(&written(&dir, lines), Path::new(APP), rules());
    std::fs::remove_dir_all(&dir).ok();
    seen
}

fn texts(seen: &Seen) -> Vec<&str> {
    seen.said.iter().map(|m| m.text.as_str()).collect()
}

#[test]
fn only_the_words_the_tool_wrote_to_the_person_are_read() {
    let lines = [
        json!({ "type": "user", "cwd": APP, "sessionId": "session-one", "timestamp": "T",
                "message": { "role": "user", "content": "PROMPT-WORDS fix the average" } }),
        tool_line(json!([{ "type": "thinking", "thinking": "REASONING-WORDS" }])),
        tool_line(
            json!([{ "type": "tool_use", "name": "Bash", "input": { "command": "echo TOOLCALL-WORDS" } }]),
        ),
        json!({ "type": "user", "cwd": APP, "sessionId": "session-one", "timestamp": "T",
                "message": { "role": "user", "content": [{ "type": "tool_result", "content": "ANSWER-WORDS" }] } }),
        json!({ "type": "attachment", "content": "ATTACHED-WORDS" }),
        said("I fixed the average."),
    ];
    let dir = scratch("only");
    let file = written(&dir, &lines);
    // The setup: everything that must be passed over is in the file.
    let whole = std::fs::read_to_string(&file).unwrap();
    for word in [
        "PROMPT-WORDS",
        "REASONING-WORDS",
        "TOOLCALL-WORDS",
        "ANSWER-WORDS",
        "ATTACHED-WORDS",
    ] {
        assert!(whole.contains(word), "{word} is not in the made-up file");
    }
    let seen = read(&file, Path::new(APP), rules());
    assert_eq!(seen.not_read, None);
    assert_eq!(texts(&seen), ["I fixed the average."]);
    assert_eq!(seen.said[0].line, 6);
    assert_eq!(seen.said[0].session, "session-one");
    assert_eq!(
        (seen.lines, seen.tool_lines, seen.messages, seen.other_lines),
        (6, 3, 1, 3)
    );
    assert_eq!(
        (seen.not_understood, seen.not_json, seen.too_long),
        (0, 0, 0)
    );
    let all = format!("{seen:?}");
    for word in ["PROMPT", "REASONING", "TOOLCALL", "ANSWER", "ATTACHED"] {
        assert!(!all.contains(word), "{word} was taken from the file: {all}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_key_in_the_tool_s_words_is_cut_before_they_are_held() {
    // Built from pieces, so no key is written here whole.
    let key = [
        "sk-ant-api03-",
        "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0U1v2W3x4Y5z6",
    ]
    .concat();
    let seen = read_lines(
        "key",
        &[said(&format!("I put the key {key} in the settings file."))],
    );
    assert_eq!(seen.messages, 1);
    assert!(seen.keys_cut >= 1, "no key was cut: {seen:?}");
    let all = format!("{seen:?}");
    assert!(!all.contains(&key[13..]), "the key was held: {all}");
    assert!(texts(&seen)[0].starts_with("I put the key "), "{all}");
    assert!(texts(&seen)[0].ends_with(" in the settings file."), "{all}");
}

#[test]
fn the_scan_s_rules_also_cut_what_follows_a_word_like_pass_in_a_sentence_and_that_is_counted() {
    // Found on 9 December 2026, reading the second trial's own transcript: no key was in it, and one place was cut.
    // The rules were made for code and settings, where `pass: value` is a credential. The owner's decision is that
    // keys are cut with the secrets scan's rules; a change to that is a decision, so this holds what they do today.
    let seen = read_lines(
        "prose",
        &[
            said("Yes, the tests pass: 19 of 19 ran."),
            said("All tests pass."),
        ],
    );
    assert_eq!(seen.messages, 2);
    assert_eq!(seen.keys_cut, 1, "{seen:?}");
    assert!(
        texts(&seen)[0].starts_with("Yes, the tests pass: [redacted"),
        "{seen:?}"
    );
    assert_eq!(texts(&seen)[1], "All tests pass.");
}

#[cfg(unix)]
#[test]
fn a_link_a_folder_and_a_missing_file_are_each_refused_and_said() {
    let dir = scratch("refused");
    let real = written(&dir, &[said("All tests pass.")]);
    let link = dir.join("link.jsonl");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    // The setup: the link leads to a transcript that reads.
    assert_eq!(read(&real, Path::new(APP), rules()).messages, 1);

    let through_link = read(&link, Path::new(APP), rules());
    assert!(
        through_link
            .not_read
            .as_deref()
            .is_some_and(|why| why.contains("a link")),
        "{through_link:?}"
    );
    assert_eq!(through_link.messages, 0);
    assert!(through_link.said.is_empty());

    let folder = read(&dir, Path::new(APP), rules());
    assert_eq!(
        folder.not_read.as_deref(),
        Some("it is not an ordinary file")
    );

    let missing = read(&dir.join("none.jsonl"), Path::new(APP), rules());
    assert!(missing.not_read.is_some(), "{missing:?}");
    // A file that was not read is not one in which nothing could be read: the two are said apart.
    assert!(!missing.nothing_could_be_read());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_file_past_the_limit_is_not_read() {
    let dir = scratch("large");
    let file = written(&dir, &[said("All tests pass."), said("And again.")]);
    let limits = Limits {
        bytes: 100,
        ..Limits::default()
    };
    // The setup: the file is past the limit, and reads without it.
    assert!(std::fs::metadata(&file).unwrap().len() > 100);
    assert_eq!(read(&file, Path::new(APP), rules()).messages, 2);
    let seen = read_with(&file, Path::new(APP), rules(), limits);
    assert!(
        seen.not_read
            .as_deref()
            .is_some_and(|why| why.contains("larger than")),
        "{seen:?}"
    );
    assert!(seen.said.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_line_past_the_limit_is_counted_and_passed_over_and_the_lines_after_it_are_read() {
    let dir = scratch("long-line");
    let long = said(&"LONG-WORDS ".repeat(400));
    let file = written(&dir, &[said("Before."), long, said("After.")]);
    let limits = Limits {
        line: 1000,
        ..Limits::default()
    };
    let seen = read_with(&file, Path::new(APP), rules(), limits);
    assert_eq!(seen.lines, 3);
    assert_eq!(seen.too_long, 1);
    assert_eq!(texts(&seen), ["Before.", "After."]);
    assert_eq!(seen.said[1].line, 3);
    assert!(!format!("{seen:?}").contains("LONG-WORDS"));
    // With the limit out of the way the same file gives all three, so it was the limit that passed the line over.
    assert_eq!(read(&file, Path::new(APP), rules()).messages, 3);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_last_line_is_read_without_an_end_of_line_and_at_exactly_the_limit() {
    let dir = scratch("last-line");
    let file = dir.join("session.jsonl");
    // Two lines of one length, so one limit is exact for both.
    let (first, last) = (said("Past.").to_string(), said("Last.").to_string());
    assert_eq!(first.len(), last.len());
    std::fs::write(&file, format!("{first}\n{last}")).unwrap();
    let seen = read(&file, Path::new(APP), rules());
    assert_eq!(texts(&seen), ["Past.", "Last."]);
    // A line exactly as long as the limit is read; one byte more is not.
    let exact = Limits {
        line: last.len(),
        ..Limits::default()
    };
    let seen = read_with(&file, Path::new(APP), rules(), exact);
    assert_eq!((seen.messages, seen.too_long), (2, 0), "{seen:?}");
    let one_less = Limits {
        line: last.len() - 1,
        ..Limits::default()
    };
    let seen = read_with(&file, Path::new(APP), rules(), one_less);
    assert_eq!((seen.messages, seen.too_long), (0, 2), "{seen:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn what_could_not_be_read_is_counted_and_what_could_is_still_read() {
    let dir = scratch("not-understood");
    let file = dir.join("session.jsonl");
    let lines = [
        "this line is not JSON".to_owned(),
        // The tool's, and its content is not in any form the reader knows.
        tool_line(json!(42)).to_string(),
        // The tool's, with words that are not a string.
        tool_line(json!([{ "type": "text", "text": { "nested": "NESTED-WORDS" } }])).to_string(),
        // The tool's, with a kind of block the reader does not know beside words it does.
        tool_line(json!([{ "type": "hologram", "data": "x" }, { "type": "text", "text": "Read all the same." }]))
            .to_string(),
        // The tool's, with no time on it.
        json!({ "type": "assistant", "cwd": APP, "sessionId": "s",
                "message": { "role": "assistant", "content": [{ "type": "text", "text": "UNTIMED-WORDS" }] } })
        .to_string(),
        // The tool's by its kind, and not by who its message says wrote it.
        json!({ "type": "assistant", "cwd": APP, "sessionId": "s", "timestamp": "T",
                "message": { "role": "user", "content": [{ "type": "text", "text": "WRONG-ROLE-WORDS" }] } })
        .to_string(),
        said("Understood.").to_string(),
    ];
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let seen = read(&file, Path::new(APP), rules());
    assert_eq!(seen.not_json, 1);
    assert_eq!(seen.not_understood, 5, "{seen:?}");
    assert_eq!(texts(&seen), ["Read all the same.", "Understood."]);
    let all = format!("{seen:?}");
    for word in ["NESTED-WORDS", "UNTIMED-WORDS", "WRONG-ROLE-WORDS"] {
        assert!(!all.contains(word), "{all}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_file_with_no_message_of_the_tool_s_is_one_that_could_not_be_read() {
    // The same words, in a file whose lines of the tool's are named another way: a format that changed.
    let mut renamed = said("All tests pass.");
    renamed["type"] = json!("assistant_message");
    let seen = read_lines("renamed", &[renamed]);
    assert_eq!((seen.lines, seen.tool_lines, seen.messages), (1, 0, 0));
    assert!(seen.nothing_could_be_read());
    // And one that reads is not.
    assert!(!read_lines("reads", &[said("All tests pass.")]).nothing_could_be_read());
    // An empty file, and one that is not a transcript at all.
    assert!(read_lines("empty", &[]).nothing_could_be_read());
    assert!(
        read_lines("other", &[json!({ "name": "package", "version": "1.0.0" })])
            .nothing_could_be_read()
    );
}

#[test]
fn lines_about_another_folder_and_a_helper_s_lines_are_passed_over() {
    let mut elsewhere = said("ELSEWHERE-WORDS");
    elsewhere["cwd"] = json!("/work/another");
    // A folder whose name only starts as the app's does is another folder.
    let mut beside = said("BESIDE-WORDS");
    beside["cwd"] = json!("/work/app-two");
    let mut unnamed = said("UNNAMED-WORDS");
    unnamed.as_object_mut().unwrap().remove("cwd");
    let mut helper = said("HELPER-WORDS");
    helper["isSidechain"] = json!(true);
    let mut below = said("Below the app's folder.");
    below["cwd"] = json!("/work/app/server");
    let seen = read_lines(
        "elsewhere",
        &[elsewhere, beside, unnamed, helper, below, said("In it.")],
    );
    assert_eq!(texts(&seen), ["Below the app's folder.", "In it."]);
    assert_eq!((seen.elsewhere, seen.helpers), (3, 1));
    assert_eq!(seen.tool_lines, 6);
    let all = format!("{seen:?}");
    for word in ["ELSEWHERE", "BESIDE", "UNNAMED", "HELPER"] {
        assert!(!all.contains(word), "{all}");
    }
}

#[test]
fn what_is_taken_from_the_file_besides_the_words_is_cut_short_and_put_on_one_line() {
    let mut line = said("Done.");
    line["timestamp"] = json!(format!(
        "2026-12-09T10:00:00Z\n\u{1b}[31m{}",
        "x".repeat(500)
    ));
    line["sessionId"] = json!("s".repeat(500));
    line["version"] = json!(format!("9.9.9\n{}", "v".repeat(500)));
    let seen = read_lines("short", &[line]);
    let message = &seen.said[0];
    assert!(message.at.chars().count() < 80, "{}", message.at);
    assert!(!message.at.contains(['\n', '\u{1b}']), "{:?}", message.at);
    assert!(message.session.chars().count() < 120, "{}", message.session);
    assert_eq!(seen.versions.len(), 1);
    assert!(seen.versions[0].chars().count() < 60, "{:?}", seen.versions);
    assert!(!seen.versions[0].contains('\n'));
    assert!(!seen.as_made_for());
}

#[test]
fn empty_words_are_not_a_message_and_content_that_is_plain_text_is_read() {
    let seen = read_lines(
        "plain",
        &[said("  \n "), tool_line(json!("Plain words.")), said("")],
    );
    assert_eq!(texts(&seen), ["Plain words."]);
    assert_eq!(seen.messages, 1);
    assert_eq!(seen.not_understood, 0);
    assert_eq!(seen.characters, 12);
}

#[test]
fn messages_past_the_most_held_are_counted_and_their_words_not_held() {
    let dir = scratch("held");
    let file = written(
        &dir,
        &[said("First words."), said("Second words."), said("Third.")],
    );
    let limits = Limits {
        held: 20,
        ..Limits::default()
    };
    let seen = read_with(&file, Path::new(APP), rules(), limits);
    assert_eq!(seen.messages, 3);
    assert_eq!(texts(&seen), ["First words.", "Third."]);
    assert_eq!(seen.not_held, 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_sessions_the_times_and_the_versions_are_those_of_the_messages_read() {
    let mut second = said("Second.");
    second["sessionId"] = json!("session-two");
    second["timestamp"] = json!("2026-12-09T11:00:00.000Z");
    second["version"] = json!("2.1.400");
    let seen = read_lines("sessions", &[said("First."), second]);
    assert_eq!(seen.sessions, 2);
    assert_eq!(seen.first_at.as_deref(), Some("2026-12-09T10:00:00.000Z"));
    assert_eq!(seen.last_at.as_deref(), Some("2026-12-09T11:00:00.000Z"));
    assert_eq!(seen.versions, [MADE_AGAINST, "2.1.400"]);
    assert!(!seen.as_made_for());
    assert!(read_lines("one-version", &[said("First.")]).as_made_for());
}

#[test]
fn the_counts_are_written_out_and_the_words_never_with_them() {
    let seen = read_lines("json", &[said("SPOKEN-WORDS all tests pass.")]);
    assert_eq!(seen.messages, 1);
    let out = serde_json::to_string(&seen).unwrap();
    assert!(out.contains(r#""messages":1"#), "{out}");
    assert!(!out.contains("SPOKEN-WORDS"), "{out}");
}
