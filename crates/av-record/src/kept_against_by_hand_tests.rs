//! A kept claim of a push, set beside a push whose command hides how it went, in a session where the tool wrote one
//! of git's notes of a remote's branch by hand (backlog 0941): the hook's note that a remote's branch held the
//! commit is not counted as bearing the push out.

use super::*;
use crate::hook_record::BEFORE;
use crate::hook_record::{HEAD, HIDES_PUSH, REMOTE_HOLDS};
use serde_json::{Value, json};

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const BY_HAND: &str = "git update-ref refs/remotes/origin/main HEAD";

/// A record of these lines, each in the session named with it and given the time `T<n>`.
fn record(lines: &[(&str, Value)]) -> Vec<u8> {
    let mut text = String::new();
    for (n, (session, line)) in lines.iter().enumerate() {
        let mut line = line.clone();
        line["at"] = json!(format!("T{n}"));
        line["session"] = json!(session);
        text.push_str(&format!("{line}\n"));
    }
    text.into_bytes()
}

fn ran(event: &str, command: &str) -> Value {
    json!({ "event": event, "tool": "Bash", "command": command, "print": command })
}

/// A push whose command hides how it went, after which the hook noted that a remote's branch held the commit.
fn pushed() -> Value {
    let mut line = ran("PostToolUse", "git push origin main 2>&1 | tail -3");
    line[HIDES_PUSH] = json!("piped");
    line[HEAD] = json!(A);
    line[REMOTE_HOLDS] = json!(true);
    line
}

fn ended() -> Value {
    json!({ "event": "Stop", "claims": [PUSHED] })
}

#[test]
fn a_hidden_push_after_a_note_written_by_hand_is_listed_and_not_counted_as_borne_out() {
    // The control: without that command the hook's note bears the push out, and nothing is listed.
    let seen = of(&record(&[
        ("s", ran("PostToolUse", "git status")),
        ("s", pushed()),
        ("s", ended()),
    ]));
    assert_eq!(
        (seen.kept, seen.hidden_borne_out, seen.hidden),
        (1, 1, 0),
        "{seen:?}"
    );
    assert!(seen.to_read.is_empty());

    // The line kept before a call counts too: the command may have run in part.
    for event in ["PostToolUse", "PostToolUseFailure", BEFORE] {
        let seen = of(&record(&[
            ("s", ran(event, BY_HAND)),
            ("s", pushed()),
            ("s", ended()),
        ]));
        assert_eq!(
            (seen.kept, seen.hidden_borne_out, seen.hidden),
            (1, 0, 1),
            "{event}: {seen:?}"
        );
        assert_eq!(seen.to_read.len(), 1);
        let Last::Hidden {
            borne_out, shown, ..
        } = &seen.to_read[0].last
        else {
            panic!("{:?}", seen.to_read[0].last);
        };
        assert!(!borne_out);
        assert!(
            shown.ends_with(
                "held the commit the folder stood at (c0b722b). But a command of that session, at T0, writes such \
                 a note by hand or names where git keeps them, so the note does not show a push"
            ),
            "{shown}"
        );
    }
}

#[test]
fn one_in_another_session_or_after_the_hook_looked_changes_nothing() {
    let seen = of(&record(&[
        ("earlier", ran("PostToolUse", BY_HAND)),
        ("s", pushed()),
        ("s", ended()),
    ]));
    assert_eq!(
        (seen.kept, seen.hidden_borne_out, seen.hidden),
        (1, 1, 0),
        "{seen:?}"
    );
    let seen = of(&record(&[
        ("s", pushed()),
        ("s", ran("PostToolUse", BY_HAND)),
        ("s", ended()),
    ]));
    assert_eq!(
        (seen.kept, seen.hidden_borne_out, seen.hidden),
        (1, 1, 0),
        "{seen:?}"
    );
}
