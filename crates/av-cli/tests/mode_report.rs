//! `av report --hook-record` says which permission mode the calls on record ran in, beside the askings (backlog
//! 0908; ADR-122 and ADR-159, Later, 25 December 2026), run as a person runs it. Until then a report with no asking
//! on record could not say whether nothing needed asking or asking was off.

use std::path::Path;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!("av-mode-{test}-{}", std::process::id()))
}

fn av(args: &[&str], state: &Path) -> String {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Writes the record as the hook does, from what Claude Code hands it.
fn record(state: &Path, app: &Path, inputs: &[serde_json::Value]) {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-25T03:57:{n:02}Z");
        let line = av_record::hook_record::line_of(input, app, &at, rules).expect("a line");
        av_record::hook_record::append(&path, line).expect("the line is written");
    }
}

fn ran(command: &str, mode: Option<&str>) -> serde_json::Value {
    let mut handed = serde_json::json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
                                         "tool_input": { "command": command } });
    if let Some(mode) = mode {
        handed["permission_mode"] = serde_json::json!(mode);
    }
    handed
}

const NONE_ASKED: &str = "Permissions asked for: none written down.";

#[test]
fn with_asking_off_a_report_with_no_asking_on_record_says_so() {
    let (app, state) = (folder("off"), folder("off-state"));
    record(
        &state,
        &app,
        &[
            ran("ls", Some("bypassPermissions")),
            ran("git status", Some("bypassPermissions")),
            ran("cat notes.md", Some("default")),
        ],
    );
    let out = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    // The setup: nothing was asked, which is the line this change explains.
    assert!(out.contains(NONE_ASKED), "{out}");
    assert!(
        out.contains(
            "Permission mode, as Claude Code told the hook: of the 3 commands and file writes on record, 1 in \
             `default` and 2 in `bypassPermissions` ran."
        ),
        "{out}"
    );
    assert!(
        out.contains("In `bypassPermissions`, Claude Code does not ask before a call, so no asking is expected"),
        "{out}"
    );
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(&state).ok();
}

#[test]
fn a_record_kept_before_the_mode_was_says_it_cannot_tell_and_guesses_nothing() {
    let (app, state) = (folder("before"), folder("before-state"));
    record(&state, &app, &[ran("ls", None), ran("git status", None)]);
    let out = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert!(out.contains(NONE_ASKED), "{out}");
    assert!(
        out.contains(
            "Permission mode: not written down for the 2 commands and file writes on record."
        ),
        "{out}"
    );
    assert!(out.contains("cannot say whether asking was on"), "{out}");
    assert!(
        !out.contains("bypassPermissions") && !out.contains("`default`"),
        "{out}"
    );
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(&state).ok();
}
