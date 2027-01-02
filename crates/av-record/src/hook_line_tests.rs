//! The hook record's line as it is read (backlog 0922, part 1): each thing the item says must not change, with a test.

use super::{Event, Held, HookLine, lines};
use crate::hook_record::{self, ASKED, BEFORE, RAN, SAID};
use serde_json::{Value, json};
use std::path::Path;

/// A line with every field a line may hold, each with something in it.
fn full() -> Value {
    json!({
        "at": "2027-01-01T10:00:00Z",
        "event": "PostToolUse",
        "session": "s1",
        "mode": "default",
        "helper": "h1",
        "tool": "Bash",
        "print": "aa",
        "command": "git push",
        "file": "app.py",
        "summary": "a summary",
        "message": "m1",
        "claims": ["tests-pass"],
        "failed": true,
        "left_running": true,
        "runs": ["push"],
        "test_run": "none",
        "aside": ["some-tests"],
        "hides_result": "piped",
        "hides_push": "or-else",
        "hides_commit": "followed",
        "head": "0123456789abcdef0123456789abcdef01234567",
        "remote_holds_head": false,
        "compares": true,
        "compared": {
            "since": "2027-01-01T09:00:00Z",
            "not": "other",
            "files": 3,
            "changed": ["a.py"],
            "more": 2,
            "gone": 1
        }
    })
}

fn text(word: &str) -> Option<String> {
    Some(word.to_owned())
}

/// The names of the fields of `value`, which is an object.
fn names(value: &Value) -> Vec<String> {
    value
        .as_object()
        .expect("the setup")
        .keys()
        .cloned()
        .collect()
}

#[test]
fn every_field_of_a_line_is_read_by_its_own_name() {
    // Written out whole, with nothing left to a default, so a field added to the type and not to `full` does not
    // compile here, and one whose name is not the record's reads as not there.
    assert_eq!(
        HookLine::of(&full()),
        HookLine {
            at: text("2027-01-01T10:00:00Z"),
            event: Some(Event::PostToolUse),
            session: text("s1"),
            mode: text("default"),
            helper: text("h1"),
            tool: text("Bash"),
            print: text("aa"),
            command: text("git push"),
            file: text("app.py"),
            summary: text("a summary"),
            message: text("m1"),
            claims: vec!["tests-pass".to_owned()],
            failed: true,
            left_running: true,
            runs: Some(vec!["push".to_owned()]),
            test_run: text("none"),
            aside: vec!["some-tests".to_owned()],
            hides_result: text("piped"),
            hides_push: text("or-else"),
            hides_commit: text("followed"),
            head: text("0123456789abcdef0123456789abcdef01234567"),
            remote_holds_head: Some(false),
            compares: true,
            compared: Some(Held {
                since: text("2027-01-01T09:00:00Z"),
                not: text("other"),
                files: Some(3),
                changed: Some(vec!["a.py".to_owned()]),
                more: 2,
                gone: 1,
            }),
        }
    );
}

#[test]
fn a_line_missing_any_field_is_still_read_for_the_rest() {
    // What an earlier release's line is to this one: a line with fewer fields.
    for gone in names(&full()) {
        let mut older = full();
        older.as_object_mut().unwrap().remove(&gone);
        let read = HookLine::parse(&older.to_string()).expect("a line");
        assert_ne!(read, HookLine::of(&full()), "{gone} is not read at all");
        // Put back, it is the whole line again: nothing else was lost with it.
        let mut back = full();
        back[&gone] = Value::Null;
        assert_eq!(read, HookLine::of(&back), "{gone}");
    }
    assert_eq!(HookLine::parse("{}"), Some(HookLine::default()));
}

#[test]
fn a_field_of_the_wrong_shape_is_absent_and_takes_no_other_with_it() {
    let whole = full();
    for name in names(&whole) {
        let mut without = whole.clone();
        without.as_object_mut().unwrap().remove(&name);
        let absent = HookLine::of(&without);
        // A number, and a list and an object of what no field holds: wrong for every field of a line.
        for junk in [json!(-7), json!([7, null, {}]), json!({ "since": 7 })] {
            let mut odd = whole.clone();
            odd[&name] = junk.clone();
            let read = HookLine::of(&odd);
            // A list with no text in it is a list, and an object is an object: what is in them is passed over.
            let mut expected = absent.clone();
            match name.as_str() {
                "runs" if junk.is_array() => expected.runs = Some(Vec::new()),
                "compared" if junk.is_object() => expected.compared = Some(Held::default()),
                _ => {}
            }
            assert_eq!(read, expected, "{name}: {junk}");
        }
    }
    // The same inside what a turn's end holds of the two looks.
    for name in names(&whole["compared"]) {
        let mut without = whole.clone();
        without["compared"].as_object_mut().unwrap().remove(&name);
        let mut odd = whole.clone();
        odd["compared"][&name] = json!(-7);
        assert_eq!(HookLine::of(&odd), HookLine::of(&without), "{name}");
        assert_ne!(HookLine::of(&odd), HookLine::of(&whole), "{name}");
    }
}

#[test]
fn a_field_with_no_name_here_changes_nothing() {
    let mut later = full();
    later["a_later_release_s"] = json!({ "at": "not this", "event": "Stop" });
    later["compared"]["another"] = json!([1]);
    later["chain"] = json!("ab");
    assert_eq!(HookLine::of(&later), HookLine::of(&full()));
}

#[test]
fn a_key_written_twice_is_read_as_its_last_and_is_no_error() {
    let read = HookLine::parse(r#"{"event":"Stop","session":"first","session":"last"}"#);
    assert_eq!(
        read,
        Some(HookLine {
            event: Some(Event::Stop),
            session: text("last"),
            ..HookLine::default()
        })
    );
}

#[test]
fn json_that_is_no_line_says_nothing_and_what_is_not_json_is_no_line() {
    // A list most of all: a type's fields can be filled from a list by their places, and a line's never are.
    for other in [
        r#"["2027-01-01T10:00:00Z","Stop","s1"]"#,
        "7",
        "null",
        "\"Stop\"",
        "true",
    ] {
        assert_eq!(HookLine::parse(other), Some(HookLine::default()), "{other}");
    }
    for broken in ["", "{", "not json", r#"{"event":"Stop"} x"#] {
        assert_eq!(HookLine::parse(broken), None, "{broken}");
    }
    let record = "{\"session\":\"a\"}\nnot json\n\n7\n{\"session\":\"b\"}\n";
    let sessions: Vec<Option<String>> = lines(record).map(|line| line.session).collect();
    assert_eq!(sessions, [text("a"), None, text("b")]);
}

#[test]
fn each_kind_of_line_the_hook_writes_has_a_name_and_any_other_is_told_from_none() {
    let of = |event: Value| HookLine::of(&json!({ "event": event })).event;
    for (word, event) in [
        (BEFORE, Event::Before),
        (ASKED, Event::Asked),
        ("PostToolUse", Event::PostToolUse),
        ("PostToolUseFailure", Event::PostToolUseFailure),
        (RAN, Event::Ran),
        (SAID, Event::Said),
        ("Stop", Event::Stop),
    ] {
        assert_eq!(of(json!(word)), Some(event), "{word}");
    }
    assert_eq!(of(json!("SomethingNew")), Some(Event::Other));
    assert_eq!(of(json!("")), Some(Event::Other));
    assert_eq!(of(json!(7)), None);
    assert_eq!(HookLine::default().event, None);
}

/// What the hook is handed, for each kind of line it writes.
fn handed() -> Vec<Value> {
    let call = |event: &str, tool: &str, input: Value| {
        json!({
            "hook_event_name": event,
            "session_id": "s1",
            "agent_id": "h1",
            "permission_mode": "default",
            "tool_name": tool,
            "tool_input": input,
            "tool_response": { "backgroundTaskId": "b1" }
        })
    };
    let hides =
        json!({ "command": "cargo test || true; git commit -m x || true; git push || true" });
    vec![
        call("PreToolUse", "Bash", hides.clone()),
        call("PermissionRequest", "Bash", hides.clone()),
        call("PostToolUse", "Bash", hides.clone()),
        call("PostToolUseFailure", "Bash", hides),
        // In another folder, so the line says where.
        call(
            "PostToolUse",
            "Bash",
            json!({ "command": "cd /elsewhere && git push" }),
        ),
        call("PostToolUse", "Write", json!({ "file_path": "/app/a.py" })),
        call("PostToolUseFailure", "mcp__x__y", json!({ "a": 1 })),
        json!({ "hook_event_name": "MessageDisplay", "session_id": "s1", "message_id": "m1",
            "delta": "All the tests pass." }),
        json!({ "hook_event_name": "Stop", "session_id": "s1",
            "last_assistant_message": "All the tests pass." }),
    ]
}

#[test]
fn every_field_is_one_the_hook_writes() {
    // The hook builds its line from the type, so it can write no key a reader has no name for. What the type cannot
    // say is the other way: that each field it has is one the hook ever fills.
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules");
    let (mut known, mut seen) = (names(&full()), std::collections::BTreeSet::new());
    known.sort();
    for input in handed() {
        let line = hook_record::line_of(&input, Path::new("/app"), "2027-01-01T10:00:00Z", rules)
            .unwrap_or_else(|| panic!("the setup: no line for {input}"));
        for name in names(&line) {
            seen.insert(name);
        }
        assert_ne!(HookLine::of(&line).event, Some(Event::Other), "{line}");
    }
    // What `line_of` does not write is written after it, by these: a commit's name, a remote's note, and the two
    // looks at the files.
    seen.extend(["head", "remote_holds_head", "compares", "compared"].map(str::to_owned));
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), known);
}

#[test]
fn a_line_is_written_as_it_is_read_and_what_there_is_nothing_to_say_of_is_left_off() {
    let written = |line: &HookLine| line.written().expect("the line is written");
    assert_eq!(written(&HookLine::of(&full())), full());
    assert_eq!(written(&HookLine::default()), json!({}));
    // Each of these says something, though it is empty, a no, or none: a command that runs nothing of the three,
    // a remote that does not hold the commit, a turn that changed no file.
    for says in [
        json!({ "runs": [] }),
        json!({ "remote_holds_head": false }),
        json!({ "compared": { "since": "T1", "files": 0, "changed": [] } }),
        json!({ "compared": { "since": "T1", "not": "not-git" } }),
    ] {
        assert_eq!(written(&HookLine::of(&says)), says);
    }
}

#[test]
fn a_line_of_a_kind_with_no_name_here_is_never_written() {
    // The type keeps no text of such a kind, so a line written from it would say something the record never said.
    let other = HookLine::of(&json!({ "event": "SomethingLater", "tool": "Bash" }));
    assert_eq!(other.event, Some(Event::Other), "the setup");
    assert!(other.written().is_err());
}

/// The text of the line for each of `handed`, as the hook gave it before it had a type.
const WRITTEN_BEFORE: [&str; 9] = [
    r#"{"at":"2027-01-01T10:00:00Z","command":"cargo test || true; git commit -m x || true; git push || true","event":"Before","helper":"h1","mode":"default","print":"1cba2661bed9ebd1378bc9541d0166bb7f9da7af88a4fd4911a815f767fa3a0a","runs":["tests","commit","push"],"session":"s1","test_run":"yes","tool":"Bash"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","event":"Asked","helper":"h1","mode":"default","print":"1cba2661bed9ebd1378bc9541d0166bb7f9da7af88a4fd4911a815f767fa3a0a","session":"s1","summary":"cargo test || true; git commit -m x || true; git push || true","tool":"Bash"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","command":"cargo test || true; git commit -m x || true; git push || true","event":"PostToolUse","helper":"h1","hides_commit":"or-else","hides_push":"or-else","hides_result":"or-else","left_running":true,"mode":"default","print":"1cba2661bed9ebd1378bc9541d0166bb7f9da7af88a4fd4911a815f767fa3a0a","runs":["tests","commit","push"],"session":"s1","test_run":"yes","tool":"Bash"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","command":"cargo test || true; git commit -m x || true; git push || true","event":"PostToolUseFailure","helper":"h1","hides_commit":"or-else","hides_push":"or-else","hides_result":"or-else","mode":"default","print":"1cba2661bed9ebd1378bc9541d0166bb7f9da7af88a4fd4911a815f767fa3a0a","runs":["tests","commit","push"],"session":"s1","test_run":"yes","tool":"Bash"}"#,
    r#"{"aside":["push-elsewhere"],"at":"2027-01-01T10:00:00Z","command":"cd /elsewhere && git push","event":"PostToolUse","helper":"h1","left_running":true,"mode":"default","print":"6abab038649da9d9a9c65a30950b35938ac6711f08d53a7d85502e5ef7d362ae","runs":["push"],"session":"s1","test_run":"no","tool":"Bash"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","event":"PostToolUse","file":"a.py","helper":"h1","mode":"default","print":"21199c9e3a1cc126c509d3b2fb9791f7f51913de6a52e320f071b93681da8dd2","session":"s1","tool":"Write"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","event":"Ran","failed":true,"helper":"h1","mode":"default","print":"015abd7f5cc57a2dd94b7590f04ad8084273905ee33ec5cebeae62276a97f862","session":"s1","tool":"mcp__x__y"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","claims":["tests-pass"],"event":"Said","message":"m1","session":"s1"}"#,
    r#"{"at":"2027-01-01T10:00:00Z","claims":["tests-pass"],"event":"Stop","session":"s1"}"#,
];

#[test]
fn the_hook_writes_each_line_to_the_letter_as_it_did_before_it_had_a_type() {
    // What `line_of` gave for each of these before its line was built from the type (1 January 2027), as text: the
    // chain is over the text, and an earlier release must read what a later one wrote.
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules");
    let now: Vec<String> = handed()
        .iter()
        .map(|input| {
            hook_record::line_of(input, Path::new("/app"), "2027-01-01T10:00:00Z", rules)
                .unwrap_or_else(|| panic!("the setup: no line for {input}"))
                .to_string()
        })
        .collect();
    assert_eq!(now, WRITTEN_BEFORE);
}

/// A record of `lines`, each chained to the one before it over its own text, as the hook chains them.
fn chained(lines: &[Value]) -> String {
    let (mut previous, mut out) = (hook_record::GENESIS.to_owned(), String::new());
    for line in lines {
        let mut line = line.clone();
        previous = hook_record::chain_of(&previous, &line.to_string());
        line["chain"] = json!(previous);
        out.push_str(&format!("{line}\n"));
    }
    out
}

fn seen(name: &str, record: &str) -> sv_report::hook::HookSeen {
    let scratch = sv_frameworks::scratch::Scratch::new(name);
    let path = scratch.path().join("record.jsonl");
    std::fs::write(&path, record).expect("writing the record");
    hook_record::read(&path, None)
}

#[test]
fn the_chain_is_over_what_the_line_holds_and_not_over_what_is_read_of_it() {
    // Lines this reader keeps less of than they hold: a field with no name here, one of the wrong shape, one that is
    // empty, and JSON's own nothing. A hash over the line as it was read would be another line's.
    let record = chained(&[
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "ls", "a_later_release_s": [1, 2] }),
        json!({ "event": "PostToolUse", "tool": "Bash", "command": "ls", "left_running": "perhaps" }),
        json!({ "event": "Stop", "claims": [], "session": null }),
    ]);
    let whole = seen("hook-line-chain", &record);
    assert_eq!((whole.chained, whole.broken_at), (3, None));
    assert_eq!((whole.commands, whole.turns), (2, 1));
    // And a change only to what nothing reads is still a changed line.
    let changed = record.replace("[1,2]", "[1,3]");
    assert_ne!(changed, record, "the setup");
    assert_eq!(seen("hook-line-changed", &changed).broken_at, Some(1));
}

#[test]
fn a_line_that_is_not_what_it_should_be_is_said_to_be_so() {
    let good = chained(&[json!({ "event": "Stop" }), json!({ "event": "Stop" })]);
    for bad in [
        "not json",
        "{\"event\":\"Stop\"",
        "7",
        "[]",
        "{\"event\":\"Stop\"}",
    ] {
        let read = seen("hook-line-bad", &format!("{good}{bad}\n{good}"));
        assert_eq!(read.broken_at, Some(3), "{bad}");
        assert_eq!(read.chained, 2, "{bad}");
        // And the lines after it are still read.
        assert!(read.turns >= 4, "{bad}: {} turns", read.turns);
    }
}

#[test]
fn what_was_said_in_turns_with_no_end_is_listed_oldest_first() {
    // Eight sessions whose names go the other way from their times. Until 1 January 2027 they came in another order
    // at each reading, so two reports on one record differed.
    let said = |n: usize| {
        json!({ "event": SAID, "session": format!("s{}", 9 - n), "at": format!("2027-01-01T10:00:0{n}Z"),
            "message": "m1", "claims": ["tests-pass"] })
    };
    let read = seen(
        "hook-line-order",
        &chained(&(0..8).map(said).collect::<Vec<_>>()),
    );
    let times: Vec<&str> = read
        .mismatches_mid_turn
        .iter()
        .map(|m| m.at.as_str())
        .collect();
    assert_eq!(times.len(), 8, "the setup");
    assert!(times.is_sorted(), "{times:?}");
}
