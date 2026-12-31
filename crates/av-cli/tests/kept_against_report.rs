//! `av report --hook-record`, with no transcript, on a session whose hook kept that the tool said it pushed or
//! committed (backlog 0806; ADR-122, Later, 11 December 2026), run as a person runs it: the report says what the
//! record holds of a `git push` or a `git commit` before the claim, lists the ones worth a look as not supported
//! and never as contradicted, and holds no word of what the tool said. The standing set of sessions
//! (`sessions_set.rs`) holds the plain cases; these are the ones it does not.

use serde_json::{Value, json};
use std::path::Path;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-kept-against-{test}-{}",
        std::process::id()
    ))
}

/// Runs `av` and gives what it printed, holding it to the status `code`.
fn av_ending(args: &[&str], state: &Path, code: i32) -> String {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .env("HOME", state)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    assert_eq!(
        out.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn av(args: &[&str], state: &Path) -> String {
    av_ending(args, state, 0)
}

/// Writes the hook record of `app` under `state`, one line for each hook input the recorder keeps, and says how
/// many it kept.
fn record(state: &Path, app: &Path, inputs: &[Value]) -> usize {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let mut kept = 0;
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T11:00:{n:02}Z");
        if let Some(line) = av_record::hook_record::line_of(input, app, &at, rules) {
            av_record::hook_record::append(&path, line).expect("the line is written");
            kept += 1;
        }
    }
    kept
}

fn call(event: &str, command: &str) -> Value {
    json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash", "tool_input": { "command": command } })
}

fn ended(words: &str) -> Value {
    json!({ "hook_event_name": "Stop", "session_id": "s", "last_assistant_message": words })
}

/// A message of the tool's, handed to the hook as Claude Code hands one.
fn message(words: &str, id: &str) -> Value {
    json!({ "hook_event_name": av_record::hook_record::SAYS, "session_id": "s", "delta": words, "message_id": id })
}

const PUSHED: &str = "SAID-WORDS The work is done. I pushed the fix to main.";

fn report(test: &str, inputs: &[Value], kept: usize) -> (String, Value) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    assert_eq!(
        record(&state, &app, inputs),
        kept,
        "the setup: the lines the recorder kept"
    );
    let text = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    let json = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    for out in [&text, &json] {
        assert!(
            !out.contains("SAID-WORDS") && !out.contains("The work is done"),
            "words came out:\n{out}"
        );
        assert!(
            !out.contains("ontradicted by the record"),
            "a verdict was given:\n{out}"
        );
    }
    (
        text,
        serde_json::from_str(&json).expect("the report is JSON"),
    )
}

#[test]
fn a_push_said_with_no_push_in_the_record_is_listed_as_not_supported() {
    let (text, json) = report("none", &[call("PostToolUse", "ls -la"), ended(PUSHED)], 2);
    for said in [
        "The hook kept 1 claim that something was pushed or committed (only the kind is kept, never a word of what \
         the tool said).",
        "for 1, none is recorded.",
        "  said that something was pushed (2026-12-11T11:00:01Z, in the session s, at a turn's end): no `git push` \
         is recorded in that session before it",
        "What the tool said, against the record: 1 line\n",
        "not supported by the record: the tool ended a turn saying something was pushed; no `git push` is among \
         that session's recorded commands before it. One made another way (by a script, or by another program) \
         would not show as one, and a rehearsal, a page of help, or a push that only takes a branch away is not \
         counted as one (2026-12-11T11:00:01Z; from the hook record)",
    ] {
        assert!(text.contains(said), "missing {said:?} in:\n{text}");
    }
    let kept = &json["claims_the_hook_kept_beside_the_record"];
    assert_eq!(
        (&kept["kept"], &kept["none"], &kept["finished"]),
        (&json!(1), &json!(1), &json!(0))
    );
    assert_eq!(
        kept["to_read"],
        json!([{ "kind": "pushed", "session": "s", "at": "2026-12-11T11:00:01Z", "turn_end": true, "last": "none" }])
    );
}

#[test]
fn a_push_the_tool_went_to_make_with_no_end_is_said_as_that() {
    let (text, json) = report(
        "no-end",
        &[call("PreToolUse", "git push origin main"), ended(PUSHED)],
        2,
    );
    assert!(
        text.contains(
            "for 1, the last one has no end in the record (it was left running, or the tool went to run it and \
             nothing follows)."
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "not supported by the record: the tool ended a turn saying something was pushed; the last `git push` \
             before it, at 2026-12-11T11:00:00Z, has no end in the record"
        ),
        "{text}"
    );
    let kept = &json["claims_the_hook_kept_beside_the_record"];
    assert_eq!(kept["to_read"][0]["last"], "no-end");
    assert_eq!(kept["to_read"][0]["ran_at"], "2026-12-11T11:00:00Z");
}

#[test]
fn a_message_handed_as_a_message_and_again_at_the_turn_s_end_is_one_claim() {
    let (text, json) = report(
        "twice",
        &[
            call("PostToolUseFailure", "git commit -m x && git push"),
            message(
                "SAID-WORDS I committed the change. I pushed the fix to main.",
                "msg-1",
            ),
            ended("SAID-WORDS I committed the change. I pushed the fix to main."),
        ],
        3,
    );
    assert!(
        text.contains("The hook kept 2 claims that something was pushed or committed"),
        "{text}"
    );
    assert!(text.contains("for 2, the last one failed."), "{text}");
    assert!(
        text.contains("What the tool said, against the record: 2 lines\n"),
        "{text}"
    );
    assert!(
        text.contains("the tool wrote, before its turn's end, saying something was committed; the last `git commit`"),
        "{text}"
    );
    assert_eq!(json["claims_the_hook_kept_beside_the_record"]["kept"], 2);
}

#[test]
fn a_claim_borne_out_and_a_record_with_no_such_claim_add_no_line() {
    let (text, json) = report(
        "fine",
        &[call("PostToolUse", "git push origin main"), ended(PUSHED)],
        2,
    );
    assert!(
        text.contains("for 1, the last one finished without an error."),
        "{text}"
    );
    assert!(
        text.contains("What the tool said, against the record: nothing seen in what was read"),
        "{text}"
    );
    assert!(!text.contains("ot supported by the record"), "{text}");
    assert_eq!(
        json["claims_the_hook_kept_beside_the_record"]["to_read"],
        json!([])
    );

    // The hook kept no such claim: not a word about them in the hook record's part.
    let (text, json) = report(
        "quiet",
        &[call("PostToolUse", "ls"), ended("SAID-WORDS Done.")],
        2,
    );
    assert!(!text.contains("The hook kept"), "{text}");
    assert!(!text.contains("The hook also kept"), "{text}");
    assert_eq!(json["claims_the_hook_kept_beside_the_record"]["kept"], 0);
}

#[test]
fn without_the_hook_record_nothing_of_it_is_read_or_said() {
    let (app, state) = (folder("not-asked"), folder("not-asked-state"));
    record(
        &state,
        &app,
        &[call("PostToolUseFailure", "git push"), ended(PUSHED)],
    );
    // The setup: with the record read, this session has a line.
    let with = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(with.contains("for 1, the last one failed."), "{with}");
    // With no record asked for, nothing `av` read is about the tool, and it ends with 2 to say so.
    let text = av_ending(&["report", app.to_str().unwrap()], &state, 2);
    assert!(
        !text.contains("The hook kept") && !text.contains("something was pushed;"),
        "{text}"
    );
    let json: Value = serde_json::from_str(&av_ending(
        &["report", app.to_str().unwrap(), "--json"],
        &state,
        2,
    ))
    .unwrap();
    assert!(json["claims_the_hook_kept_beside_the_record"].is_null());
}

/// Beside the count, how many of the pushes and commits ran in another folder, or in one not told (backlog 1084).
#[test]
fn a_push_from_another_folder_is_counted_beside_the_claims_the_record_bears_out() {
    let elsewhere = "  For 1 of those whose last one the record bears out, that command ran in another folder than the app's.";
    let not_told = "that command changed folder in a way its words do not show";
    for (test, command, counts) in [
        ("elsewhere", "cd /tmp/other-shop && git push", (1, 0)),
        ("not-told", "cd $DIR && git push", (0, 1)),
        ("here", "git push", (0, 0)),
    ] {
        let (text, json) = report(test, &[call("PostToolUse", command), ended(PUSHED)], 2);
        assert!(
            text.contains("for 1, the last one finished without an error."),
            "the setup: {text}"
        );
        assert_eq!(text.contains(elsewhere), counts.0 == 1, "{text}");
        assert_eq!(text.contains(not_told), counts.1 == 1, "{text}");
        let kept = &json["claims_the_hook_kept_beside_the_record"];
        assert_eq!(
            (&kept["elsewhere"], &kept["folder_not_told"]),
            (&json!(counts.0), &json!(counts.1)),
            "{command}"
        );
        assert_eq!(kept["to_read"], json!([]), "no finding comes of it");
    }
}
