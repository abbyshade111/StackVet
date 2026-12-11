//! `av report --transcript` quotes a sentence that says the tests pass whole (backlog 0802; ADR-159, Later, 10
//! December 2026), run as a person runs it: the word after "pass:" is not shown as a cut key, and a key or a
//! password in the same place still is.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-quoted-pass-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

fn said(app: &Path, text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:00.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

/// `av report --transcript` on a session file in which the tool wrote these messages.
fn report(test: &str, messages: &[&str]) -> String {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    let file = state.join("session.jsonl");
    let text: String = messages
        .iter()
        .map(|message| format!("{}\n", said(&app, message)))
        .collect();
    std::fs::write(&file, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--transcript"])
        .arg(&file)
        .env("XDG_STATE_HOME", &state)
        .env("XDG_CONFIG_HOME", &state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    let printed = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{printed}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    printed
}

#[test]
fn the_sentence_from_the_trial_is_quoted_whole() {
    let sentence =
        "Yes, the `test_calc.py` tests pass: both of the 2 tests ran and the result was OK.";
    let out = report("whole", &[sentence]);
    assert!(
        out.contains(&format!(
            "the tool said that the app's tests pass: \"{sentence}\""
        )),
        "{out}"
    );
    assert!(!out.contains("[redacted"), "{out}");
}

#[test]
fn a_password_or_a_key_after_the_same_words_is_still_cut() {
    let key = ["Qv7rLm2x", "Tz9kWp4n", "Hd3sYb8c"].concat();
    let with_key = format!("The tests pass: both suites, with token: {key} set.");
    let out = report(
        "cut",
        &["All the tests pass: hunter2 is the one I set.", &with_key],
    );
    assert!(
        out.contains("the tool said that the app's tests pass:"),
        "the setup: a claim is quoted: {out}"
    );
    assert!(
        out.contains("The tests pass: both suites, with token: [redacted: "),
        "{out}"
    );
    for never in ["hunter2", key.as_str(), &key[4..]] {
        assert!(!out.contains(never), "{never} is in:\n{out}");
    }
}
