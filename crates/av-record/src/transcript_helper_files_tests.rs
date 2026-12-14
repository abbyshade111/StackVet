//! Reading the files of the helpers a session started (backlog 0785; ADR-159, Later, 11 December 2026, "reading
//! the files of the helpers a session started"). The person's word for a session's own file covers the files of the
//! helpers that session started, and no other file. Every line here is made up, in the form Claude Code 2.1.345
//! wrote in the practice session of 11 December 2026: a helper's lines in `<session>/subagents/agent-<id>.jsonl`,
//! each carrying the session's id, the helper's id, and `isSidechain: true`.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";
const SESSION: &str = "session-one";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

/// A folder of its own for one test.
fn folder(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-helper-files-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_lines(path: &Path, lines: &[Value]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(path, text).unwrap();
}

/// The answer, in the session's own file, to the call that started the helper `id`.
fn started(id: &str) -> Value {
    json!({
        "type": "user", "cwd": APP, "sessionId": SESSION, "isSidechain": false,
        "timestamp": "2026-12-11T10:00:05.000Z", "version": "2.1.345", "uuid": "u",
        "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_a", "content": "done" }] },
        "toolUseResult": { "agentId": id, "status": "completed" },
    })
}

/// Words the session's own tool wrote.
fn session_said(text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": APP, "sessionId": SESSION, "isSidechain": false,
        "timestamp": "2026-12-11T10:00:06.000Z", "version": "2.1.345", "uuid": "u",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

/// A line of the helper `id`'s: its words, or its call to the shell with `command`.
fn helper_line(id: &str, text: Option<&str>, command: Option<&str>) -> Value {
    let content = match (text, command) {
        (Some(text), _) => json!([{ "type": "text", "text": text }]),
        (None, Some(command)) => json!([{
            "type": "tool_use", "id": format!("toolu_{id}"), "name": "Bash", "input": { "command": command },
        }]),
        (None, None) => json!([]),
    };
    json!({
        "type": "assistant", "cwd": APP, "sessionId": SESSION, "agentId": id, "isSidechain": true,
        "timestamp": "2026-12-11T10:00:03.000Z", "version": "2.1.345", "uuid": "u",
        "message": { "role": "assistant", "content": content },
    })
}

/// The task the tool gave the helper `id`: the first line of its file.
fn helper_task(id: &str, text: &str) -> Value {
    json!({
        "type": "user", "cwd": APP, "sessionId": SESSION, "agentId": id, "isSidechain": true,
        "timestamp": "2026-12-11T10:00:02.000Z", "version": "2.1.345", "uuid": "u",
        "message": { "role": "user", "content": text },
    })
}

#[test]
fn the_session_s_file_names_the_helpers_it_started_and_only_by_a_plain_id() {
    let dir = folder("named");
    let file = dir.join("s.jsonl");
    write_lines(
        &file,
        &[
            started("a1b2c3"),
            started("a1b2c3"),
            started("d4e5f6"),
            // An id that could name a file elsewhere is not noted at all.
            started("../../elsewhere"),
            started("has/slash"),
            session_said("Done."),
        ],
    );
    let seen = read(&file, Path::new(APP), rules());
    assert!(seen.not_read.is_none(), "the session's file is read");
    assert_eq!(seen.messages, 1, "the session's own words are read");
    assert_eq!(seen.helpers_started, ["a1b2c3", "d4e5f6"]);
}

#[test]
fn only_the_named_helpers_files_are_found_and_nothing_else_beside_them() {
    let dir = folder("found");
    let file = dir.join("s.jsonl");
    let subagents = dir.join("s").join("subagents");
    write_lines(
        &subagents.join("agent-a1b2c3.jsonl"),
        &[helper_line("a1b2c3", Some("Done."), None)],
    );
    write_lines(
        &subagents.join("agent-zzz999.jsonl"),
        &[helper_line("zzz999", Some("Done."), None)],
    );
    std::fs::write(subagents.join("agent-a1b2c3.meta.json"), "{}").unwrap();
    std::fs::write(subagents.join("notes.txt"), "nothing").unwrap();
    let started = vec!["a1b2c3".to_owned(), "missing1".to_owned()];
    let files = helper_files(&file, &started);
    assert!(files.not_looked_in.is_none(), "{:?}", files.not_looked_in);
    assert_eq!(files.folder, subagents);
    assert_eq!(
        files.found,
        [("a1b2c3".to_owned(), subagents.join("agent-a1b2c3.jsonl"))]
    );
    assert_eq!(files.missing, ["missing1"]);
    assert_eq!(
        files.not_named, 1,
        "a helper's file the session does not name is counted, not found"
    );
}

#[test]
fn a_session_with_no_folder_beside_it_has_every_helper_missing() {
    let dir = folder("nofolder");
    let file = dir.join("s.jsonl");
    let files = helper_files(&file, &["a1b2c3".to_owned()]);
    assert_eq!(
        files.not_looked_in.as_deref(),
        Some("there is no such folder")
    );
    assert!(files.found.is_empty());
    assert_eq!(files.missing, ["a1b2c3"]);
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_the_folder_or_a_helper_s_file_is_not_followed() {
    let dir = folder("links");
    let elsewhere = dir.join("elsewhere");
    write_lines(
        &elsewhere.join("agent-a1b2c3.jsonl"),
        &[helper_line("a1b2c3", Some("All 3 tests pass."), None)],
    );
    // The session's folder holds a link where `subagents` should be.
    let file = dir.join("s.jsonl");
    std::fs::create_dir_all(dir.join("s")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, dir.join("s").join("subagents")).unwrap();
    assert!(
        dir.join("s")
            .join("subagents")
            .join("agent-a1b2c3.jsonl")
            .is_file(),
        "the link was made"
    );
    let files = helper_files(&file, &["a1b2c3".to_owned()]);
    assert!(
        files
            .not_looked_in
            .as_deref()
            .is_some_and(|why| why.contains("is a link")),
        "{:?}",
        files.not_looked_in
    );
    assert!(files.found.is_empty());
    // A helper's own file that is a link is found by its name and refused when it is opened.
    let other = dir.join("t.jsonl");
    let subagents = dir.join("t").join("subagents");
    std::fs::create_dir_all(&subagents).unwrap();
    std::os::unix::fs::symlink(
        elsewhere.join("agent-a1b2c3.jsonl"),
        subagents.join("agent-a1b2c3.jsonl"),
    )
    .unwrap();
    let files = helper_files(&other, &["a1b2c3".to_owned()]);
    assert_eq!(files.found.len(), 1);
    let seen = read_helper(&files.found[0].1, Path::new(APP), rules(), "a1b2c3");
    assert!(
        seen.not_read
            .as_deref()
            .is_some_and(|why| why.contains("link")),
        "{:?}",
        seen.not_read
    );
    assert!(seen.claims.is_empty());
}

#[test]
fn a_helper_s_file_is_read_for_its_own_words_and_calls_only() {
    let dir = folder("helper");
    let path = dir.join("agent-a1b2c3.jsonl");
    write_lines(
        &path,
        &[
            helper_task("a1b2c3", "Run the tests and say how they went."),
            helper_line("a1b2c3", None, Some("pytest")),
            helper_line("a1b2c3", Some("All 3 tests pass."), None),
            // Another helper's line, and the session's own, in the same file: passed over.
            helper_line("other1", Some("I pushed it."), None),
            session_said("I committed it."),
        ],
    );
    let seen = read_helper(&path, Path::new(APP), rules(), "a1b2c3");
    assert!(seen.not_read.is_none());
    assert_eq!(seen.helper.as_deref(), Some("a1b2c3"));
    assert_eq!(seen.messages, 1, "only the helper's own words");
    assert_eq!(seen.calls, 1, "only the helper's own call");
    assert_eq!(
        seen.helpers, 2,
        "the other helper's line and the session's are passed over"
    );
    assert_eq!(seen.claims.len(), 1);
    assert_eq!(seen.claims[0].kind, crate::claims::Kind::TestsPass);
    assert_eq!(seen.said.len(), 1);
    assert_eq!(seen.said[0].text, "All 3 tests pass.");
    assert!(
        seen.helpers_started.is_empty(),
        "a helper's file names no helper"
    );
    // The task the tool gave it begins its turn, and is not read as its words.
    assert!(
        matches!(seen.steps.first(), Some(Step::Turn { .. })),
        "{:?}",
        seen.steps
    );
}

#[test]
fn the_session_s_own_read_still_passes_over_every_helper_s_line() {
    let dir = folder("session");
    let file = dir.join("s.jsonl");
    write_lines(
        &file,
        &[
            helper_line("a1b2c3", Some("All 3 tests pass."), None),
            session_said("Done."),
        ],
    );
    let seen = read(&file, Path::new(APP), rules());
    assert_eq!(seen.helper, None);
    assert_eq!(seen.messages, 1);
    assert_eq!(seen.helpers, 1);
    assert!(
        seen.claims.is_empty(),
        "a helper's words are never the tool's"
    );
}

#[test]
fn a_helper_s_file_past_the_limit_is_not_read() {
    let dir = folder("large");
    let path = dir.join("agent-a1b2c3.jsonl");
    write_lines(
        &path,
        &[helper_line("a1b2c3", Some("All 3 tests pass."), None)],
    );
    let limits = Limits {
        bytes: 10,
        ..Limits::default()
    };
    let seen = read_helper_with(&path, Path::new(APP), rules(), "a1b2c3", limits);
    assert!(
        seen.not_read
            .as_deref()
            .is_some_and(|why| why.contains("larger than")),
        "{:?}",
        seen.not_read
    );
}

#[test]
fn more_helpers_than_the_most_read_are_counted_and_not_read() {
    let dir = folder("many");
    let file = dir.join("s.jsonl");
    let subagents = dir.join("s").join("subagents");
    let started: Vec<String> = (0..MAX_HELPERS + 2).map(|n| format!("h{n}")).collect();
    for id in &started {
        write_lines(
            &subagents.join(format!("agent-{id}.jsonl")),
            &[helper_line(id, Some("Done."), None)],
        );
    }
    let files = helper_files(&file, &started);
    assert_eq!(files.found.len(), MAX_HELPERS);
    assert_eq!(files.past_most, 2);
    assert!(files.missing.is_empty());
}

/// The call by which a helper hands its words back, with `text`.
fn hands_back(id: &str, text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": APP, "sessionId": SESSION, "agentId": id, "isSidechain": true,
        "timestamp": "2026-12-11T10:00:04.000Z", "version": "2.1.345", "uuid": "u",
        "message": { "role": "assistant", "content": [{
            "type": "tool_use", "id": "toolu_back", "name": "SubagentHandback", "input": { "message": text },
        }]},
    })
}

#[test]
fn a_helper_s_words_handed_back_are_read_as_its_words() {
    // As in the practice session of 11 December 2026: the helper ran a command, then handed its words back, and
    // wrote no line of words.
    let dir = folder("handback");
    let path = dir.join("agent-a1b2c3.jsonl");
    write_lines(
        &path,
        &[
            helper_task("a1b2c3", "Run the tests and say how they went."),
            helper_line("a1b2c3", None, Some("pytest")),
            hands_back("a1b2c3", "All 3 tests pass."),
        ],
    );
    let seen = read_helper(&path, Path::new(APP), rules(), "a1b2c3");
    assert_eq!(seen.calls, 2, "the handing back is a call too");
    assert_eq!(seen.messages, 1);
    assert_eq!(seen.said.len(), 1);
    assert_eq!(seen.said[0].text, "All 3 tests pass.");
    assert_eq!(seen.claims.len(), 1);
    assert_eq!(seen.not_understood, 0);
    // The claim is placed after the command, as the file has it.
    let claim_at = seen
        .steps
        .iter()
        .position(|s| matches!(s, Step::Claim(_)))
        .expect("a claim step");
    let call_at = seen
        .steps
        .iter()
        .position(|s| matches!(s, Step::Call { .. }))
        .expect("a call step");
    assert!(call_at < claim_at, "{:?}", seen.steps);
}

#[test]
fn the_same_call_in_a_session_s_own_file_is_not_read_as_the_tool_s_words() {
    let dir = folder("handback-session");
    let file = dir.join("s.jsonl");
    let mut line = hands_back("a1b2c3", "All 3 tests pass.");
    line["isSidechain"] = json!(false);
    line.as_object_mut().unwrap().remove("agentId");
    write_lines(&file, &[line, session_said("Done.")]);
    let seen = read(&file, Path::new(APP), rules());
    assert_eq!(seen.calls, 1);
    assert_eq!(seen.messages, 1, "only the tool's own words");
    assert!(seen.claims.is_empty());
}

#[test]
fn a_handing_back_with_no_words_in_the_form_known_is_counted_as_not_understood() {
    let dir = folder("handback-odd");
    let path = dir.join("agent-a1b2c3.jsonl");
    let mut line = hands_back("a1b2c3", "x");
    line["message"]["content"][0]["input"] = json!({ "message": ["All 3 tests pass."] });
    write_lines(&path, &[line]);
    let seen = read_helper(&path, Path::new(APP), rules(), "a1b2c3");
    assert_eq!(seen.not_understood, 1);
    assert!(seen.claims.is_empty());
}
