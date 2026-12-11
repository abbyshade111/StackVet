//! A call with no end, and an asking with no run, matched within the helper that made it (backlog 0785, part b):
//! Claude Code hands the hook a helper's calls with the session's own id and the helper's id (`agent_id`), so two
//! helpers running the same command are told apart, and one's line after the call never ends another's.

use crate::hook_record::{STARTS, append, line_of, read};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const APP: &str = "/home/someone/app";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// What Claude Code hands the hook for `event`, in session `s`, made by the helper `by` or the tool itself.
fn handed(event: &str, command: &str, by: Option<&str>) -> Value {
    let mut handed = json!({
        "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": command }, "cwd": APP, "permission_mode": "default",
    });
    if let Some(id) = by {
        handed["agent_id"] = json!(id);
        handed["agent_type"] = json!("general-purpose");
    }
    handed
}

/// The record's lines these inputs make, each given the time `T<n>` from 1.
fn lines(inputs: &[Value]) -> Vec<Value> {
    inputs
        .iter()
        .enumerate()
        .map(|(n, input)| {
            line_of(input, Path::new(APP), &format!("T{}", n + 1), rules())
                .unwrap_or_else(|| panic!("the setup: no line for {input}"))
        })
        .collect()
}

fn no_end_of(name: &str, inputs: &[Value]) -> Vec<sv_report::hook::NoEnd> {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "sv-hook-before-helper-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("record.jsonl");
    for line in lines(inputs) {
        append(&path, line).unwrap();
    }
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none(), "the setup: {:?}", seen.not_read);
    seen.no_end
}

const SLOW: &str = "python3 -m unittest test_slow.py";

#[test]
fn of_two_helpers_running_the_same_command_the_one_with_no_end_is_named() {
    // Both go to run it; only the first one's ends. Matched by session alone, the end would close the newest open
    // call, the second helper's, and leave the first's said to have no end.
    let no_end = no_end_of(
        "two",
        &[
            handed(STARTS, SLOW, Some("h1")),
            handed(STARTS, SLOW, Some("h2")),
            handed("PostToolUse", SLOW, Some("h1")),
        ],
    );
    assert_eq!(no_end.len(), 1, "{no_end:?}");
    assert_eq!(no_end[0].helper.as_deref(), Some("h2"));
    assert_eq!(no_end[0].at, "T2");
}

#[test]
fn a_helper_s_end_never_ends_the_tool_s_own_call() {
    let no_end = no_end_of(
        "tool-and-helper",
        &[
            handed(STARTS, SLOW, None),
            handed(STARTS, SLOW, Some("h1")),
            handed("PostToolUse", SLOW, Some("h1")),
        ],
    );
    assert_eq!(no_end.len(), 1, "{no_end:?}");
    assert_eq!(no_end[0].helper, None);
    assert_eq!(no_end[0].at, "T1");
}

#[test]
fn the_tool_s_own_calls_end_as_before() {
    let no_end = no_end_of(
        "tool-alone",
        &[
            handed(STARTS, SLOW, None),
            handed("PostToolUse", SLOW, None),
        ],
    );
    assert!(no_end.is_empty(), "{no_end:?}");
}

/// The askings of a record with these lines, as `asked::of` reads them.
fn asked_of(inputs: &[Value]) -> crate::asked::Seen {
    let text: String = lines(inputs)
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    crate::asked::of(text.as_bytes())
}

#[test]
fn a_helper_s_asking_is_answered_only_by_that_helper_s_run() {
    let rm = "rm scrap.txt";
    // A helper is asked; the tool itself then runs the same command: the helper's asking is still unanswered.
    let seen = asked_of(&[
        handed("PermissionRequest", rm, Some("h1")),
        handed("PostToolUse", rm, None),
    ]);
    assert_eq!((seen.asked, seen.ran), (1, 0));
    assert_eq!(seen.not_run[0].helper.as_deref(), Some("h1"));

    // The same helper runs it: answered.
    let seen = asked_of(&[
        handed("PermissionRequest", rm, Some("h1")),
        handed("PostToolUse", rm, Some("h1")),
    ]);
    assert_eq!((seen.asked, seen.ran), (1, 1));
}
