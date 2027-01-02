//! The lines of `hook_record.rs` that find an app's record and read its file, which the first weekly Mutants run
//! changed with no test of this crate noticing (backlog 0945): the tests that reach them run `sv` itself, from
//! another crate. Here the hook's command is handed its input as a value, and the state folder is one of the test's
//! own (`crate::state_home_for_tests`).

use crate::hook_record::{
    ASKED, Done, KeptEnd, MAX_BYTES, RAN, append, bytes_for, command, done_for, end_in, read,
    read_for, read_in, record_of,
};
use crate::state_home_for_tests::StateHome;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The most a record may hold and the most the hook reads of its input, written out: the code's own numbers are
/// what is tried.
const SIXTEEN_MB: usize = 16 * 1024 * 1024;
const ONE_MB: usize = 1024 * 1024;

fn app_in(state: &StateHome) -> PathBuf {
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    app
}

fn handed(event: &str, tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": event, "session_id": "session-one", "tool_name": tool, "tool_input": input })
}

fn hand(app: &Path, handed: &str) -> anyhow::Result<()> {
    command(
        &["--app".to_owned(), app.display().to_string()],
        handed.as_bytes(),
    )
}

/// The lines of the record of `app`, and the setup: that there is one.
fn lines_of(app: &Path) -> Vec<Value> {
    let path = record_of(app).expect("the state folder is set");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("the record at {}: {e}", path.display()))
        .lines()
        .map(|raw| serde_json::from_str(raw).unwrap())
        .collect()
}

#[test]
fn the_record_of_an_app_is_a_file_under_the_state_folder_named_by_nothing_of_the_app() {
    let state = StateHome::new("hook-record-of");
    let (one, two) = (state.root.join("one"), state.root.join("two"));
    let path = record_of(&one).expect("the state folder is set");
    assert_eq!(
        path.parent(),
        Some(
            state
                .root
                .join("state")
                .join(sv_frameworks::names::CONFIG_DIR)
                .join("hook-records")
                .as_path()
        )
    );
    let name = path.file_name().unwrap().to_str().unwrap();
    let key = name.strip_suffix(".jsonl").expect("a .jsonl file");
    assert_eq!(key.len(), 16, "{name}");
    assert!(key.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
    assert_ne!(
        record_of(&two),
        Some(path),
        "each app has a record of its own"
    );
}

#[test]
fn a_command_handed_to_the_hook_is_written_with_the_time_and_read_back() {
    let state = StateHome::new("hook-command");
    let app = app_in(&state);
    // Nothing yet.
    assert_eq!(bytes_for(&app), None);
    assert_eq!(done_for(&app), None);
    let none = read_for(&app, None);
    assert!(
        none.not_read
            .as_deref()
            .is_some_and(|why| why.starts_with("there is no hook record for this app")),
        "{:?}",
        none.not_read
    );

    hand(
        &app,
        &handed("PostToolUse", "Bash", json!({ "command": "ls -la" })).to_string(),
    )
    .unwrap();
    let lines = lines_of(&app);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["command"], "ls -la");
    // The time is the clock's, as `2026-12-27T10:00:00Z` is written.
    let at = lines[0]["at"].as_str().unwrap().to_owned();
    assert_eq!(at.len(), 20, "{at}");
    assert!(at.starts_with("20") && at.ends_with('Z'), "{at}");
    assert_eq!(at.as_bytes()[10], b'T', "{at}");

    let path = record_of(&app).unwrap();
    assert_eq!(bytes_for(&app), Some(std::fs::read(&path).unwrap()));
    assert_eq!(
        done_for(&app),
        Some(vec![Done::Ran {
            at,
            command: "ls -la".to_owned()
        }])
    );
    let seen = read_for(&app, None);
    assert_eq!(seen.not_read, None);
    assert_eq!((seen.commands, seen.chained, seen.broken_at), (1, 1, None));
}

#[test]
fn only_a_command_or_a_file_write_that_ended_is_listed_as_done() {
    let state = StateHome::new("hook-done");
    let app = app_in(&state);
    for (event, tool, input) in [
        ("PreToolUse", "Bash", json!({ "command": "pytest -q" })),
        (
            "PostToolUseFailure",
            "Bash",
            json!({ "command": "pytest -q" }),
        ),
        (
            "PermissionRequest",
            "Edit",
            json!({ "file_path": app.join("a.py") }),
        ),
        (
            "PostToolUse",
            "Edit",
            json!({ "file_path": app.join("a.py") }),
        ),
    ] {
        hand(&app, &handed(event, tool, input).to_string()).unwrap();
    }
    assert_eq!(lines_of(&app).len(), 4, "the setup: each is a line");
    let done = done_for(&app).unwrap();
    assert_eq!(done.len(), 2, "{done:?}");
    assert!(
        matches!(&done[0], Done::Ran { command, .. } if command == "pytest -q"),
        "{done:?}"
    );
    assert!(
        matches!(&done[1], Done::Wrote { file, .. } if file == "a.py"),
        "{done:?}"
    );
}

#[test]
fn another_tool_s_run_is_written_only_as_the_answer_to_an_asking() {
    let state = StateHome::new("hook-asked");
    let app = app_in(&state);
    let fetch = json!({ "url": "https://example.com/" });
    let ran = handed("PostToolUse", "WebFetch", fetch.clone()).to_string();
    // A record there already, so that it is read and found to hold no asking.
    hand(
        &app,
        &handed("PostToolUse", "Bash", json!({ "command": "ls" })).to_string(),
    )
    .unwrap();
    hand(&app, &ran).unwrap();
    assert_eq!(
        lines_of(&app).len(),
        1,
        "nobody was asked, so nothing is kept"
    );

    hand(
        &app,
        &handed("PermissionRequest", "WebFetch", fetch).to_string(),
    )
    .unwrap();
    hand(&app, &ran).unwrap();
    let lines = lines_of(&app);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[1]["event"], ASKED);
    assert_eq!(lines[2]["event"], RAN);
    // Answered: the same run a second time answers nothing.
    hand(&app, &ran).unwrap();
    assert_eq!(lines_of(&app).len(), 3);
}

#[test]
fn the_hook_reads_one_megabyte_of_what_it_is_handed_and_no_more() {
    let state = StateHome::new("hook-input");
    let app = app_in(&state);
    let handed = handed("PostToolUse", "Bash", json!({ "command": "ls" })).to_string();
    // Exactly the most, with spaces before it: read whole.
    let most = format!("{}{handed}", " ".repeat(ONE_MB - handed.len()));
    assert_eq!(most.len(), ONE_MB);
    hand(&app, &most).unwrap();
    assert_eq!(lines_of(&app).len(), 1);
    // One byte more: its last character is not read, and what is left is not JSON.
    let why = hand(&app, &format!(" {most}")).unwrap_err().to_string();
    assert_eq!(why, "what the hook handed over is not JSON");
    assert_eq!(lines_of(&app).len(), 1);
}

/// `len` bytes that hold nothing: one line of spaces, ended by a line break. A record of blank lines alone would do
/// as well and takes ten times as long to read, a line at a time, sixteen million times over (backlog 0980).
fn blank(len: usize) -> Vec<u8> {
    let mut bytes = vec![b' '; len];
    *bytes.last_mut().unwrap() = b'\n';
    bytes
}

/// A file at `path` of `len` bytes that ends in `line` with no line break after it, and a line of spaces before.
fn filled(path: &Path, len: usize, line: &str) {
    let mut bytes = blank(len - line.len());
    bytes.extend_from_slice(line.as_bytes());
    assert_eq!(bytes.len(), len);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// `value` as the hook would write it as a record's first line, chain and all.
fn first_line(state: &StateHome, value: Value) -> String {
    let scratch = state.root.join("one-line.jsonl");
    let _ = std::fs::remove_file(&scratch);
    append(&scratch, value).unwrap();
    std::fs::read_to_string(&scratch).unwrap().trim().to_owned()
}

#[test]
fn a_record_is_written_to_until_it_holds_sixteen_megabytes() {
    let state = StateHome::new("hook-append");
    let path = state.root.join("record.jsonl");
    std::fs::write(&path, blank(SIXTEEN_MB - 1)).unwrap();
    append(&path, json!({ "event": "Stop" })).expect("one byte short of the most is written to");
    assert!(std::fs::metadata(&path).unwrap().len() > MAX_BYTES);

    std::fs::write(&path, blank(SIXTEEN_MB)).unwrap();
    let why = append(&path, json!({ "event": "Stop" }))
        .unwrap_err()
        .to_string();
    assert!(
        why.ends_with(
            "has reached 16 MB, so nothing more is recorded; move it aside to start a new one"
        ),
        "{why}"
    );
    assert_eq!(std::fs::metadata(&path).unwrap().len(), MAX_BYTES);
}

#[test]
fn a_record_one_byte_past_the_most_is_read_to_its_last_byte() {
    let state = StateHome::new("hook-full-read");
    let app = app_in(&state);
    let line = first_line(
        &state,
        json!({
            "at": "2026-12-27T10:00:00Z", "event": "PostToolUse", "session": "session-one",
            "tool": "Bash", "command": "ls -la",
        }),
    );
    let path = record_of(&app).unwrap();
    filled(&path, SIXTEEN_MB + 1, &line);

    let seen = read(&path, None);
    assert_eq!(seen.not_read, None);
    assert_eq!(
        (seen.chained, seen.broken_at),
        (1, None),
        "the last line is read whole"
    );
    assert_eq!(bytes_for(&app).map(|b| b.len()), Some(SIXTEEN_MB + 1));
    assert_eq!(
        done_for(&app),
        Some(vec![Done::Ran {
            at: "2026-12-27T10:00:00Z".to_owned(),
            command: "ls -la".to_owned()
        }])
    );
}

#[test]
fn a_full_record_is_said_to_be_full_for_a_tool_the_person_was_asked_about() {
    let state = StateHome::new("hook-full-asked");
    let app = app_in(&state);
    let fetch = json!({ "url": "https://example.com/" });
    // The asking, as the hook writes it, is the record's last line, and ends at its last byte.
    hand(
        &app,
        &handed("PermissionRequest", "WebFetch", fetch.clone()).to_string(),
    )
    .unwrap();
    let path = record_of(&app).unwrap();
    let asking = std::fs::read_to_string(&path).unwrap().trim().to_owned();
    filled(&path, SIXTEEN_MB + 1, &asking);

    let why = hand(&app, &handed("PostToolUse", "WebFetch", fetch).to_string())
        .expect_err("the run answers an asking, so it would be written, and the record is full")
        .to_string();
    assert!(why.contains("has reached 16 MB"), "{why}");
}

#[test]
fn a_computer_with_no_folder_for_records_is_said_to_have_none() {
    let seen = read_in(None, None);
    assert_eq!(
        seen.not_read.as_deref(),
        Some(
            "this computer has no folder for sv's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set)"
        )
    );
}

#[test]
fn the_end_a_report_kept_is_read_from_its_bytes() {
    let report = json!({ "hook_record": { "tip": { "lines": 3, "chain": "abc" } } }).to_string();
    assert_eq!(
        end_in(report.as_bytes()),
        KeptEnd::At(sv_report::hook::Tip {
            lines: 3,
            chain: "abc".to_owned()
        })
    );
    assert_eq!(end_in(b"{}"), KeptEnd::NoRecord);
    assert_eq!(end_in(b"not a report"), KeptEnd::NoRecord);
    assert_eq!(
        end_in(br#"{"hook_record":{"not_read":"there is none"}}"#),
        KeptEnd::NoRecord
    );
    // It read one, and its chain held over no line.
    assert_eq!(
        end_in(br#"{"hook_record":{"commands":2,"broken_at":1}}"#),
        KeptEnd::NoEnd
    );
}
