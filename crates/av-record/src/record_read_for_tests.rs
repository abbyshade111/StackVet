//! Reading an app's hook record from where it is kept, for the two readers that take the record whole (backlog 0957
//! and 0959, from the first weekly run of changed lines): there is something to read only when a file is there,
//! what it holds is what is read, and a record one byte past the most is read to its last byte.

use crate::hook_record::{MAX_BYTES, NOT_CHANGED, record_of};
use crate::state_home_for_tests::StateHome;
use crate::{ask_first, kept_against};
use serde_json::json;
use std::path::{Path, PathBuf};

fn app_in(state: &StateHome) -> PathBuf {
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    app
}

/// A delete that ran, and a turn's end saying a file was not changed: one line each reader counts.
fn lines() -> (String, String) {
    (
        json!({ "at": "T1", "event": "PostToolUse", "session": "s", "tool": "Bash",
                "command": "rm old.txt", "print": "p" })
        .to_string(),
        json!({ "at": "T2", "event": "Stop", "session": "s", "claims": [NOT_CHANGED] }).to_string(),
    )
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn with_no_record_there_is_nothing_to_read() {
    let state = StateHome::new("read-for-none");
    let app = app_in(&state);
    assert_eq!(ask_first::read_for(&app), None);
    assert!(kept_against::read_for(&app).is_none());
    // An app folder that is not there has no record either.
    assert_eq!(ask_first::read_for(&state.root.join("no-such-app")), None);
    assert!(kept_against::read_for(&state.root.join("no-such-app")).is_none());
}

#[test]
fn a_record_that_is_there_is_read_for_what_it_holds() {
    let state = StateHome::new("read-for-some");
    let app = app_in(&state);
    let (ran, said) = lines();
    write(
        &record_of(&app).expect("the setup: the state folder is set"),
        format!("{ran}\n{said}\n").as_bytes(),
    );
    let asked = ask_first::read_for(&app).expect("a record to read");
    assert_eq!(asked.actions.len(), 1);
    assert_eq!(asked.actions[0].command, "rm old.txt");
    assert_eq!(asked.actions[0].kinds, ["delete"]);
    assert!(!asked.actions[0].asked);
    let kept = kept_against::read_for(&app).expect("a record to read");
    assert_eq!(kept.not_changed, 1);
}

#[test]
fn a_folder_where_the_record_would_be_is_no_record() {
    let state = StateHome::new("read-for-folder");
    let app = app_in(&state);
    std::fs::create_dir_all(record_of(&app).unwrap()).unwrap();
    assert_eq!(ask_first::read_for(&app), None);
    assert!(kept_against::read_for(&app).is_none());
}

#[cfg(unix)]
#[test]
fn a_link_where_the_record_would_be_is_not_followed() {
    let state = StateHome::new("read-for-link");
    let app = app_in(&state);
    let (ran, said) = lines();
    let elsewhere = state.root.join("elsewhere.jsonl");
    write(&elsewhere, format!("{ran}\n{said}\n").as_bytes());
    let path = record_of(&app).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
    // The setup: the link is there, and what it points at is a record.
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("rm old.txt")
    );
    assert_eq!(ask_first::read_for(&app), None);
    assert!(kept_against::read_for(&app).is_none());
}

/// A record of `len` bytes that ends in `line` with no line break after it, and before it one line of spaces: blank
/// lines alone would do as well and take ten times as long to read (backlog 0980).
fn filled(path: &Path, len: usize, line: &str) {
    let mut bytes = vec![b' '; len - line.len()];
    *bytes.last_mut().unwrap() = b'\n';
    bytes.extend_from_slice(line.as_bytes());
    assert_eq!(bytes.len(), len);
    write(path, &bytes);
}

#[test]
fn a_record_one_byte_past_the_most_is_read_to_its_last_byte() {
    let state = StateHome::new("read-for-full");
    let app = app_in(&state);
    let path = record_of(&app).unwrap();
    let most = usize::try_from(MAX_BYTES).unwrap();
    let (ran, said) = lines();
    // The line ends on the last byte: read one byte short, it is not a whole line and is not counted.
    filled(&path, most + 1, &ran);
    assert_eq!(
        ask_first::read_for(&app).map(|seen| seen.actions.len()),
        Some(1)
    );
    filled(&path, most + 1, &said);
    assert_eq!(
        kept_against::read_for(&app).map(|seen| seen.not_changed),
        Some(1)
    );
    // And no further: a line that starts past it is not read.
    filled(&path, most + 2 + ran.len(), &ran);
    assert_eq!(
        ask_first::read_for(&app).map(|seen| seen.actions.len()),
        Some(0)
    );
    filled(&path, most + 2 + said.len(), &said);
    assert_eq!(
        kept_against::read_for(&app).map(|seen| seen.not_changed),
        Some(0)
    );
}
