//! A session's events in order (backlog 0783, its first step): each line a record holds becomes one line of the
//! timeline, in the words for its kind, by its time; lines with no time or of a kind not known are counted and left
//! out; and only the newest are kept past the most a report shows.

use crate::hook_line::HookLine;
use crate::hook_record::{SAYS, line_of};
use crate::passthrough;
use crate::proxy_line::ProxyLine;
use crate::timeline::{Event, From, MOST_LINES, Tier, Timeline, of, of_hook_line, of_proxy_line};
use serde_json::{Value, json};
use std::path::Path;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// The line the hook writes for `input`, at `at`.
fn hook(input: Value, at: &str) -> Value {
    line_of(&input, Path::new("/app"), at, rules()).expect("the setup: the hook keeps a line")
}

fn tool(event: &str, name: &str, input: Value) -> Value {
    json!({ "hook_event_name": event, "session_id": "s", "tool_name": name, "tool_input": input })
}

fn bytes(lines: &[Value]) -> Vec<u8> {
    lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        .into_bytes()
}

fn whats(timeline: &Timeline) -> Vec<&str> {
    timeline
        .events
        .iter()
        .map(|event| event.what.as_str())
        .collect()
}

#[test]
fn each_kind_of_line_the_hook_writes_is_said_in_its_own_words() {
    let said = |input: Value| {
        of_hook_line(&HookLine::of(&hook(input, "2026-12-11T07:00:00Z"))).expect("a kind it knows")
    };
    let bash = |command: &str| json!({ "command": command });
    let write = json!({ "file_path": "/app/src/a.py", "content": "x" });
    assert_eq!(
        said(tool("PreToolUse", "Bash", bash("ls -la"))),
        "the tool went to run: ls -la"
    );
    assert_eq!(
        said(tool("PreToolUse", "Write", write.clone())),
        "the tool went to write src/a.py"
    );
    assert_eq!(
        said(tool("PermissionRequest", "Bash", bash("rm x"))),
        "you were asked to let Bash run, given: rm x"
    );
    assert_eq!(
        said(tool(
            "PermissionRequest",
            "ExitPlanMode",
            json!({ "plan": "a plan" })
        )),
        "you were asked to let ExitPlanMode run"
    );
    assert_eq!(
        said(tool("PostToolUse", "Bash", bash("ls -la"))),
        "the tool ran: ls -la"
    );
    assert_eq!(
        said(tool("PostToolUse", "Write", write.clone())),
        "the tool wrote src/a.py"
    );
    assert_eq!(
        said(tool("PostToolUseFailure", "Bash", bash("false"))),
        "the tool ran this, and it ended with an error: false"
    );
    assert_eq!(
        said(tool("PostToolUseFailure", "Write", write)),
        "the tool went to write src/a.py, and it ended with an error"
    );
    assert_eq!(
        said(tool(
            "PostToolUse",
            "Bash",
            json!({ "command": "sleep 99", "run_in_background": true })
        )),
        "the tool started this and left it running: sleep 99"
    );
    assert_eq!(
        said(
            json!({ "hook_event_name": SAYS, "session_id": "s", "message_id": "m",
            "delta": "All tests pass. I pushed the branch." })
        ),
        "the tool wrote you a message that says: the tests pass, something was pushed"
    );
    assert_eq!(
        said(
            json!({ "hook_event_name": "Stop", "session_id": "s", "last_assistant_message": "Committed as abc1234." })
        ),
        "the tool's turn ended, its last message saying: something was committed"
    );
    assert_eq!(
        said(
            json!({ "hook_event_name": "Stop", "session_id": "s", "last_assistant_message": "Here you go." })
        ),
        "the tool's turn ended"
    );
    // Another tool's run, which the record keeps while an asking for that tool is open: written here by hand.
    assert_eq!(
        of_hook_line(&HookLine::of(
            &json!({ "event": "Ran", "tool": "mcp__x__y", "session": "s" })
        ))
        .unwrap(),
        "mcp__x__y ran"
    );
    assert_eq!(
        of_hook_line(&HookLine::of(
            &json!({ "event": "Ran", "tool": "mcp__x__y", "failed": true })
        ))
        .unwrap(),
        "mcp__x__y ran, and ended with an error"
    );
    // A kind this reader does not know, and a line with no kind: nothing is made up for it.
    assert_eq!(
        of_hook_line(&HookLine::of(
            &json!({ "event": "SomethingNew", "tool": "Bash" })
        )),
        None
    );
    assert_eq!(
        of_hook_line(&HookLine::of(&json!({ "tool": "Bash", "command": "ls" }))),
        None
    );
    assert_eq!(
        of_hook_line(&HookLine::of(&json!({ "event": "Before", "tool": "Bash" }))),
        None
    );
    // A message's line with no kind of claim on it, which the hook never writes: nothing is said for it.
    assert_eq!(
        of_hook_line(&HookLine::of(&json!({ "event": "Said", "session": "s" }))),
        None
    );
    assert_eq!(
        of_hook_line(&HookLine::of(&json!({ "event": "Said", "claims": [] }))),
        None
    );
}

#[test]
fn each_kind_of_line_the_pass_through_writes_is_said_in_its_own_words() {
    let call = passthrough::Call {
        tool: "delete_file".to_owned(),
        args_sha256: "0".repeat(64),
        args_bytes: 20,
        summary: "{\"path\":\"notes.txt\"}".to_owned(),
    };
    let said = |answer| of_proxy_line(&passthrough::line_of("T", &call, answer)).unwrap();
    assert_eq!(
        said(Some(passthrough::Answer::Ok)),
        "the tool called a tool server's delete_file: it answered. It was given: {\"path\":\"notes.txt\"}"
    );
    assert!(
        said(Some(passthrough::Answer::ToolError))
            .contains("delete_file: the tool ran and said it failed.")
    );
    assert!(
        said(Some(passthrough::Answer::Refused { code: -32000 }))
            .contains("delete_file: the server turned it down (its error -32000).")
    );
    assert!(said(None).contains("delete_file: no answer came before the pass-through ended."));
    assert_eq!(
        of_proxy_line(&passthrough::started_line("T")).unwrap(),
        "the pass-through started in front of a tool server"
    );
    assert_eq!(of_proxy_line(&ProxyLine::of(json!({ "at": "T" }))), None);
    assert_eq!(
        of_proxy_line(&ProxyLine::of(json!({ "at": "T", "tool": "x" }))),
        None
    );
}

#[test]
fn the_two_records_are_set_in_one_order_by_time_and_a_record_s_own_order_is_kept_within_a_second() {
    let ran = |command: &str, at: &str| {
        hook(
            tool("PostToolUse", "Bash", json!({ "command": command })),
            at,
        )
    };
    let hook_record = bytes(&[
        ran("first", "2026-12-11T07:00:01Z"),
        ran("third, same second, hook", "2026-12-11T07:00:03Z"),
        ran("fourth, same second, hook", "2026-12-11T07:00:03Z"),
        ran("sixth", "2026-12-11T07:00:09Z"),
    ]);
    let proxy_record = bytes(&[
        passthrough::started_line("2026-12-11T07:00:02Z")
            .written()
            .unwrap(),
        json!({ "at": "2026-12-11T07:00:03Z", "tool": "t", "answer": "ok", "summary": "" }),
    ]);
    let both = of(Some(&hook_record), Some(&proxy_record));
    assert_eq!(
        whats(&both),
        [
            "the tool ran: first",
            "the pass-through started in front of a tool server",
            "the tool ran: third, same second, hook",
            "the tool ran: fourth, same second, hook",
            "the tool called a tool server's t: it answered",
            "the tool ran: sixth",
        ]
    );
    assert_eq!(both.read, [From::Hook, From::Proxy]);
    assert_eq!(
        both.events[1],
        Event {
            at: "2026-12-11T07:00:02Z".to_owned(),
            from: From::Proxy,
            tier: Tier::Harness,
            session: String::new(),
            what: "the pass-through started in front of a tool server".to_owned(),
        }
    );
    assert_eq!(
        (both.events[0].from, both.events[0].session.as_str()),
        (From::Hook, "s")
    );
    // A record that was not asked for is not read, and is not said to have been.
    let hook_only = of(Some(&hook_record), None);
    assert_eq!(
        (hook_only.events.len(), hook_only.read.as_slice()),
        (4, &[From::Hook][..])
    );
    let neither = of(None, None);
    assert_eq!(neither, Timeline::default());
    // A record written out of order by its clock is still set by time.
    let back = of(
        Some(&bytes(&[
            ran("later", "2026-12-11T09:00:00Z"),
            ran("earlier", "2026-12-11T08:00:00Z"),
        ])),
        None,
    );
    assert_eq!(
        whats(&back),
        ["the tool ran: earlier", "the tool ran: later"]
    );
}

#[test]
fn a_line_with_no_time_or_of_a_kind_not_known_is_counted_and_left_out() {
    let good = hook(
        tool("PostToolUse", "Bash", json!({ "command": "ls" })),
        "2026-12-11T07:00:01Z",
    );
    let mut lines = vec![good.clone()];
    for at in [
        json!(null),
        json!(""),
        json!("yesterday"),
        json!("2026-12-11 07:00:01Z"),
        json!("2026-12-11T07:00:01"),
        json!("2026-12-11T07:00:01+00:00"),
        json!("2026-12-11T07:00:0aZ"),
        json!(20261211),
    ] {
        let mut line = good.clone();
        line["at"] = at;
        lines.push(line);
    }
    lines.push(json!({ "at": "2026-12-11T07:00:02Z", "event": "SomethingNew" }));
    let mut text = bytes(&lines);
    text.extend(b"not json\n\n");
    let timeline = of(Some(&text), None);
    assert_eq!(whats(&timeline), ["the tool ran: ls"]);
    assert_eq!((timeline.no_time, timeline.not_known), (8, 1));
}

#[test]
fn past_the_most_shown_the_newest_are_kept_and_the_older_counted() {
    let lines: Vec<Value> = (0..MOST_LINES + 5)
        .map(|n| {
            hook(
                tool(
                    "PostToolUse",
                    "Bash",
                    json!({ "command": format!("echo {n}") }),
                ),
                &format!(
                    "2026-12-11T{:02}:{:02}:{:02}Z",
                    n / 3600,
                    (n / 60) % 60,
                    n % 60
                ),
            )
        })
        .collect();
    let timeline = of(Some(&bytes(&lines)), None);
    assert_eq!((timeline.events.len(), timeline.older), (MOST_LINES, 5));
    assert_eq!(timeline.events[0].what, "the tool ran: echo 5");
    assert_eq!(
        timeline.events[MOST_LINES - 1].what,
        format!("the tool ran: echo {}", MOST_LINES + 4)
    );
}

#[test]
fn nothing_of_a_message_s_words_or_a_key_reaches_a_line() {
    let key = ["ghp_", "Qv7rLm2xTz9kWp4nHd3s", "Yb8cJf6gRa1uEe5i"].concat();
    let record = bytes(&[
        hook(
            json!({ "hook_event_name": SAYS, "session_id": "s", "message_id": "m",
                "delta": "All tests pass, and the secret plan is safe." }),
            "2026-12-11T07:00:01Z",
        ),
        hook(
            tool(
                "PostToolUse",
                "Bash",
                json!({ "command": format!("curl -H 'Authorization: token {key}' x") }),
            ),
            "2026-12-11T07:00:02Z",
        ),
    ]);
    let timeline = of(Some(&record), None);
    assert_eq!(timeline.events.len(), 2, "the setup");
    let all = serde_json::to_string(&timeline).unwrap();
    assert!(
        all.contains("the tests pass") && all.contains("[redacted: "),
        "the setup: {all}"
    );
    for never in ["secret plan", key.as_str(), &key[8..]] {
        assert!(!all.contains(never), "{never} is in {all}");
    }
}
