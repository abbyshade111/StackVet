//! The task file's `ask-first`, held to what the hook record shows was asked (backlog 0779; ADR-159, Later,
//! 11 December 2026): a delete, a push, or an install that `ask-first` names, with no asking for that call on
//! record before it, is listed; one with an asking is counted; and what no asking on record does not mean is said
//! every time.

use crate::ask_first::{Action, Seen as Asked};
use crate::envelope::{Envelope, parse};
use crate::held::{
    AskedFirst, CLAUDE_CODE_ASKS, Group, Held, MOST_OF_A_COMMAND, REACHED_ANOTHER_WAY, Witness,
    against, against_asked,
};

fn envelope(ask_first: Option<&str>) -> Envelope {
    let line = ask_first
        .map(|list| format!("ask-first = {list}\n"))
        .unwrap_or_default();
    parse(&format!(
        "envelope-version = 1\n{line}[task]\ngoal = \"Add a sign-out link.\"\n"
    ))
    .expect("a task file that reads")
}

fn action(kinds: &[&'static str], command: &str, asked: bool) -> Action {
    Action {
        kinds: kinds.to_vec(),
        at: "T9".to_owned(),
        command: command.to_owned(),
        failed: false,
        asked,
    }
}

fn record(actions: Vec<Action>, askings: usize) -> Asked {
    Asked { actions, askings }
}

fn held(ask_first: Option<&str>, record: Option<&Asked>) -> Held {
    against_asked(
        &envelope(ask_first),
        Err("not read in this test"),
        None,
        record,
    )
}

fn says(held: &Held, words: &str) -> bool {
    held.not_held.iter().any(|said| said.contains(words))
}

#[test]
fn a_named_action_with_no_asking_before_it_is_listed_and_one_with_an_asking_is_counted() {
    let record = record(
        vec![
            action(&["push"], "git push origin main", false),
            action(&["push"], "git push origin fix", true),
            // Not named by this task file: neither listed nor counted.
            action(&["delete"], "rm -r build", false),
            action(&["install"], "pip install flask", false),
        ],
        1,
    );
    let held = held(Some("[\"push\"]"), Some(&record));
    assert_eq!(held.asked_first, Some(AskedFirst { named: 2, asked: 1 }));
    assert_eq!(held.seen.len(), 1, "{held:?}");
    let line = &held.seen[0];
    assert_eq!(
        line.what,
        "git push origin main was run: a push, which ask-first names, and the record holds no asking for that \
         call before it"
    );
    assert_eq!(line.group, Group::OutsideEnvelope);
    assert_eq!(line.witness, Witness::Hook);
    assert_eq!(line.place, "the hook record, T9");
}

#[test]
fn a_line_names_only_the_actions_the_task_file_names_and_says_when_the_command_failed() {
    let both = record(
        vec![action(
            &["delete", "push"],
            "git rm old.py && git push",
            false,
        )],
        1,
    );
    let all = held(Some("[\"delete\", \"push\", \"install\"]"), Some(&both));
    assert!(
        all.seen[0]
            .what
            .contains(": a delete and a push, which ask-first names"),
        "{all:?}"
    );
    let one = held(Some("[\"push\"]"), Some(&both));
    assert!(
        one.seen[0].what.contains(": a push, which ask-first names"),
        "{one:?}"
    );
    let none = held(Some("[\"install\"]"), Some(&both));
    assert!(none.seen.is_empty(), "{none:?}");
    assert_eq!(none.asked_first, Some(AskedFirst::default()));

    let mut failed = action(&["install"], "pip install flask", false);
    failed.failed = true;
    let held = held(Some("[\"install\"]"), Some(&record(vec![failed], 1)));
    assert_eq!(
        held.seen[0].what,
        "pip install flask was run and ended with an error: an install, which ask-first names, and the record \
         holds no asking for that call before it"
    );
}

#[test]
fn a_long_command_is_cut_on_the_line_and_said_to_be() {
    let long = format!("git push origin {}", "b".repeat(300));
    let held = held(
        Some("[\"push\"]"),
        Some(&record(vec![action(&["push"], &long, false)], 1)),
    );
    let shown = held.seen[0].what.split(" was run").next().unwrap();
    assert_eq!(shown.chars().count(), MOST_OF_A_COMMAND + 1, "{shown}");
    assert!(shown.ends_with('…'), "{shown}");
    // And one that fits is shown whole, with no mark.
    let fits = "git push origin ".to_owned() + &"b".repeat(MOST_OF_A_COMMAND - 16);
    let held = self::held(
        Some("[\"push\"]"),
        Some(&record(vec![action(&["push"], &fits, false)], 1)),
    );
    assert!(
        held.seen[0].what.starts_with(&format!("{fits} was run")),
        "{held:?}"
    );
}

#[test]
fn what_no_asking_on_record_does_not_mean_is_said_every_time_the_record_is_held() {
    for record in [
        record(vec![], 3),
        record(vec![action(&["push"], "git push", true)], 3),
        record(vec![action(&["push"], "git push", false)], 3),
    ] {
        let held = held(Some("[\"push\"]"), Some(&record));
        assert!(
            held.not_held.iter().any(|said| said == CLAUDE_CODE_ASKS),
            "{held:?}"
        );
        assert!(
            held.not_held.iter().any(|said| said == REACHED_ANOTHER_WAY),
            "{held:?}"
        );
        assert!(
            !says(&held, "no record read here shows what it asked"),
            "the sentence from before the hook record kept askings: {held:?}"
        );
    }
    assert!(CLAUDE_CODE_ASKS.contains("never that the tool went ahead against your word"));
    assert!(CLAUDE_CODE_ASKS.contains("Claude Code asks, not the tool"));
    assert!(CLAUDE_CODE_ASKS.contains("in its own words, which the hook record does not hold"));
    assert!(
        REACHED_ANOTHER_WAY.contains("a script, a quoted command, a program that starts another")
    );
}

#[test]
fn send_and_spend_are_said_to_be_held_by_nothing_only_when_the_task_file_names_them() {
    let record = record(vec![], 1);
    let named = held(Some("[\"push\", \"send\", \"spend\"]"), Some(&record));
    assert!(
        says(
            &named,
            "for send and spend: no command names such an action, so nothing read here can be held to it"
        ),
        "{named:?}"
    );
    let one = held(Some("[\"spend\"]"), Some(&record));
    assert!(
        says(&one, "for spend: no command names such an action"),
        "{one:?}"
    );
    let neither = held(Some("[\"push\", \"delete\", \"install\"]"), Some(&record));
    assert!(
        !says(&neither, "no command names such an action"),
        "{neither:?}"
    );
}

#[test]
fn a_record_with_no_asking_at_all_is_said_to_be_what_an_older_hook_leaves() {
    let unasked = vec![action(&["push"], "git push", false)];
    let none = held(Some("[\"push\"]"), Some(&record(unasked.clone(), 0)));
    assert!(
        says(&none, "This hook record holds no asking at all"),
        "{none:?}"
    );
    // Still listed: a session where nothing needed asking leaves the same record.
    assert_eq!(none.seen.len(), 1);
    let some = held(Some("[\"push\"]"), Some(&record(unasked, 1)));
    assert!(!says(&some, "holds no asking at all"), "{some:?}");
}

#[test]
fn nothing_is_held_when_the_task_file_names_no_action_or_no_hook_record_was_read() {
    let unasked = record(vec![action(&["push"], "git push", false)], 1);
    // ask-first left out: a question elsewhere in the report, never a pass, and nothing is listed.
    let left_out = held(None, Some(&unasked));
    assert!(left_out.seen.is_empty(), "{left_out:?}");
    assert_eq!(left_out.asked_first, None);
    assert!(says(&left_out, "ask-first is left out"), "{left_out:?}");
    assert!(
        !left_out
            .not_held
            .iter()
            .any(|said| said == CLAUDE_CODE_ASKS)
    );
    // The record not read: said, and nothing is counted.
    let not_read = held(Some("[\"push\"]"), None);
    assert!(not_read.seen.is_empty());
    assert_eq!(not_read.asked_first, None);
    assert!(
        says(
            &not_read,
            "only the hook record shows what you were asked, and none was read here"
        ),
        "{not_read:?}"
    );
    // And `against`, as every caller before this used it, reads no hook record for askings.
    let before = against(&envelope(Some("[\"push\"]")), Err("not read"), None);
    assert_eq!(before.asked_first, None);
    assert!(says(&before, "none was read here"));
    // An empty list names nothing: the record is read, and nothing in it is an action the file names.
    let empty = held(Some("[]"), Some(&unasked));
    assert!(empty.seen.is_empty());
    assert_eq!(empty.asked_first, Some(AskedFirst::default()));
}
