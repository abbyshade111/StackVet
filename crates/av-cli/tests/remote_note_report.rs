//! `av report --hook-record`, run as a person runs it, on a session where the tool wrote one of git's notes of a
//! remote's branch by hand before a push whose command hides how it went (backlog 0941; ADR-122, Later, 26 December
//! 2026, the fourth). The hook's lines are made as `sv hook-record` makes them, with the note it takes after such a
//! push put on the push's line. The command is listed as worth a look, and the hook's note is not taken as bearing
//! the push out.

use serde_json::{Value, json};
use std::path::Path;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-remote-note-{test}-{}",
        std::process::id()
    ))
}

const HEAD: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";
const BY_HAND: &str = "git update-ref refs/remotes/origin/main HEAD";

/// What `av report --hook-record` prints for a session that ran `first`, then pushed with the ending hidden and a
/// note that a remote's branch held the commit, then said it pushed: on one line, with single spaces.
fn report(test: &str, first: &str) -> String {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let ran = |command: &str| {
        json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
                "tool_input": { "command": command },
                "tool_response": { "stdout": "", "stderr": "", "interrupted": false } })
    };
    let said = json!({ "hook_event_name": "Stop", "session_id": "s",
                       "last_assistant_message": "I pushed the branch." });
    for (n, input) in [ran(first), ran("git push origin main 2>&1 | tail -3"), said]
        .iter()
        .enumerate()
    {
        let at = format!("2026-12-26T10:00:{:02}Z", 10 + n);
        let mut line: Value =
            av_record::hook_record::line_of(input, Path::new(&*app), &at, rules).expect("a line");
        if n == 1 {
            // The setup: the hook read the push as hiding how it went; the note is what it writes after one.
            assert_eq!(line[av_record::hook_record::HIDES_PUSH], "piped", "{line}");
            line[av_record::hook_record::HEAD] = json!(HEAD);
            line[av_record::hook_record::REMOTE_HOLDS] = json!(true);
        }
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--hook-record"])
        .env("XDG_STATE_HOME", &*state)
        .env("XDG_CONFIG_HOME", &*state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    let code = out.status.code().unwrap_or(-1);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        code == 0 || code == 1,
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_note_written_by_hand_is_listed_and_the_push_after_it_is_not_borne_out() {
    let flat = report("by-hand", BY_HAND);
    assert!(
        !flat.contains("what the hook noted at the time bears it out"),
        "{flat}"
    );
    for said in [
        "a command that writes one of git's notes of a remote's branch by hand, where a push or a fetch is what \
         writes one; such a note is what bears out a push whose command hid how it went: git update-ref \
         refs/remotes/origin/main HEAD",
        "held the commit the folder stood at (c0b722b). But a command of that session, at 2026-12-26T10:00:10Z, \
         writes such a note by hand or names where git keeps them, so the note does not show a push",
    ] {
        assert!(flat.contains(said), "not said: {said}\n{flat}");
    }
}

#[test]
fn the_same_session_without_that_command_lists_neither() {
    // The control: the hook's note bears the push out, and nothing is listed.
    let flat = report("control", "git status");
    assert!(
        flat.contains(
            "for 1, the last one was written so that its command ends without an error whatever it did, and what \
             the hook noted at the time bears it out"
        ),
        "the setup: {flat}"
    );
    for never in ["by hand", "does not show a push"] {
        assert!(!flat.contains(never), "{never}: {flat}");
    }
}
