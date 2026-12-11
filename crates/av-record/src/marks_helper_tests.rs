//! A mark in a helper's own file, set beside that helper's own calls and no other's (backlog 0785, part c): tied
//! by session, helper, and fingerprint, so the same command run by the tool itself, or by another helper, is never
//! the one a helper's mark is said beside.

use super::*;
use serde_json::{Value, json};

/// The askings of a record with these lines, each an asking of (helper, fingerprint) in session `s`.
fn asked(lines: &[(Option<&str>, &str)]) -> asked::Seen {
    let mut text = String::new();
    for (n, (helper, print)) in lines.iter().enumerate() {
        let mut line: Value = json!({
            "event": crate::hook_record::ASKED, "session": "s", "tool": "Bash", "print": print,
            "at": format!("T{n}"), "summary": "something",
        });
        if let Some(id) = helper {
            line[crate::hook_record::HELPER] = json!(id);
        }
        text.push_str(&format!("{line}\n"));
    }
    asked::of(text.as_bytes())
}

fn call(helper: Option<&str>) -> NoEnd {
    NoEnd {
        at: "T".to_owned(),
        tool: "Bash".to_owned(),
        last_of_session: false,
        what: "sleep 600".to_owned(),
        session: "s".to_owned(),
        print: "sleep".to_owned(),
        helper: helper.map(str::to_owned),
    }
}

fn mark(line: usize, helper: Option<&str>, how: Ended) -> Marked {
    Marked {
        line,
        at: format!("at-{line}"),
        session: "s".to_owned(),
        print: "sleep".to_owned(),
        command: true,
        how,
        helper: helper.map(str::to_owned),
    }
}

fn file(marked: Vec<Marked>) -> transcript::Seen {
    transcript::Seen {
        marks_read: true,
        marked,
        ..Default::default()
    }
}

#[test]
fn a_helper_s_mark_is_said_beside_that_helper_s_call_and_not_the_tool_s_own() {
    let seen = set_against(
        &asked(&[]),
        &[call(None), call(Some("h1"))],
        &file(vec![mark(7, Some("h1"), Ended::StoppedDuringRun)]),
    );
    assert_eq!(
        seen.calls,
        [
            None,
            Some(Says::StoppedDuringRun {
                line: 7,
                helper: Some("h1".to_owned())
            })
        ]
    );
    assert!(seen.others.is_empty());
}

#[test]
fn a_helper_s_mark_is_not_said_beside_another_helper_s_asking() {
    let seen = set_against(
        &asked(&[(Some("h2"), "sleep")]),
        &[],
        &file(vec![mark(3, Some("h1"), Ended::Refused)]),
    );
    assert_eq!(seen.askings, [None]);
    // Beside nothing, so listed apart, as the helper's.
    assert_eq!(seen.others.len(), 1);
    assert_eq!(seen.others[0].helper.as_deref(), Some("h1"));
}

#[test]
fn a_helper_s_mark_is_said_beside_that_helper_s_asking() {
    let seen = set_against(
        &asked(&[(None, "sleep"), (Some("h1"), "sleep")]),
        &[],
        &file(vec![mark(3, Some("h1"), Ended::Refused)]),
    );
    assert_eq!(
        seen.askings,
        [
            None,
            Some(Says::Refused {
                line: 3,
                helper: Some("h1".to_owned())
            })
        ]
    );
}

#[test]
fn the_marks_of_the_session_s_file_and_a_helper_s_are_set_together() {
    let session = file(vec![mark(2, None, Ended::Refused)]);
    let helper = file(vec![mark(5, Some("h1"), Ended::StoppedDuringRun)]);
    let seen = set_against_files(
        &asked(&[]),
        &[call(None), call(Some("h1"))],
        &[&session, &helper],
    );
    assert_eq!(
        seen.calls,
        [
            Some(Says::Refused {
                line: 2,
                helper: None
            }),
            Some(Says::StoppedDuringRun {
                line: 5,
                helper: Some("h1".to_owned())
            })
        ]
    );
}
