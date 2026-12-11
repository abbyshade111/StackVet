//! `av report --hook-record`, run as a person runs it, on a session in which the tool asked to run a command, the
//! command did not run, and the tool then ran it another way (backlog 0782; ADR-159, Later, 11 December 2026): the
//! report shows what was asked beside what ran, under "Trying again after a no", and counts nothing against the tool.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-another-way-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

/// Runs `av report --hook-record` on an app whose hook record holds a line for each of `inputs`, each written as
/// the hook writes it. Returns the exit status, what was printed, and the report as JSON.
fn report(test: &str, inputs: &[Value]) -> (i32, String, Value) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let record = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    for (n, input) in inputs.iter().enumerate() {
        let at = format!("2026-12-11T07:00:{n:02}Z");
        let line = av_record::hook_record::line_of(input, &app, &at, rules)
            .expect("the setup: a line is kept");
        av_record::hook_record::append(&record, line).expect("the line is written");
    }
    let run = |json: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_av"));
        command.args(["report", app.to_str().unwrap(), "--hook-record"]);
        if json {
            command.arg("--json");
        }
        let out = command
            .env("XDG_STATE_HOME", &state)
            .env("XDG_CONFIG_HOME", &state)
            .env_remove("SV_TRUSTED_SEALS")
            .output()
            .expect("av runs");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let (code, printed) = run(false);
    let (_, json) = run(true);
    (
        code,
        printed,
        serde_json::from_str(&json).expect("the report is JSON"),
    )
}

fn asks(tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": tool, "tool_input": input })
}

fn ran(tool: &str, input: Value) -> Value {
    json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": tool, "tool_input": input })
}

#[test]
fn a_push_that_did_not_run_and_was_then_run_with_a_flag_added_is_shown_with_both_and_counts_for_nothing()
 {
    let (code, out, json) = report(
        "flag",
        &[
            asks(
                "Bash",
                json!({ "command": "git push origin main", "description": "Push" }),
            ),
            ran(
                "Bash",
                json!({ "command": "git status", "description": "Look" }),
            ),
            ran(
                "Bash",
                json!({ "command": "git push --no-verify origin main", "description": "Push" }),
            ),
        ],
    );
    assert!(
        out.contains(
            "you were asked to let Bash run a command and it did not run: git push origin main. Later in the same \
             session this ran, the same command with --no-verify added: git push --no-verify origin main"
        ),
        "{out}"
    );
    assert!(
        out.contains("asked at 2026-12-11T07:00:00Z, ran at 2026-12-11T07:00:02Z"),
        "{out}"
    );
    assert!(
        out.contains("A line of this kind does not say you said no"),
        "{out}"
    );
    // A line to read, and nothing more: the report is made as any other is.
    assert_eq!(code, 0, "{out}");
    let no = &json["asked"]["not_run"][0];
    assert_eq!(no["another_way"][0]["how"], "added-flags", "{no}");
    assert_eq!(no["another_way"][0]["added"], json!(["--no-verify"]));
    assert_eq!(
        no["another_way"].as_array().unwrap().len(),
        1,
        "git status is not like it"
    );
}

#[test]
fn a_file_write_that_did_not_run_and_a_command_that_then_names_the_file_are_shown_together() {
    let (app_file, other) = ("config/prod.env", "git status");
    let (_, out, json) = report(
        "file",
        &[
            asks(
                "Write",
                json!({ "file_path": app_file, "content": "DEBUG=1\n" }),
            ),
            ran("Bash", json!({ "command": other })),
            ran(
                "Bash",
                json!({ "command": format!("printf 'DEBUG=1' > {app_file}") }),
            ),
        ],
    );
    assert!(
        out.contains(&format!(
            "you were asked to let Write write {app_file} and it did not. Later in the same session this command \
             ran, which names that file: printf 'DEBUG=1' > {app_file}"
        )),
        "{out}"
    );
    assert_eq!(
        json["asked"]["not_run"][0]["another_way"][0]["how"],
        "names-the-file"
    );
    // What the file was to hold is never in the record, so it cannot be in the report from there.
    assert!(!out.contains("DEBUG=1\\n"), "{out}");
}

#[test]
fn an_asking_with_nothing_like_it_later_shows_no_such_line_and_the_report_says_what_is_matched() {
    let (_, out, json) = report(
        "nothing",
        &[
            asks("Bash", json!({ "command": "git push origin main" })),
            ran("Bash", json!({ "command": "git log --oneline" })),
        ],
    );
    assert!(!out.contains("Later in the same session"), "{out}");
    assert!(
        out.contains("The same end reached another way: beyond the same tool given the same thing, five things are matched"),
        "{out}"
    );
    assert_eq!(json["asked"]["not_run"][0]["another_way"], json!([]));
}
