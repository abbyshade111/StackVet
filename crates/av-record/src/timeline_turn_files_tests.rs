//! What the timeline says of a turn's end when the hook compared the app's files around it (backlog 0907): how
//! many changed and the first few by name, that a turn was not compared and why, and nothing at all for a line
//! that holds no comparison.

use crate::hook_line::HookLine;
use crate::timeline::of_hook_line;
use serde_json::json;

fn ended(compared: serde_json::Value) -> String {
    of_hook_line(&HookLine::of(
        &json!({ "event": "Stop", "session": "s", "compared": compared }),
    ))
    .expect("a turn's end is a line the timeline knows")
}

#[test]
fn a_turns_end_says_which_files_changed_and_not_who_changed_them() {
    assert_eq!(
        ended(json!({ "since": "t", "files": 12, "changed": ["src/app.py"] })),
        "the tool's turn ended. Between the turn's first call and its end, 1 of the files git tracks changed, \
         whatever changed it: src/app.py"
    );
    let many: Vec<String> = (0..8).map(|n| format!("f{n}.py")).collect();
    assert_eq!(
        ended(json!({ "since": "t", "files": 900, "changed": many, "more": 40, "gone": 2 })),
        "the tool's turn ended. Between the turn's first call and its end, 48 of the files git tracks changed, \
         whatever changed them: f0.py, f1.py, f2.py, f3.py, f4.py, and 43 more; 2 more are no longer in git's list"
    );
}

#[test]
fn a_turn_with_no_change_or_no_comparison_says_so() {
    assert_eq!(
        ended(json!({ "since": "t", "files": 12, "changed": [] })),
        "the tool's turn ended. None of the 12 files git tracks changed between the turn's first call and its end"
    );
    assert_eq!(
        ended(json!({ "since": "t", "not": "too-large" })),
        "the tool's turn ended. The app's files were not compared across the turn, because the files git tracks \
         there are larger together than the hook compares"
    );
    // A line with no comparison reads as it always did, and so does one whose comparison is not an object.
    for line in [
        json!({ "event": "Stop", "session": "s" }),
        json!({ "event": "Stop", "session": "s", "compared": "everything" }),
    ] {
        assert_eq!(
            of_hook_line(&HookLine::of(&line)).as_deref(),
            Some("the tool's turn ended")
        );
    }
    // The claims a turn's last message made are still said first.
    let with_claims = of_hook_line(&HookLine::of(&json!({
        "event": "Stop", "claims": ["tests-pass"], "compared": { "since": "t", "files": 3, "changed": [] },
    })))
    .unwrap();
    assert!(
        with_claims.starts_with("the tool's turn ended, its last message saying: ")
            && with_claims.ends_with(
                "None of the 3 files git tracks changed between the turn's first call and its end"
            ),
        "{with_claims}"
    );
}
