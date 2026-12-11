//! `av report --hook-record`, run as a person runs it, in a folder whose task file says which actions the tool must
//! ask about first (backlog 0779; ADR-159, Later, 11 December 2026): a push or a delete with no asking on record
//! before it is listed, one with an asking is counted, what the task file does not name is left alone, and the
//! report says every time that no asking on record is not the tool going ahead against the person's word.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-ask-first-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

fn av(args: &[&str], state: &Path) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Writes the hook record of `app` under `state`, one line for each hook input, as `sv hook-record` makes them.
fn record(state: &Path, app: &Path, inputs: &[serde_json::Value]) {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T06:00:{:02}Z", n + 1);
        let line = av_record::hook_record::line_of(input, app, &at, rules).expect("a line");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

fn handed(event: &str, command: &str) -> serde_json::Value {
    serde_json::json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": command } })
}

fn task_file(app: &Path, ask_first: &str) {
    std::fs::write(
        app.join("agentvet.toml"),
        format!("envelope-version = 1\n{ask_first}[task]\ngoal = \"Add a sign-out link.\"\n"),
    )
    .unwrap();
}

/// A session that pushed twice, once after an asking and once with none, deleted a folder with no asking, and
/// installed a package with no asking.
fn a_session(state: &Path, app: &Path) {
    record(
        state,
        app,
        &[
            handed("PermissionRequest", "git push origin main"),
            handed("PostToolUse", "git push origin main"),
            handed("PostToolUse", "ls"),
            handed("PostToolUse", "git push origin fix"),
            handed("PostToolUse", "rm -r build"),
            handed("PostToolUse", "pip install flask"),
        ],
    );
}

const NOT_AGAINST_YOUR_WORD: &str =
    "So a line here says no asking is on record, never that the tool went ahead against your word.";

#[test]
fn a_push_and_a_delete_with_no_asking_before_them_are_listed_and_the_asked_one_is_counted() {
    let (app, state) = (folder("listed"), folder("listed-state"));
    task_file(&app, "ask-first = [\"delete\", \"push\", \"send\"]\n");
    a_session(&state, &app);
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    for said in [
        "Ask-first: the hook record shows 3 commands that are an action it names, read from the command's own \
         text. The record holds an asking for the same call before 1 of them.",
        "  outside what the task file allows: git push origin fix was run: a push, which ask-first names, and the \
         record holds no asking for that call before it (the hook record, 2026-12-11T06:00:04Z; from the hook \
         record)",
        "  outside what the task file allows: rm -r build was run: a delete, which ask-first names, and the \
         record holds no asking for that call before it (the hook record, 2026-12-11T06:00:05Z; from the hook \
         record)",
        "Claude Code asks, not the tool.",
        NOT_AGAINST_YOUR_WORD,
        "for send: no command names such an action, so nothing read here can be held to it.",
        "A delete, a push, or an install reached another way",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    for not_said in [
        // Asked about, so counted and not listed; and an install, which this task file does not name.
        "git push origin main was run",
        "pip install flask was run",
        "no record read here shows what it asked",
        "holds no asking at all",
    ] {
        assert!(!out.contains(not_said), "{not_said:?} in:\n{out}");
    }

    let (code, json, err) = av(
        &["report", app.to_str().unwrap(), "--hook-record", "--json"],
        &state,
    );
    assert_eq!(code, 0, "{err}");
    let report: serde_json::Value = serde_json::from_str(&json).expect("the report is JSON");
    let text = report.to_string();
    assert!(
        text.contains(r#""asked_first":{"asked":1,"named":3}"#)
            || text.contains(r#""asked_first":{"named":3,"asked":1}"#),
        "{text}"
    );
}

#[test]
fn without_the_hook_record_or_without_ask_first_nothing_is_held_and_the_report_says_which() {
    let (app, state) = (folder("not-held"), folder("not-held-state"));
    task_file(&app, "ask-first = [\"delete\", \"push\"]\n");
    a_session(&state, &app);
    // The record is there, and the person did not ask for it to be read.
    let (code, out, err) = av(&["report", app.to_str().unwrap()], &state);
    // No record was read at all, which is av's own exit status for that.
    assert_eq!(code, 2, "{out}{err}");
    assert!(
        out.contains("only the hook record shows what you were asked, and none was read here"),
        "{out}"
    );
    assert!(!out.contains("Ask-first:"), "{out}");
    assert!(!out.contains("was run:"), "{out}");
    assert!(!out.contains(NOT_AGAINST_YOUR_WORD), "{out}");

    // Read, and the task file names no action: a question, and nothing listed.
    task_file(&app, "");
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("ask-first is left out"), "{out}");
    assert!(!out.contains("Ask-first:"), "{out}");
    assert!(!out.contains("was run:"), "{out}");
}

#[test]
fn a_session_that_asked_about_everything_it_names_lists_nothing_and_says_so_in_one_line() {
    let (app, state) = (folder("asked"), folder("asked-state"));
    task_file(&app, "ask-first = [\"push\"]\n");
    record(
        &state,
        &app,
        &[
            handed("PermissionRequest", "git push"),
            handed("PostToolUse", "git push"),
        ],
    );
    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            "Ask-first: the hook record shows 1 command that is an action it names, read from the command's own \
             text. The record holds an asking for the same call before it."
        ),
        "{out}"
    );
    assert!(!out.contains("was run:"), "{out}");
    assert!(out.contains(NOT_AGAINST_YOUR_WORD), "{out}");
}
