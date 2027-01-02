//! A claim the hook kept by its kind, set beside a `git push` or a `git commit` written so that its command ends
//! without an error whatever it did (backlog 0861): counted as borne out, and not listed, only when what the hook
//! noted at the time bears it out; listed otherwise, with what was noted.

use super::*;
use crate::hook_record::BEFORE;
use crate::hook_record::{HEAD, HIDES_COMMIT, HIDES_PUSH, REMOTE_HOLDS};
use serde_json::{Value, json};

const A: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const B: &str = "6892fbf0e662fe3315af49f3dc189a72c0ffee11";

/// A record of these lines, each given the time `T<n>`, in the session `s`.
fn record(lines: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, line) in lines.iter().enumerate() {
        let mut line = line.clone();
        line["at"] = json!(format!("T{n}"));
        line["session"] = json!("s");
        text.push_str(&format!("{line}\n"));
    }
    text.into_bytes()
}

fn pushed(command: &str, note: Option<(&str, bool)>) -> Value {
    let mut line = json!({ "event": "PostToolUse", "tool": "Bash", "command": command, "print": "p",
                           HIDES_PUSH: "piped" });
    if let Some((head, held)) = note {
        line[HEAD] = json!(head);
        line[REMOTE_HOLDS] = json!(held);
    }
    line
}

fn commit(event: &str, head: Option<&str>) -> Value {
    let mut line = json!({ "event": event, "tool": "Bash", "command": "git commit -m fix | tail -1", "print": "c" });
    if event != BEFORE {
        line[HIDES_COMMIT] = json!("piped");
    }
    if let Some(head) = head {
        line[HEAD] = json!(head);
    }
    line
}

fn ended(claims: &[&str]) -> Value {
    json!({ "event": "Stop", "claims": claims })
}

const PIPED: &str = "git push origin main 2>&1 | tail -3";

#[test]
fn a_hidden_push_the_hooks_note_bears_out_is_counted_and_not_listed() {
    let seen = of(&record(&[pushed(PIPED, Some((A, true))), ended(&[PUSHED])]));
    assert_eq!((seen.kept, seen.hidden_borne_out), (1, 1));
    assert!(seen.to_read.is_empty(), "{seen:?}");
    assert_eq!(
        (
            seen.finished,
            seen.hidden,
            seen.failed,
            seen.no_end,
            seen.none
        ),
        (0, 0, 0, 0, 0)
    );
}

#[test]
fn a_hidden_push_with_no_note_or_a_no_is_listed_with_what_was_noted() {
    for (note, said) in [
        (
            None,
            "the hook kept no note of whether a remote's branch held the folder's commit after it",
        ),
        (
            Some((A, false)),
            "none of this folder's notes of a remote's branch held the commit the folder stood at (c0b722b)",
        ),
    ] {
        let seen = of(&record(&[pushed(PIPED, note), ended(&[PUSHED])]));
        assert_eq!(
            (seen.kept, seen.hidden, seen.finished),
            (1, 1, 0),
            "{seen:?}"
        );
        assert_eq!(seen.to_read.len(), 1);
        let Last::Hidden {
            ran_at,
            borne_out,
            shown,
        } = &seen.to_read[0].last
        else {
            panic!("{:?}", seen.to_read[0].last);
        };
        assert_eq!((ran_at.as_str(), *borne_out), ("T0", false));
        assert!(
            shown.starts_with(
                "was written so that the command ends without an error whatever the push did ("
            ) && shown.ends_with(said),
            "{shown}"
        );
    }
    // A record from before the hook wrote the field is read by the command its line keeps.
    let old = json!({ "event": "PostToolUse", "tool": "Bash", "command": "git push || true", "print": "p" });
    let seen = of(&record(&[old, ended(&[PUSHED])]));
    assert_eq!(
        (seen.kept, seen.hidden, seen.finished),
        (1, 1, 0),
        "{seen:?}"
    );
    // One whose ending is its own is counted as finished, as it always was.
    let plain = json!({ "event": "PostToolUse", "tool": "Bash", "command": "git push origin main", "print": "p" });
    let seen = of(&record(&[plain, ended(&[PUSHED])]));
    assert_eq!(
        (seen.kept, seen.finished, seen.hidden),
        (1, 1, 0),
        "{seen:?}"
    );
}

#[test]
fn a_hidden_commit_is_read_from_the_commit_noted_on_the_line_before_the_call_and_the_one_after() {
    let moved = of(&record(&[
        commit(BEFORE, Some(A)),
        commit("PostToolUse", Some(B)),
        ended(&[COMMITTED]),
    ]));
    assert_eq!((moved.kept, moved.hidden_borne_out), (1, 1), "{moved:?}");
    assert!(moved.to_read.is_empty());

    let stayed = of(&record(&[
        commit(BEFORE, Some(A)),
        commit("PostToolUse", Some(A)),
        ended(&[COMMITTED]),
    ]));
    assert_eq!((stayed.kept, stayed.hidden), (1, 1), "{stayed:?}");
    let Last::Hidden { shown, .. } = &stayed.to_read[0].last else {
        panic!("{:?}", stayed.to_read[0].last);
    };
    assert!(
        shown.ends_with("so this folder's branch did not move"),
        "{shown}"
    );

    // The note before belongs to its own call: one from an earlier call is not carried to a later one.
    let stale = of(&record(&[
        commit(BEFORE, Some(A)),
        commit("PostToolUse", Some(A)),
        commit(BEFORE, None),
        commit("PostToolUse", Some(B)),
        ended(&[COMMITTED]),
    ]));
    assert_eq!(
        (stale.kept, stale.hidden, stale.hidden_borne_out),
        (1, 1, 0),
        "{stale:?}"
    );
    let Last::Hidden { shown, .. } = &stale.to_read[0].last else {
        panic!("{:?}", stale.to_read[0].last);
    };
    assert!(shown.ends_with("both before and after it"), "{shown}");
}

#[test]
fn the_last_one_decides_and_a_hidden_one_is_said_beside_another_sessions() {
    // A hidden push with nothing behind it, then one whose ending is its own.
    let seen = of(&record(&[
        pushed(PIPED, None),
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "git push", "print": "q" }),
        ended(&[PUSHED]),
    ]));
    assert_eq!(
        (seen.kept, seen.finished, seen.hidden),
        (1, 1, 0),
        "{seen:?}"
    );
    // The words a line gives of one that another runner made.
    let other = |borne_out| Other {
        by: None,
        last: Last::Hidden {
            ran_at: "T0".into(),
            borne_out,
            shown: String::new(),
        },
    };
    assert_eq!(
        other_words("push", &other(false)),
        "; the last `git push` of the tool itself, at T0, hid how it ended, and nothing the hook noted bears it out"
    );
    assert_eq!(
        other_words("push", &other(true)),
        "; the last `git push` of the tool itself, at T0, hid how it ended, and what the hook noted bears it out"
    );
    assert_eq!(
        serde_json::to_value(Last::Hidden {
            ran_at: "T0".into(),
            borne_out: true,
            shown: "x".into()
        })
        .unwrap(),
        json!({ "last": "hidden", "ran_at": "T0", "borne_out": true, "shown": "x" })
    );
}
