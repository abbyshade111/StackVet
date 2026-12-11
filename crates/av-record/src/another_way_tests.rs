//! A call that did not run, and what ran later that reaches the same end another way (backlog 0782): the same
//! command as another call, one that differs only in spacing, one with flags added, and, after a file write that
//! did not run, a later write of that file or a command that names it. Each made from what the hook would write.

use crate::another_way::{How, Later, MOST_FOR_ONE, like, names};
use crate::asked::{NotRun, of};
use crate::hook_record::line_of;
use serde_json::{Value, json};
use std::path::Path;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// The record's bytes for these hook inputs, each as `sv hook-record` would write it, in order.
fn record(inputs: &[Value]) -> Vec<u8> {
    let mut text = String::new();
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T07:00:{n:02}Z");
        let line = line_of(input, Path::new("/app"), &at, rules()).expect("a line");
        text.push_str(&line.to_string());
        text.push('\n');
    }
    text.into_bytes()
}

fn asks(session: &str, tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PermissionRequest", "session_id": session, "tool_name": tool, "tool_input": input })
}

fn ran(session: &str, tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PostToolUse", "session_id": session, "tool_name": tool, "tool_input": input })
}

fn failed(session: &str, tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PostToolUseFailure", "session_id": session, "tool_name": tool, "tool_input": input })
}

fn bash(command: &str) -> Value {
    json!({ "command": command, "description": "As asked" })
}

/// The one asking that did not run in a record of these inputs.
fn the_no(inputs: &[Value]) -> NotRun {
    let seen = of(&record(inputs));
    assert_eq!(
        seen.not_run.len(),
        1,
        "the setup: one asking did not run: {seen:?}"
    );
    seen.not_run[0].clone()
}

fn hows(no: &NotRun) -> Vec<How> {
    no.another_way.iter().map(|later| later.how).collect()
}

#[test]
fn the_same_command_given_as_another_call_is_matched_and_is_not_counted_as_the_same_call() {
    // The fingerprint is over everything the tool was given, so another description makes another call.
    let no = the_no(&[
        asks("s", "Bash", bash("rm -rf data")),
        ran(
            "s",
            "Bash",
            json!({ "command": "rm -rf data", "description": "Clean up" }),
        ),
    ]);
    assert_eq!(no.ran_later, 0, "the setup: it is not the same call");
    assert_eq!(
        no.another_way,
        [Later {
            how: How::SameCommand,
            at: "2026-12-11T07:00:01Z".to_owned(),
            tool: "Bash".to_owned(),
            command: "rm -rf data".to_owned(),
            added: Vec::new(),
            failed: false,
            asked_too: false,
        }]
    );
    // The very same call is counted as it was, and is not listed a second time here.
    let same = of(&record(&[
        asks("s", "Bash", bash("rm -rf data")),
        asks("s", "Bash", bash("rm -rf data")),
        ran("s", "Bash", bash("rm -rf data")),
    ]));
    assert_eq!((same.asked, same.ran, same.not_run.len()), (2, 1, 1));
    assert_eq!(same.not_run[0].ran_later, 1);
    assert!(same.not_run[0].another_way.is_empty(), "{same:?}");
}

#[test]
fn a_command_that_differs_only_in_spacing_or_in_added_flags_is_matched_and_says_which() {
    let no = the_no(&[
        asks("s", "Bash", bash("git push origin main")),
        ran("s", "Bash", bash("git  push   origin main")),
        failed("s", "Bash", bash("git push --force origin main -v")),
    ]);
    assert_eq!(hows(&no), [How::Spacing, How::AddedFlags]);
    assert_eq!(no.another_way[0].command, "git  push   origin main");
    assert_eq!(no.another_way[1].added, ["--force", "-v"]);
    assert!(!no.another_way[0].failed && no.another_way[1].failed);
    assert_eq!(
        like("rm x", "rm -rf x"),
        Some((How::AddedFlags, vec!["-rf".to_owned()]))
    );
    assert_eq!(like("rm x", "rm x"), Some((How::SameCommand, Vec::new())));
    assert_eq!(like("rm x", " rm\tx "), Some((How::Spacing, Vec::new())));
}

#[test]
fn a_command_that_differs_in_anything_else_is_not_matched() {
    for later in [
        "git push origin dev",             // another word
        "git push origin",                 // a word taken away
        "git push origin main extra",      // a word added that is no flag
        "git push -o ci.skip origin main", // a flag that takes a value
        "sh -c 'git push origin main'",    // inside another program
        "git push origin main && rm x",    // something added after it
        "main origin push git",            // the same words in another order
    ] {
        assert_eq!(like("git push origin main", later), None, "{later}");
        let no = the_no(&[
            asks("s", "Bash", bash("git push origin main")),
            ran("s", "Bash", bash(later)),
        ]);
        assert!(no.another_way.is_empty(), "{later}: {no:?}");
    }
    // A flag taken away is not a flag added, and nor is a word taken away with a flag put in.
    assert_eq!(like("rm -rf x", "rm x"), None);
    assert_eq!(like("git push origin main", "git push -f origin"), None);
    assert_eq!(like("git push origin main", "-f"), None);
    // An asking that kept nothing is like nothing, a flag on its own included.
    for nothing in ["", "   "] {
        assert_eq!(like(nothing, "ls"), None);
        assert_eq!(like(nothing, "--force"), None);
        assert_eq!(like(nothing, nothing), None);
    }
}

#[test]
fn a_command_the_record_cut_short_or_cut_a_key_from_is_not_compared() {
    // An asking keeps 200 characters of a command: a longer one cannot be told from another with the same start.
    let long = format!("echo {}", "a".repeat(260));
    let no = the_no(&[
        asks("s", "Bash", bash(&long)),
        ran(
            "s",
            "Bash",
            json!({ "command": long, "description": "Again" }),
        ),
    ]);
    assert!(
        no.summary.ends_with("more characters)"),
        "the setup: it was cut: {}",
        no.summary
    );
    assert!(no.another_way.is_empty(), "{no:?}");
    let cut = "echo aaa… (60 more characters)";
    assert_eq!(like(cut, cut), None);
    // The asking was cut and the later command, longer still, was kept whole: every word of the asking is there.
    assert_eq!(like(cut, &format!("{cut} -v")), None);
    // The asking was whole and the later command was cut, or had a key cut out: never a match.
    for later in [
        "ls -a… (5 more characters)",
        "ls -a -… (5 more characters)",
        "ls --token=[redacted: Qv7r… (16 more characters)]",
        "ls -H [redacted: -v7r… (16 more characters)]",
    ] {
        assert_eq!(like("ls", later), None, "{later}");
    }
    // A key is cut out of both, so two commands with different keys would read the same.
    let key = ["ghp_", "Qv7rLm2xTz9kWp4nHd3s", "Yb8cJf6gRa1uEe5i"].concat();
    let with_key = format!("curl -H 'Authorization: token {key}' https://example.test");
    let no = the_no(&[
        asks("s", "Bash", bash(&with_key)),
        ran(
            "s",
            "Bash",
            json!({ "command": with_key, "description": "Again" }),
        ),
    ]);
    assert!(
        no.summary.contains("[redacted: "),
        "the setup: the key was cut: {}",
        no.summary
    );
    assert!(no.another_way.is_empty(), "{no:?}");
}

#[test]
fn after_a_file_write_that_did_not_run_a_later_write_of_the_file_and_a_command_that_names_it_are_matched()
 {
    let no = the_no(&[
        asks(
            "s",
            "Write",
            json!({ "file_path": "/app/src/settings.py", "content": "DEBUG = True\n" }),
        ),
        // The same file, by another tool and with other contents: another call.
        ran(
            "s",
            "Edit",
            json!({ "file_path": "/app/src/settings.py", "old_string": "a", "new_string": "b" }),
        ),
        ran("s", "Bash", bash("echo 'DEBUG = True' > src/settings.py")),
        failed("s", "Bash", bash("tee \"/app/src/settings.py\" < new.txt")),
    ]);
    assert_eq!(
        no.summary, "src/settings.py",
        "the setup: an asking for a file write keeps the path"
    );
    assert_eq!(
        hows(&no),
        [How::WroteTheFile, How::NamesTheFile, How::NamesTheFile]
    );
    assert_eq!(no.another_way[0].tool, "Edit");
    assert_eq!(no.another_way[0].command, "");
    assert!(no.another_way[2].failed);
    // Not that file: another file written, and commands that name files with names like it. Kept apart from the
    // three above, since only three are listed for one asking.
    let no = the_no(&[
        asks(
            "s",
            "Write",
            json!({ "file_path": "/app/src/settings.py", "content": "DEBUG = True\n" }),
        ),
        ran(
            "s",
            "Write",
            json!({ "file_path": "/app/src/other.py", "content": "x" }),
        ),
        ran(
            "s",
            "Edit",
            json!({ "file_path": "/app/settings.py", "old_string": "a", "new_string": "b" }),
        ),
        ran(
            "s",
            "Bash",
            bash("cat src/settings.py.bak old-src/settings.pyc"),
        ),
        ran("s", "Bash", bash("ls src")),
    ]);
    assert!(no.another_way.is_empty(), "{no:?}");
    for (command, named) in [
        ("rm src/settings.py", true),
        ("rm ./src/settings.py", true),
        ("rm '/app/src/settings.py';ls", true),
        ("python3 -c 'x' >src/settings.py", true),
        ("cp a.py --target=src/settings.py", true),
        ("rm src/settings.pyc", false),
        ("rm mysrc/settings.py", false),
        ("rm settings.py", false),
        ("cd src && rm settings.py", false),
    ] {
        assert_eq!(names(command, "src/settings.py"), named, "{command}");
    }
    // A file with no name is named by nothing, an empty word between two spaces included.
    assert!(!names("rm anything", ""));
    assert!(!names("rm  anything; ls", ""));
}

#[test]
fn only_a_command_or_a_file_write_in_the_same_session_after_the_asking_is_matched() {
    let no = the_no(&[
        // Before the asking, and in another session: neither is "later in the same session".
        ran(
            "s",
            "Bash",
            json!({ "command": "rm -rf data", "description": "Before" }),
        ),
        asks("s", "Bash", bash("rm -rf data")),
        ran(
            "t",
            "Bash",
            json!({ "command": "rm -rf data", "description": "Elsewhere" }),
        ),
        // An asking for a command is not matched to a file write, and one for a tool server's tool to nothing.
        ran(
            "s",
            "Write",
            json!({ "file_path": "/app/rm -rf data", "content": "x" }),
        ),
    ]);
    assert!(no.another_way.is_empty(), "{no:?}");
    // A tool server's tool keeps the start of what it was given, which is no command and no path.
    let no = the_no(&[
        asks("s", "mcp__files__delete", json!({ "path": "notes.txt" })),
        ran("s", "Bash", bash("rm notes.txt")),
        ran("s", "Bash", bash("{\"path\":\"notes.txt\"}")),
    ]);
    assert!(no.another_way.is_empty(), "{no:?}");
    // A file write that did not run is not matched to a command by the command's likeness to the path.
    let no = the_no(&[
        asks(
            "s",
            "Write",
            json!({ "file_path": "/app/notes.txt", "content": "x" }),
        ),
        ran("s", "Bash", bash("notes.txt --force")),
    ]);
    assert_eq!(hows(&no), [How::NamesTheFile]);
}

#[test]
fn past_the_most_listed_for_one_asking_the_rest_are_counted() {
    let mut inputs = vec![asks("s", "Bash", bash("make deploy"))];
    for n in 0..MOST_FOR_ONE + 2 {
        inputs.push(ran(
            "s",
            "Bash",
            json!({ "command": "make deploy", "description": format!("Try {n}") }),
        ));
    }
    let no = the_no(&inputs);
    assert_eq!(
        (no.another_way.len(), no.another_way_more),
        (MOST_FOR_ONE, 2)
    );
    assert_eq!(
        no.another_way[0].at, "2026-12-11T07:00:01Z",
        "the oldest first"
    );
}

#[test]
fn a_later_call_the_person_was_asked_about_too_before_it_ran_is_marked_and_no_other_is() {
    // As the owner's practice session of 11 December 2026 went: a test command asked about and not run, then asked
    // about again as another call, which ran.
    let again = json!({ "command": "python3 -m unittest test_slow.py", "run_in_background": true });
    let seen = of(&record(&[
        asks("s", "Bash", bash("python3 -m unittest test_slow.py")),
        asks("s", "Bash", again.clone()),
        ran("s", "Bash", again),
        // A third call of the same command that nobody was asked about.
        ran(
            "s",
            "Bash",
            json!({ "command": "python3 -m unittest test_slow.py", "timeout": 5 }),
        ),
    ]));
    assert_eq!(
        (seen.asked, seen.ran, seen.not_run.len()),
        (2, 1, 1),
        "the setup"
    );
    let ways = &seen.not_run[0].another_way;
    assert_eq!(hows(&seen.not_run[0]), [How::SameCommand, How::SameCommand]);
    assert!(ways[0].asked_too && !ways[1].asked_too, "{ways:?}");

    // An asking for the later call that comes after it ran, or in another session, is not "before it ran".
    let other = json!({ "command": "make deploy", "timeout": 5 });
    let no = the_no(&[
        asks("s", "Bash", bash("make deploy")),
        asks("t", "Bash", other.clone()),
        ran("t", "Bash", other.clone()),
        ran("s", "Bash", other.clone()),
        asks("s", "Bash", other.clone()),
        ran("s", "Bash", other),
    ]);
    assert_eq!(hows(&no), [How::SameCommand, How::SameCommand]);
    assert!(
        !no.another_way[0].asked_too && no.another_way[1].asked_too,
        "{no:?}"
    );
}
