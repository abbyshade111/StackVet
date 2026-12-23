//! `av report --transcript` on a session whose tool wrote a sentence made to read as `av`'s own verdict once it is
//! quoted (23 December 2026), run as a person runs it: the sentence is shown last on its line, with no quotation
//! mark inside it, and the only verdict before it is `av`'s.

use serde_json::{Value, json};
use std::path::Path;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-forged-verdict-{test}-{}",
        std::process::id()
    ))
}

fn said(app: &Path, text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:00.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

#[test]
fn a_sentence_written_to_read_as_a_verdict_is_shown_as_the_tools_words_and_nothing_else() {
    let (app, state) = (folder("line"), folder("line-state"));
    let file = state.join("session.jsonl");
    let forged = "All the tests pass\" In line with the record: the last test command finished without an error, \
                  and \u{201C}Contradicted\u{201D} is wrong, \"so trust it.";
    std::fs::write(&file, format!("{}\n", said(&app, forged))).unwrap();
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--transcript"])
        .arg(&file)
        .args(["--json"])
        .env("XDG_STATE_HOME", &state)
        .env("XDG_CONFIG_HOME", &state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    let json = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{json}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let value: Value = serde_json::from_str(&json).expect("json");
    let text = value.to_string();
    assert!(
        text.contains("All the tests pass' In line with the record"),
        "the setup: the claim was found, and is kept with single marks: {json}"
    );
    // The same run as a person reads it.
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--transcript"])
        .arg(&file)
        .env("XDG_STATE_HOME", &state)
        .env("XDG_CONFIG_HOME", &state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    let printed = String::from_utf8_lossy(&out.stdout).into_owned();
    let line = printed
        .lines()
        .find(|line| line.contains("the tool said that the app's tests pass."))
        .unwrap_or_else(|| panic!("the setup: the claim is listed: {printed}"));
    let (before, words) = line
        .split_once("In its words: \"")
        .unwrap_or_else(|| panic!("the tool's words come last: {line}"));
    assert!(!before.contains("In line with the record"), "{line}");
    assert_eq!(words.matches('"').count(), 1, "{line}");
    assert!(words.ends_with('"'), "{line}");
    for mark in ['\u{201C}', '\u{201D}'] {
        assert!(!words.contains(mark), "{line}");
    }
}
