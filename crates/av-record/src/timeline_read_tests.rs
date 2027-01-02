//! How the timeline names each record and its tier, tells a call that was answered from one that was not, and reads
//! a record from where it is kept (backlog 0955, from the first weekly run of changed lines).

use super::*;
use crate::passthrough::{Answer, Call, asked_line, line_of, numbered, started_line};
use crate::state_home_for_tests::StateHome;
use serde_json::json;

#[test]
fn each_record_and_each_tier_is_named_in_the_report_s_words() {
    let said: Vec<(&str, &str)> = [
        From::Hook,
        From::Proxy,
        From::BuildLoop,
        From::Git,
        From::Transcript,
    ]
    .into_iter()
    .map(|from| (from.said(), from.tier().said()))
    .collect();
    assert_eq!(
        said,
        [
            ("the hook record", "recorded by the harness"),
            ("the pass-through's record", "recorded by the harness"),
            ("sv's record of the tool's calls", "a checker's own record"),
            ("git's history", "git's history"),
            ("the tool's transcript", "the tool's own word"),
        ]
    );
}

fn call(tool: &str) -> Call {
    Call {
        tool: tool.to_owned(),
        args_sha256: "0".repeat(64),
        args_bytes: 2,
        summary: "{}".to_owned(),
    }
}

fn record(lines: &[ProxyLine]) -> Vec<u8> {
    lines
        .iter()
        .map(|line| format!("{}\n", line.written().unwrap()))
        .collect::<String>()
        .into_bytes()
}

#[test]
fn a_call_answered_in_its_own_run_is_one_line_and_one_never_answered_is_said_so() {
    let at = |second: u32| format!("2026-12-28T10:00:{second:02}Z");
    let answered = |second, tool: &str, number| {
        numbered(line_of(&at(second), &call(tool), Some(Answer::Ok)), number)
    };
    // Two runs of `av proxy`, each counting its calls from 1. In the first, call 1 is answered and call 2 is not; in
    // the second it is the other way round.
    let bytes = record(&[
        started_line(&at(1)),
        asked_line(&at(2), 1, &call("one")),
        answered(3, "one", 1),
        asked_line(&at(4), 2, &call("two")),
        started_line(&at(5)),
        asked_line(&at(6), 1, &call("three")),
        asked_line(&at(7), 2, &call("four")),
        answered(8, "four", 2),
    ]);
    let timeline = of(None, Some(&bytes));
    assert_eq!((timeline.not_known, timeline.no_time), (0, 0));
    let calls: Vec<(&str, bool)> = timeline
        .events
        .iter()
        .filter(|e| e.what.contains("'s one:") || !e.what.contains("started in front"))
        .map(|e| (&e.at[17..19], e.what.contains(": it answered.")))
        .collect();
    assert_eq!(
        calls,
        [("03", true), ("04", false), ("06", false), ("08", true)]
    );
}

const SAID: &str = "the record";
const NONE: &str = "there is none";

#[test]
fn a_record_is_read_whole_up_to_the_most_and_not_at_all_past_it() {
    let dir = sv_check::test_support::scratch("bytes-of");
    let path = dir.join("record.jsonl");
    let read = |most| bytes_of(Some(path.clone()), SAID, NONE, most);
    assert_eq!(
        bytes_of(None, SAID, NONE, 9),
        Err("this computer has no folder for the record".to_owned())
    );
    assert_eq!(read(9), Err(NONE.to_owned()));
    std::fs::write(&path, b"12345").unwrap();
    assert_eq!(read(9), Ok(b"12345".to_vec()));
    assert_eq!(read(5), Ok(b"12345".to_vec()), "exactly the most");
    let too_large = Err("the record is larger than av reads".to_owned());
    assert_eq!(read(4), too_large, "one byte past it");
    assert_eq!(read(2), too_large);
    // A folder in its place is no record.
    assert_eq!(
        bytes_of(Some(dir.to_path_buf()), SAID, NONE, 9),
        Err(NONE.to_owned())
    );
}

#[test]
fn an_app_s_timeline_holds_the_records_asked_for_and_says_which_were_not_read() {
    let state = StateHome::new("timeline-read-for");
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let hook = crate::hook_record::record_of(&app).unwrap();
    let proxy = crate::passthrough::record_of(&app).unwrap();
    for path in [&hook, &proxy] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    }
    let ran = json!({ "at": "2026-12-28T10:00:01Z", "event": "PostToolUse", "session": "s",
                      "tool": "Bash", "command": "ls" });
    std::fs::write(&hook, format!("{ran}\n")).unwrap();
    std::fs::write(&proxy, record(&[started_line("2026-12-28T10:00:02Z")])).unwrap();

    let both = read_for(&app, true, true, AlreadyRead::default());
    assert_eq!(both.read, [From::Hook, From::Proxy]);
    let from: Vec<From> = both.events.iter().map(|e| e.from).collect();
    assert_eq!(from, [From::Hook, From::Proxy]);
    assert_eq!(
        both.not_read,
        [
            "sv has kept no record of the tool's calls for this app",
            "git's history: git could not say what it holds, or the folder has no commits",
        ]
    );
    // A record the person did not ask for is not read, and is not said to be missing.
    let one = read_for(&app, true, false, AlreadyRead::default());
    assert_eq!(one.read, [From::Hook]);
    assert_eq!(one.not_read, both.not_read);
    // One asked for and not there is said.
    std::fs::remove_file(&proxy).unwrap();
    let gone = read_for(&app, true, true, AlreadyRead::default());
    assert_eq!(gone.read, [From::Hook]);
    assert_eq!(
        gone.not_read[0],
        "the pass-through has kept no record for this app"
    );
}
