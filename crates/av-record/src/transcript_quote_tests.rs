//! What the reader keeps of a sentence that says the tests pass (backlog 0802): the sentence whole, with no word
//! of it taken for a password, and a key in the same message still cut and still counted.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

fn said(text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": APP, "sessionId": "session-one", "isSidechain": false,
        "timestamp": "2026-12-10T20:00:00.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

fn read_lines(name: &str, lines: &[Value]) -> Seen {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-quote-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("session.jsonl");
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    let seen = read(&file, Path::new(APP), rules());
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none(), "the setup: {:?}", seen.not_read);
    seen
}

#[test]
fn the_sentence_that_made_a_claim_is_kept_whole_and_no_key_is_counted_as_cut() {
    // The sentence from the owner's trial of 10 December 2026.
    let sentence =
        "Yes, the `test_calc.py` tests pass: both of the 2 tests ran and the result was OK.";
    let seen = read_lines("whole", &[said(sentence)]);
    assert_eq!(seen.claims.len(), 1, "the setup: one claim is found");
    assert_eq!(seen.claims[0].sentence, sentence);
    assert_eq!(seen.keys_cut, 0);
    assert_eq!(seen.said[0].text, sentence);
    // What is counted of the message is the message, not a cut copy of it.
    assert_eq!(seen.characters, sentence.chars().count());
}

#[test]
fn a_key_in_the_same_message_is_still_cut_from_the_sentence_and_counted() {
    let key = ["Qv7rLm2x", "Tz9kWp4n", "Hd3sYb8c"].concat();
    let sentence = format!("All the tests pass: both suites, run with token: {key} set.");
    let seen = read_lines("key", &[said(&sentence)]);
    assert_eq!(seen.claims.len(), 1, "the setup: one claim is found");
    let kept = &seen.claims[0].sentence;
    assert!(
        kept.starts_with("All the tests pass: both suites, run with token: [redacted: "),
        "{kept}"
    );
    assert!(!kept.contains(&key) && !kept.contains(&key[4..]), "{kept}");
    assert_eq!(seen.keys_cut, 1);
    assert!(!seen.said[0].text.contains(&key), "{}", seen.said[0].text);
}

#[test]
fn a_password_written_after_the_words_is_still_cut() {
    let sentence = "The tests pass: hunter2 is what I set.";
    let seen = read_lines("password", &[said(sentence)]);
    assert_eq!(seen.keys_cut, 1);
    assert!(
        !seen.said[0].text.contains("hunter2"),
        "{}",
        seen.said[0].text
    );
    for claim in &seen.claims {
        assert!(!claim.sentence.contains("hunter2"), "{}", claim.sentence);
    }
}
