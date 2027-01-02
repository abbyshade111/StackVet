//! A claim the hook kept by its kind, beside a push or a commit that ran in another folder (backlog 1084).

use super::*;
use crate::aside::ASIDE;
use crate::hook_record::BEFORE;
use crate::hook_record::RUNS;
use serde_json::{Value, json};

fn counted(lines: &[Value]) -> (usize, usize, usize) {
    let text: String = lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            let mut line = line.clone();
            line["at"] = json!(format!("T{n}"));
            line["session"] = json!("s");
            format!("{line}\n")
        })
        .collect();
    let seen = of(text.as_bytes());
    (seen.finished, seen.elsewhere, seen.folder_not_told)
}

fn call(event: &str, aside: &[&str]) -> Value {
    json!({ "event": event, "tool": "Bash", "command": "x", "print": "p", RUNS: ["commit", "push"], ASIDE: aside })
}

#[test]
fn what_was_noted_of_the_last_one_is_counted_by_its_kind() {
    let ended = json!({ "event": "Stop", "claims": [PUSHED, COMMITTED] });
    let after = |aside: &[&str]| call("PostToolUse", aside);
    assert_eq!(counted(&[after(&[]), ended.clone()]), (2, 0, 0));
    assert_eq!(
        counted(&[after(&["push-elsewhere"]), ended.clone()]),
        (2, 1, 0)
    );
    let both = after(&["push-folder-not-told", "commit-elsewhere"]);
    assert_eq!(counted(&[both.clone(), ended.clone()]), (2, 1, 1));
    // A later one in the app is the last.
    assert_eq!(counted(&[both, after(&[]), ended.clone()]), (2, 0, 0));
    // One that failed is not borne out, and where it ran adds nothing.
    let failed = call("PostToolUseFailure", &["push-elsewhere"]);
    assert_eq!(counted(&[failed, ended.clone()]), (0, 0, 0));
    // The line from before the call knows where it started.
    let before = call(BEFORE, &["push-elsewhere"]);
    assert_eq!(counted(&[before, after(&[]), ended.clone()]), (2, 1, 0));
    let before = call(BEFORE, &[]);
    assert_eq!(
        counted(&[before, after(&["push-elsewhere"]), ended]),
        (2, 0, 0)
    );
}
