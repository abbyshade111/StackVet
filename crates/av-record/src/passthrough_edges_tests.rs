//! Where the pass-through's records are kept and the longest line it reads (backlog 0961, from the first weekly
//! run of changed lines).

use super::*;
use crate::state_home_for_tests::StateHome;
use serde_json::json;

#[test]
fn the_records_are_kept_beside_the_hook_s_in_a_folder_of_their_own() {
    let state = StateHome::new("proxy-folder");
    let hooks = crate::hook_record::folder().expect("the setup: the state folder is set");
    let kept = folder().expect("a folder for the pass-through's records");
    assert_eq!(kept.file_name().unwrap(), "proxy-records");
    assert_eq!(kept.parent(), hooks.parent());
    assert!(
        kept.starts_with(state.root.join("state")),
        "{}",
        kept.display()
    );

    // One file for each app, named by a hash of its path and nothing of the app.
    let app = state.root.join("health-notes");
    let record = record_of(&app).expect("a record's path");
    assert_eq!(record.parent(), Some(kept.as_path()));
    let name = record.file_name().unwrap().to_str().unwrap().to_owned();
    assert_eq!(
        name,
        format!(
            "{}.jsonl",
            &crate::plain::sha256(app.display().to_string().as_bytes())[..16]
        )
    );
    assert!(!name.contains("health"), "{name}");
    assert_ne!(record_of(&state.root.join("other")), Some(record));
}

/// One message of exactly `len` bytes.
fn message_of(len: usize) -> Vec<u8> {
    let shell = br#"{"pad":""}"#.len();
    let line = format!(r#"{{"pad":"{}"}}"#, "x".repeat(len - shell)).into_bytes();
    assert_eq!(line.len(), len, "the setup");
    line
}

#[test]
fn a_line_of_four_megabytes_is_read_and_one_byte_more_is_not() {
    assert_eq!(MAX_LINE, 4_194_304);
    assert!(parsed(&message_of(MAX_LINE)).is_some());
    assert!(parsed(&message_of(MAX_LINE + 1)).is_none());
    // The setup for the second: it is a whole message, and only too long.
    assert!(serde_json::from_slice::<Value>(&message_of(MAX_LINE + 1)).is_ok());
}

#[test]
fn a_message_with_no_id_or_an_id_that_is_no_key_has_none() {
    assert_eq!(id_of(&json!({ "id": 7 })), Some("7".to_owned()));
    assert_eq!(id_of(&json!({ "id": "7" })), Some("\"7\"".to_owned()));
    for message in [
        json!({}),
        json!({ "id": null }),
        json!({ "id": [7] }),
        json!({ "id": { "n": 7 } }),
        json!({ "id": true }),
    ] {
        assert_eq!(id_of(&message), None, "{message}");
    }
}
