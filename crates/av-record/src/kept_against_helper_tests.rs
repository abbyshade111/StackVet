//! A claim of a push or a commit the hook kept, beside the record's commands when a helper the tool started ran one
//! (backlog 0785; ADR-122, Later, 11 December 2026). The last one still decides; a line says when it was a helper's,
//! and names another runner's last one when it ended differently: the owner's choice, "Last decides, name both".

use super::*;
use crate::hook_record::HELPER;
use serde_json::{Value, json};

/// A record of these lines, each given the time `T<n>`, all in one session.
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

/// A `git push` that ended `event`, made by the helper `by` or by the tool itself.
fn push(event: &str, by: Option<&str>) -> Value {
    let mut line =
        json!({ "event": event, "tool": "Bash", "command": "git push origin main", "print": "p" });
    if let Some(id) = by {
        line[HELPER] = json!(id);
    }
    line
}

fn pushed() -> Value {
    json!({ "event": "Stop", "claims": [PUSHED] })
}

fn finished(by: Option<&str>) -> Value {
    push("PostToolUse", by)
}

fn failed(by: Option<&str>) -> Value {
    push("PostToolUseFailure", by)
}

#[test]
fn a_helper_s_failed_push_after_the_tool_s_own_finished_one_is_listed_naming_both() {
    let seen = of(&record(&[finished(None), failed(Some("h1")), pushed()]));
    assert_eq!((seen.kept, seen.failed), (1, 1));
    let beside = &seen.to_read[0];
    assert_eq!(
        beside.last,
        Last::Failed {
            ran_at: "T1".to_owned()
        }
    );
    assert_eq!(beside.by.as_deref(), Some("h1"));
    assert_eq!(
        beside.other,
        Some(Other {
            by: None,
            last: Last::Finished {
                ran_at: "T0".to_owned()
            }
        })
    );
}

#[test]
fn the_tool_s_own_failed_push_after_a_helper_s_finished_one_names_the_helper_s() {
    let seen = of(&record(&[finished(Some("h1")), failed(None), pushed()]));
    let beside = &seen.to_read[0];
    assert_eq!(beside.by, None);
    assert_eq!(
        beside.other,
        Some(Other {
            by: Some("h1".to_owned()),
            last: Last::Finished {
                ran_at: "T0".to_owned()
            }
        })
    );
}

#[test]
fn the_last_one_still_decides_when_it_finished() {
    // Another runner's push failed first, and a helper's then finished: the claim is borne out as before, and
    // nothing is listed.
    let seen = of(&record(&[failed(None), finished(Some("h1")), pushed()]));
    assert_eq!((seen.kept, seen.finished), (1, 1));
    assert!(seen.to_read.is_empty());
}

#[test]
fn runners_whose_last_ones_ended_alike_name_no_other() {
    let seen = of(&record(&[failed(Some("h1")), failed(Some("h2")), pushed()]));
    let beside = &seen.to_read[0];
    assert_eq!(beside.by.as_deref(), Some("h2"));
    assert_eq!(beside.other, None);
}

#[test]
fn one_runner_s_own_earlier_push_is_not_named_as_another_s() {
    // The same helper's push finished and then failed: there is one runner, and its last one decides.
    let seen = of(&record(&[
        finished(Some("h1")),
        failed(Some("h1")),
        pushed(),
    ]));
    let beside = &seen.to_read[0];
    assert_eq!(beside.by.as_deref(), Some("h1"));
    assert_eq!(beside.other, None);
}

#[test]
fn of_several_others_the_most_recent_that_ended_differently_is_named() {
    let seen = of(&record(&[
        finished(Some("h1")),
        finished(None),
        failed(Some("h2")),
        pushed(),
    ]));
    let beside = &seen.to_read[0];
    assert_eq!(
        beside.other,
        Some(Other {
            by: None,
            last: Last::Finished {
                ran_at: "T1".to_owned()
            }
        })
    );
}

#[test]
fn the_words_name_whose_each_was() {
    assert_eq!(run_by(None), "");
    assert_eq!(
        run_by(Some("h1")),
        ", run by a helper the tool started (h1)"
    );
    let other = Other {
        by: None,
        last: Last::Finished {
            ran_at: "T0".to_owned(),
        },
    };
    assert_eq!(
        other_words("push", &other),
        "; the last `git push` of the tool itself, at T0, finished without an error"
    );
    let other = Other {
        by: Some("h1".to_owned()),
        last: Last::NoEnd {
            ran_at: "T3".to_owned(),
        },
    };
    assert_eq!(
        other_words("commit", &other),
        "; the last `git commit` of a helper the tool started (h1), at T3, has no end in the record"
    );
}
