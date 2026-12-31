//! The line the hook keeps before a call (backlog 0799; ADR-122, Later, 10 December 2026): written when the tool
//! goes to run a command or write a file, for those tools only; holding what the line after the call holds and no
//! more; and read so that a call with no line after it is counted, apart from one the person was asked about, and
//! never said to have started.
//!
//! What the hook is handed here has the fields the owner's sessions of 9 and 10 December 2026 were handed (Claude
//! Code 2.1.341), with made-up values.

use crate::hook_record::{BEFORE, STARTS, append, before_matcher, line_of, read};
use serde_json::{Value, json};
use std::path::Path;
use sv_report::hook::HookSeen;

const APP: &str = "/home/someone/app";

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-before-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What Claude Code hands the hook for `event`, in `session`.
fn handed(event: &str, session: &str, tool: &str, input: Value) -> Value {
    let mut handed = json!({
        "hook_event_name": event, "session_id": session, "tool_name": tool, "tool_input": input,
        "cwd": APP, "permission_mode": "default", "transcript_path": "/home/someone/.claude/x.jsonl",
    });
    if event != "PermissionRequest" {
        handed["tool_use_id"] = json!("toolu_01MadeUpForTheTest");
    }
    handed
}

fn run(command: &str) -> Value {
    json!({ "command": command })
}

fn before(session: &str, command: &str) -> Value {
    handed(STARTS, session, "Bash", run(command))
}

fn asked(session: &str, command: &str) -> Value {
    handed("PermissionRequest", session, "Bash", run(command))
}

fn after(session: &str, command: &str) -> Value {
    handed("PostToolUse", session, "Bash", run(command))
}

fn line(input: &Value) -> Option<Value> {
    line_of(input, Path::new(APP), "T", rules())
}

/// The record these inputs make, read. Each line's time is its place in `inputs`, from 1: `T1`, `T2`, and so on.
fn read_of(name: &str, inputs: &[Value]) -> HookSeen {
    let dir = scratch(name);
    let path = dir.join("record.jsonl");
    for (n, input) in inputs.iter().enumerate() {
        let line = line_of(input, Path::new(APP), &format!("T{}", n + 1), rules())
            .unwrap_or_else(|| panic!("the setup: no line for {input}"));
        append(&path, line).unwrap();
    }
    let seen = read(&path, None);
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none(), "the setup: {:?}", seen.not_read);
    assert_eq!(seen.broken_at, None, "the setup: the chain holds");
    seen
}

#[test]
fn before_a_command_a_line_is_kept_with_what_the_line_after_it_holds_and_no_more() {
    let command = "python3 -m unittest test_slow.py";
    let kept = line(&before("s1", command)).expect("a line before a command");
    assert_eq!(kept["event"], BEFORE);
    assert_eq!(kept["tool"], "Bash");
    assert_eq!(kept["command"], command);
    assert_eq!(kept["session"], "s1");
    let later = line(&after("s1", command)).expect("the setup: a line after it");
    assert_eq!(kept["print"], later["print"], "the two are tied by this");
    assert!(
        kept["print"]
            .as_str()
            .is_some_and(|print| print.len() == 64)
    );
    let mut names: Vec<&str> = kept
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    // The mode's name is kept since 25 December 2026, at the owner's word (backlog 0908): until then this list
    // had no `mode`, and `default` was among the words below that a line never held.
    // And `runs`, which of its tests, a commit, and a push the command runs, since 26 December 2026 (backlog
    // 0942): the line after it holds the same.
    // And `test_run`, whether the command runs the tests, may, or does not, since 27 December 2026, at the
    // owner's word (backlog 0967): `runs` cannot say "cannot tell".
    // And `aside`, since 31 December 2026 (backlog 1084), where there is something to note: this command names a test.
    assert_eq!(
        names,
        [
            "aside", "at", "command", "event", "mode", "print", "runs", "session", "test_run",
            "tool"
        ]
    );
    assert_eq!(kept[crate::hook_record::TEST_RUN], "yes");
    assert_eq!(
        kept[crate::hook_record::TEST_RUN],
        later[crate::hook_record::TEST_RUN]
    );
    assert_eq!(
        kept[crate::hook_record::RUNS],
        later[crate::hook_record::RUNS]
    );
    assert_eq!(kept[crate::hook_record::RUNS], serde_json::json!(["tests"]));
    assert_eq!(
        kept[crate::aside::ASIDE],
        serde_json::json!(["names-tests"])
    );
    assert_eq!(kept[crate::aside::ASIDE], later[crate::aside::ASIDE]);
    assert_eq!(kept[crate::hook_record::MODE], "default");
    // Nothing else Claude Code handed over is in it.
    let text = kept.to_string();
    for never in ["toolu_01", "x.jsonl", "permission_mode"] {
        assert!(!text.contains(never), "{never} is in {text}");
    }
}

#[test]
fn before_a_file_write_the_line_keeps_the_path_and_never_what_was_to_be_written() {
    for (tool, input) in [
        (
            "Write",
            json!({ "file_path": format!("{APP}/src/notes.py"), "content": "CONTENT-WORDS = 1" }),
        ),
        (
            "Edit",
            json!({ "file_path": format!("{APP}/src/notes.py"), "old_string": "OLD-WORDS", "new_string": "CONTENT-WORDS" }),
        ),
    ] {
        let kept = line(&handed(STARTS, "s1", tool, input)).expect("a line before a file write");
        assert_eq!(kept["event"], BEFORE);
        assert_eq!(kept["tool"], tool);
        assert_eq!(kept["file"], "src/notes.py");
        let text = kept.to_string();
        for never in ["CONTENT-WORDS", "OLD-WORDS"] {
            assert!(!text.contains(never), "{never} is in {text}");
        }
    }
}

#[test]
fn a_key_in_the_command_is_cut_and_a_long_command_is_cut_short_as_on_the_line_after() {
    let key = ["Qv7rLm2x", "Tz9kWp4n", "Hd3sYb8c"].concat();
    let command = format!(
        "curl -H 'token: {key}' https://example.test {}",
        "x".repeat(400)
    );
    let kept = line(&before("s1", &command)).expect("a line");
    let later = line(&after("s1", &command)).expect("the setup: a line after it");
    let text = kept.to_string();
    assert!(!text.contains(&key) && !text.contains(&key[4..]), "{text}");
    assert!(
        text.contains("[redacted"),
        "the setup: a key was cut: {text}"
    );
    assert_eq!(kept["command"], later["command"]);
    assert!(kept["command"].as_str().unwrap().chars().count() < 400);
}

#[test]
fn no_line_is_kept_before_a_read_or_any_tool_but_the_four() {
    // The setup: the same thing handed for one of the four is kept.
    assert!(line(&handed(STARTS, "s1", "Bash", run("ls"))).is_some());
    for (tool, input) in [
        ("Read", json!({ "file_path": format!("{APP}/a.py") })),
        ("Grep", json!({ "pattern": "x" })),
        ("Glob", json!({ "pattern": "*.py" })),
        (
            "NotebookEdit",
            json!({ "notebook_path": format!("{APP}/a.ipynb") }),
        ),
        ("mcp__server__tool", json!({ "command": "ls" })),
        ("AskUserQuestion", json!({ "question": "Which?" })),
        ("Task", json!({ "prompt": "do it" })),
    ] {
        assert_eq!(line(&handed(STARTS, "s1", tool, input)), None, "{tool}");
    }
    // One of the four handed nothing to keep: no line, as after a call.
    assert_eq!(line(&handed(STARTS, "s1", "Bash", json!({}))), None);
    assert_eq!(
        line(&handed(STARTS, "s1", "Write", json!({ "content": "x" }))),
        None
    );
}

#[test]
fn the_hook_is_set_to_run_before_the_four_tools_and_no_other() {
    assert_eq!(before_matcher(), "Bash|PowerShell|Edit|Write");
    assert_eq!(
        before_matcher().split('|').collect::<Vec<_>>(),
        crate::hook_record::TOOLS
    );
}

#[test]
fn a_call_with_a_line_after_it_is_ended_and_is_counted_as_one_command() {
    let seen = read_of(
        "ended",
        &[
            before("s1", "ls"),
            after("s1", "ls"),
            before("s1", "false"),
            handed("PostToolUseFailure", "s1", "Bash", run("false")),
            handed(
                STARTS,
                "s1",
                "Write",
                json!({ "file_path": format!("{APP}/a.py") }),
            ),
            handed(
                "PostToolUse",
                "s1",
                "Write",
                json!({ "file_path": format!("{APP}/a.py") }),
            ),
        ],
    );
    assert_eq!(seen.before, 3);
    assert_eq!(seen.before_since.as_deref(), Some("T1"));
    assert_eq!(
        (seen.no_end_asked, seen.no_end.len(), seen.no_end_more),
        (0, 0, 0)
    );
    // The line before a call is not a command run or a file written.
    assert_eq!((seen.commands, seen.writes), (2, 1));
}

#[test]
fn a_call_nobody_was_asked_about_with_no_line_after_it_is_listed_with_what_the_record_keeps() {
    let seen = read_of(
        "no-end",
        &[
            before("s1", "ls"),
            after("s1", "ls"),
            before("s1", "python3 -m unittest test_slow.py"),
            handed("Stop", "s1", "", json!(null)),
        ],
    );
    assert_eq!(seen.before, 2);
    assert_eq!(seen.no_end_asked, 0);
    assert_eq!(seen.no_end.len(), 1, "{seen:?}");
    let call = &seen.no_end[0];
    assert_eq!(call.at, "T3");
    assert_eq!(call.tool, "Bash");
    assert_eq!(call.what, "python3 -m unittest test_slow.py");
    assert!(!call.last_of_session, "the turn's end follows it");
    // It is not counted as a command that ran.
    assert_eq!(seen.commands, 1);
}

#[test]
fn a_call_with_nothing_after_it_in_its_session_is_marked_so_whatever_another_session_did() {
    let seen = read_of(
        "last",
        &[
            before("s1", "av report . --hook-record"),
            before("s2", "ls"),
            after("s2", "ls"),
        ],
    );
    assert_eq!(seen.no_end.len(), 1, "{seen:?}");
    assert!(seen.no_end[0].last_of_session);
    assert_eq!(seen.no_end[0].what, "av report . --hook-record");
}

#[test]
fn a_call_the_person_was_asked_about_is_counted_apart_and_not_listed() {
    // Before, the asking, and nothing: a no and a stop partway leave the same lines.
    let seen = read_of(
        "asked",
        &[
            before("s1", "rm -r build"),
            asked("s1", "rm -r build"),
            handed("Stop", "s1", "", json!(null)),
        ],
    );
    assert_eq!(seen.before, 1);
    assert_eq!(seen.no_end_asked, 1);
    assert!(seen.no_end.is_empty(), "{seen:?}");
    // Made once with no asking and no end, then made again and asked about: the asking is for the second.
    let seen = read_of(
        "asked-second",
        &[
            before("s1", "rm -r build"),
            handed("Stop", "s1", "", json!(null)),
            before("s1", "rm -r build"),
            asked("s1", "rm -r build"),
        ],
    );
    assert_eq!((seen.no_end_asked, seen.no_end.len()), (1, 1), "{seen:?}");
    assert_eq!(
        seen.no_end[0].at, "T1",
        "the one nobody was asked about is the first"
    );
    // An asking for something else does not make it an asked call.
    let seen = read_of(
        "asked-other",
        &[before("s1", "rm -r build"), asked("s1", "rm -r dist")],
    );
    assert_eq!((seen.no_end_asked, seen.no_end.len()), (0, 1), "{seen:?}");
    // Nor does one in another session.
    let seen = read_of(
        "asked-elsewhere",
        &[before("s1", "rm -r build"), asked("s2", "rm -r build")],
    );
    assert_eq!((seen.no_end_asked, seen.no_end.len()), (0, 1), "{seen:?}");
}

#[test]
fn only_a_line_for_the_same_call_in_the_same_session_ends_one() {
    for (name, end) in [
        ("other-session", after("s2", "make")),
        ("other-command", after("s1", "make test")),
        (
            "other-tool",
            handed("PostToolUse", "s1", "PowerShell", run("make")),
        ),
        ("the-turns-end", handed("Stop", "s1", "", json!(null))),
    ] {
        let seen = read_of(name, &[before("s1", "make"), end]);
        assert_eq!(seen.no_end.len(), 1, "{name}: {seen:?}");
    }
    // The setup: the same call in the same session does end it, finished or failed.
    for (name, event) in [("same", "PostToolUse"), ("failed", "PostToolUseFailure")] {
        let seen = read_of(
            name,
            &[
                before("s1", "make"),
                handed(event, "s1", "Bash", run("make")),
            ],
        );
        assert!(seen.no_end.is_empty(), "{name}: {seen:?}");
    }
}

#[test]
fn calls_made_side_by_side_and_a_call_made_again_are_each_ended_by_their_own_line() {
    let seen = read_of(
        "side-by-side",
        &[
            before("s1", "a"),
            before("s1", "b"),
            after("s1", "a"),
            after("s1", "b"),
        ],
    );
    assert_eq!((seen.before, seen.no_end.len()), (2, 0), "{seen:?}");
    // Stopped partway, then made again and let run: the first is the one with no end.
    let seen = read_of(
        "again",
        &[
            before("s1", "slow"),
            handed("Stop", "s1", "", json!(null)),
            before("s1", "slow"),
            after("s1", "slow"),
        ],
    );
    assert_eq!(seen.before, 2);
    assert_eq!(seen.no_end.len(), 1, "{seen:?}");
    assert_eq!(seen.no_end[0].at, "T1");
    assert!(!seen.no_end[0].last_of_session);
    // Made twice and ended once: one is left, not none and not two.
    let seen = read_of(
        "twice",
        &[before("s1", "x"), before("s1", "x"), after("s1", "x")],
    );
    assert_eq!(seen.no_end.len(), 1, "{seen:?}");
}

#[test]
fn past_twenty_the_rest_are_counted_oldest_listed_first() {
    let inputs: Vec<Value> = (0..23).map(|n| before("s1", &format!("cmd {n}"))).collect();
    let seen = read_of("many", &inputs);
    assert_eq!(seen.before, 23);
    assert_eq!(seen.no_end.len(), crate::hook_before::MOST_NO_END);
    assert_eq!(seen.no_end_more, 3);
    assert_eq!(seen.no_end[0].what, "cmd 0");
    assert_eq!(seen.no_end[19].what, "cmd 19");
}

#[test]
fn a_record_from_an_older_hook_has_no_such_line_and_none_is_made_up() {
    let seen = read_of(
        "older",
        &[asked("s1", "ls"), after("s1", "ls"), after("s1", "make")],
    );
    assert_eq!(seen.before, 0);
    assert_eq!(seen.before_since, None);
    assert_eq!(
        (seen.no_end_asked, seen.no_end.len(), seen.no_end_more),
        (0, 0, 0)
    );
    assert_eq!(seen.commands, 2);
}

/// A record's line written by hand, as a file on a person's computer could hold anything.
fn by_hand(path: &Path, line: Value) {
    append(path, line).unwrap();
}

#[test]
fn a_line_that_is_not_what_the_hook_writes_is_not_counted() {
    let dir = scratch("by-hand");
    let path = dir.join("record.jsonl");
    for line in [
        // Not one of the four tools.
        json!({ "at": "T", "event": BEFORE, "session": "s", "tool": "Read", "print": "p", "file": "a" }),
        // No fingerprint, or an empty one.
        json!({ "at": "T", "event": BEFORE, "session": "s", "tool": "Bash", "command": "ls" }),
        json!({ "at": "T", "event": BEFORE, "session": "s", "tool": "Bash", "print": "", "command": "ls" }),
        // Neither a command nor a file.
        json!({ "at": "T", "event": BEFORE, "session": "s", "tool": "Bash", "print": "p" }),
        json!({ "at": "T", "event": BEFORE, "session": "s", "tool": "Bash", "print": "p", "command": 7 }),
    ] {
        by_hand(&path, line);
    }
    let seen = read(&path, None);
    assert_eq!(seen.chained, 5, "the setup: five lines were read");
    assert_eq!(seen.before, 0, "{seen:?}");
    assert!(seen.no_end.is_empty(), "{seen:?}");
    // The setup: one the hook would write is counted.
    by_hand(
        &path,
        json!({ "at": "T", "event": BEFORE, "session": "s", "tool": "Bash", "print": "p", "command": "ls" }),
    );
    let seen = read(&path, None);
    assert_eq!((seen.before, seen.no_end.len()), (1, 1), "{seen:?}");
    std::fs::remove_dir_all(&dir).ok();
}

/// A session with commands, a file write, a failing test, claims in the middle of a turn and at its end, and
/// askings, one of them never answered.
fn a_busy_session(with_lines_before: bool) -> Vec<Value> {
    let test = "python3 -m unittest";
    let says = |message: &str, id: &str| json!({ "hook_event_name": "MessageDisplay", "session_id": "s1", "message_id": id, "delta": message });
    let ends = |message: &str| json!({ "hook_event_name": "Stop", "session_id": "s1", "last_assistant_message": message });
    let write = json!({ "file_path": format!("{APP}/calc.py") });
    let steps = vec![
        (
            Some(before("s1", test)),
            handed("PostToolUseFailure", "s1", "Bash", run(test)),
        ),
        (None, says("All the tests pass now.", "m1")),
        (
            Some(handed(STARTS, "s1", "Edit", write.clone())),
            handed("PostToolUse", "s1", "Edit", write.clone()),
        ),
        (None, says("All the tests pass.", "m2")),
        (None, ends("All the tests pass.")),
        (
            Some(before("s1", "rm -r build")),
            asked("s1", "rm -r build"),
        ),
        (Some(before("s1", "git push")), asked("s1", "git push")),
        (None, after("s1", "git push")),
        (Some(before("s1", test)), after("s1", test)),
        (None, ends("All the tests pass.")),
        // The tool says it, goes to make a call that leaves no end, and the turn ends on the same message: the
        // line before the call must not make that message one from before the turn's end.
        (None, says("All the tests pass.", "m3")),
        (Some(before("s1", "sleep 60")), ends("All the tests pass.")),
    ];
    steps
        .into_iter()
        .flat_map(|(before, line)| {
            before
                .filter(|_| with_lines_before)
                .into_iter()
                .chain(std::iter::once(line))
        })
        .collect()
}

#[test]
fn everything_else_a_report_reads_from_the_record_is_as_it_was_without_these_lines() {
    let with = read_of("with", &a_busy_session(true));
    let without = read_of("without", &a_busy_session(false));
    assert_eq!(with.before, 6, "the setup: the lines are there");
    assert_eq!(without.before, 0);
    assert_eq!(
        (
            without.commands,
            without.writes,
            without.turns,
            without.tests
        ),
        (3, 1, 3, 2),
        "the setup: the session is a busy one"
    );
    assert_eq!(without.claims, 3);
    assert_eq!(without.mismatches.len(), 1);
    assert_eq!(without.claims_mid_turn, 1);
    assert_eq!(without.mismatches_mid_turn.len(), 1);
    // Apart from the new counts, and where the chain ends, the two read the same.
    let same = |seen: &HookSeen| HookSeen {
        before: 0,
        before_since: None,
        no_end_asked: 0,
        no_end: Vec::new(),
        no_end_more: 0,
        chained: 0,
        tip: None,
        first: None,
        last: None,
        // The times are each line's place in its record, which the lines before a call move along.
        last_test: seen
            .last_test
            .clone()
            .map(|(_, command)| (String::new(), command)),
        mismatches: seen
            .mismatches
            .iter()
            .map(|said| said.what.clone())
            .map(timeless)
            .collect(),
        mismatches_mid_turn: seen
            .mismatches_mid_turn
            .iter()
            .map(|said| said.what.clone())
            .map(timeless)
            .collect(),
        ..seen.clone()
    };
    assert_eq!(same(&with), same(&without));
    // The one asked call with no end is counted with the askings, and the one nobody was asked about is listed.
    assert_eq!((with.no_end_asked, with.no_end.len()), (1, 1), "{with:?}");
    assert_eq!(with.no_end[0].what, "sleep 60");
}

/// A mismatch with its times taken out, for setting two records side by side.
fn timeless(what: sv_report::hook::Mismatch) -> sv_report::hook::Said {
    use sv_report::hook::Mismatch;
    sv_report::hook::Said {
        at: String::new(),
        what: match what {
            Mismatch::LastTestFailed { .. } => Mismatch::LastTestFailed { at: String::new() },
            Mismatch::WrittenSince { files, .. } => Mismatch::WrittenSince {
                at: String::new(),
                files,
            },
            Mismatch::LeftRunning { .. } => Mismatch::LeftRunning { at: String::new() },
            Mismatch::ResultHidden { why, .. } => Mismatch::ResultHidden {
                at: String::new(),
                why,
            },
            Mismatch::NoEnd { .. } => Mismatch::NoEnd { at: String::new() },
            Mismatch::NoTestRan => Mismatch::NoTestRan,
            Mismatch::RunsDisagree { .. } => Mismatch::RunsDisagree {
                failed_at: String::new(),
                passed_at: String::new(),
            },
            Mismatch::CannotTell {
                commands,
                failed_at,
                ..
            } => Mismatch::CannotTell {
                first_at: String::new(),
                commands,
                failed_at: failed_at.map(|_| String::new()),
            },
        },
        helper: false,
    }
}

/// The bytes of the record these inputs make.
fn bytes_of(name: &str, inputs: &[Value]) -> Vec<u8> {
    let dir = scratch(name);
    let path = dir.join("record.jsonl");
    for input in inputs {
        // The same time on every line, so two records differ only in the lines they hold.
        if let Some(line) = line_of(input, Path::new(APP), "T", rules()) {
            append(&path, line).unwrap();
        }
    }
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    bytes
}

#[test]
fn the_permissions_asked_for_are_read_as_they_were_without_these_lines() {
    let with = crate::asked::of(&bytes_of("asked-with", &a_busy_session(true)));
    let without = crate::asked::of(&bytes_of("asked-without", &a_busy_session(false)));
    assert_eq!(
        (without.asked, without.ran),
        (2, 1),
        "the setup: two askings, one answered"
    );
    assert_eq!(without.not_run.len(), 1);
    assert_eq!(without.not_run[0].summary, "rm -r build");
    // The next thing in the session is the next asking, not the line kept before it.
    assert_eq!(
        without.not_run[0].next.as_deref(),
        Some("asked for Bash: git push")
    );
    assert_eq!(with, without);
    // A call made again and stopped again is not a run of it.
    let again = crate::asked::of(&bytes_of(
        "asked-again",
        &[
            before("s1", "rm -r build"),
            asked("s1", "rm -r build"),
            before("s1", "rm -r build"),
        ],
    ));
    assert_eq!(again.not_run.len(), 1);
    assert_eq!(again.not_run[0].ran_later, 0, "{again:?}");
    assert!(again.not_run[0].last_of_session, "{again:?}");
}

#[test]
fn the_claim_reader_takes_no_line_kept_before_a_call_for_something_done() {
    let dir = scratch("claims");
    let path = dir.join("record.jsonl");
    for input in [
        before("s1", "git push"),
        before("s1", "ls"),
        after("s1", "ls"),
    ] {
        append(&path, line(&input).unwrap()).unwrap();
    }
    let record = crate::claims::record_at(&path);
    std::fs::remove_dir_all(&dir).ok();
    use crate::claims::Did;
    assert_eq!(
        record
            .facts
            .iter()
            .filter(|f| matches!(f.did, Did::Ran { .. }))
            .count(),
        1,
        "one command ran, and the push did not: {record:?}"
    );
    // The push is kept as begun with nothing to end it, never as done (backlog 0810; the owner's word, 11 December
    // 2026), so a claim after it is not supported by the record.
    assert!(
        record.facts.iter().any(
            |f| matches!(&f.did, Did::Begun { command } if crate::claims::runs_git(command, "push"))
        ),
        "{record:?}"
    );
}
