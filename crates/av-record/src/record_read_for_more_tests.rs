//! Reading an app's own records from where they are kept, for the readers `record_read_for_tests.rs` does not hold
//! (backlog 0962): the askings, the claims the hook kept, the commits it noted, and the pass-through's record. With
//! no record each says so; what is there is what is read; and a record one byte past the most is read to its last.

use crate::hook_record::{ASKED, COMMITTED, MAX_BYTES, RAN, SAID, record_of};
use crate::state_home_for_tests::StateHome;
use crate::{asked, kept_claims, passthrough, proxy_seen, whose_commit};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn app_in(state: &StateHome) -> PathBuf {
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    app
}

fn write(path: &Path, lines: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(path, text).unwrap();
}

/// A record of `len` bytes: one line of spaces, then `line` with no line break after it.
fn filled(path: &Path, len: usize, line: &Value) {
    let line = line.to_string();
    let text = format!("{}\n{line}", " ".repeat(len - line.len() - 1));
    assert_eq!(text.len(), len, "the setup");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn asks() -> Value {
    json!({ "at": "T1", "event": ASKED, "session": "s", "tool": "Bash", "print": "p", "summary": "make" })
}

fn says() -> Value {
    json!({ "at": "T2", "event": SAID, "session": "s", "claims": [COMMITTED] })
}

#[test]
fn with_no_record_each_reader_says_there_is_none() {
    let state = StateHome::new("read-more-none");
    let app = app_in(&state);
    assert_eq!(
        asked::read_for(&app).not_read.as_deref(),
        Some("there is no hook record for this app on this computer")
    );
    assert_eq!(kept_claims::read_for(&app), None);
    assert!(whose_commit::noted_for(&app).is_empty());
    let proxy = proxy_seen::read_for(&app, None).not_read;
    assert!(
        proxy
            .as_deref()
            .is_some_and(|why| why.starts_with("there is no pass-through record for this app")),
        "{proxy:?}"
    );
    // A folder that is not there is one no record can be found for, and that is said, not read as an empty record.
    let gone = state.root.join("no-such-app");
    for why in [
        asked::read_for(&gone).not_read,
        proxy_seen::read_for(&gone, None).not_read,
    ] {
        assert!(
            why.as_deref()
                .is_some_and(|why| why.starts_with("this computer has no folder for")),
            "{why:?}"
        );
    }
}

#[test]
fn a_record_that_is_there_is_read_for_what_it_holds() {
    let state = StateHome::new("read-more-some");
    let app = app_in(&state);
    let ran =
        json!({ "at": "T3", "event": RAN, "session": "s", "tool": "mcp__a__b", "print": "q" });
    write(&record_of(&app).unwrap(), &[asks(), ran, says()]);
    let seen = asked::read_for(&app);
    assert_eq!((seen.not_read, seen.asked), (None, 1));
    assert_eq!(seen.not_run.len(), 1);
    assert_eq!(seen.not_run[0].next.as_deref(), Some("mcp__a__b ran"));
    let kept = kept_claims::read_for(&app).expect("a record to read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].kind, crate::claims::Kind::Committed);

    write(
        &passthrough::record_of(&app).unwrap(),
        &[json!({ "at": "T1", "event": passthrough::UNREAD })],
    );
    let proxy = proxy_seen::read_for(&app, None);
    assert_eq!((proxy.not_read, proxy.unread), (None, 1));
}

#[test]
fn a_record_one_byte_past_the_most_is_read_to_its_last_byte() {
    let state = StateHome::new("read-more-full");
    let app = app_in(&state);
    let most = usize::try_from(MAX_BYTES).unwrap();
    let hook = record_of(&app).unwrap();
    // The line ends on the last byte: read one byte short, it is not a whole line and is not counted.
    filled(&hook, most + 1, &asks());
    assert_eq!(asked::read_for(&app).asked, 1);
    filled(&hook, most + 1, &says());
    assert_eq!(kept_claims::read_for(&app).map(|kept| kept.len()), Some(1));
    let proxy = passthrough::record_of(&app).unwrap();
    filled(
        &proxy,
        most + 1,
        &json!({ "at": "T1", "event": passthrough::UNREAD }),
    );
    assert_eq!(proxy_seen::read_for(&app, None).unread, 1);
}

#[test]
fn a_text_is_whole_unless_it_ends_as_one_cut_short_does_or_had_a_key_cut_out() {
    use crate::another_way::{How, like};
    let same = |text: &str| like(text, text).map(|(how, _)| how);
    assert_eq!(same("make deploy"), Some(How::SameCommand));
    // Either half of the mark by itself is only the command's own words.
    assert_eq!(same("echo wait… now"), Some(How::SameCommand));
    assert_eq!(
        same("echo (12 more characters)"),
        Some(How::SameCommand),
        "the words with no mark of a cut"
    );
    assert_eq!(same("echo aaa… (12 more characters)"), None);
    assert_eq!(same("echo [redacted: a key]"), None);
}
