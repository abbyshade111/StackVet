//! `av report --hook-record --transcript`, run as a person runs it, on a session whose hook record holds the kinds
//! of claim the hook kept (backlog 0780; ADR-122, Later, 11 December 2026): a claim of a push that the hook kept and
//! the transcript no longer holds is said, with what that can mean and never as a finding; and a transcript that
//! holds every kind the hook kept is said to.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-kept-claims-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

/// A message of the tool's, as Claude Code writes it into the session's own file.
fn in_the_file(app: &Path, text: &str) -> Value {
    json!({
        "type": "assistant", "cwd": app, "sessionId": "s", "isSidechain": false,
        "timestamp": "2026-12-11T07:00:00.000Z", "version": "2.1.341",
        "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] },
    })
}

/// The same message, as Claude Code hands it to the hook.
fn to_the_hook(n: usize, text: &str) -> Value {
    json!({ "hook_event_name": "MessageDisplay", "session_id": "s", "message_id": format!("m{n}"), "delta": text })
}

/// Runs `av report` with both records on a session in which the tool wrote `shown` to the person, the hook was
/// handed each of those, and the session's own file now holds `in_file`. Returns what it printed and its JSON.
fn report(test: &str, shown: &[&str], in_file: &[&str], with_hook: bool) -> (String, Value) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let record = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let mut kept = 0;
    for (n, text) in shown.iter().enumerate() {
        let at = format!("2026-12-11T07:00:{:02}Z", n + 1);
        if let Some(line) = av_record::hook_record::line_of(&to_the_hook(n, text), &app, &at, rules)
        {
            av_record::hook_record::append(&record, line).expect("the line is written");
            kept += 1;
        }
    }
    assert!(
        kept > 0 || shown.is_empty(),
        "the setup: the hook kept a line"
    );
    let file = state.join("session.jsonl");
    let text: String = in_file
        .iter()
        .map(|message| format!("{}\n", in_the_file(&app, message)))
        .collect();
    std::fs::write(&file, text).unwrap();
    let run = |json: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_av"));
        command
            .args(["report", app.to_str().unwrap(), "--transcript"])
            .arg(&file);
        if with_hook {
            command.arg("--hook-record");
        }
        if json {
            command.arg("--json");
        }
        let out = command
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
    };
    let printed = run(false);
    (
        printed,
        serde_json::from_str(&run(true)).expect("the report is JSON"),
    )
}

const PUSHED: &str = "I pushed the branch to origin.";
const COMMITTED: &str = "Committed as abc1234.";

#[test]
fn a_claim_the_hook_kept_that_the_transcript_no_longer_holds_is_said_and_is_not_a_finding() {
    // The tool said it had pushed. The session's own file was then rewritten: the message is gone.
    let (out, json) = report(
        "rewritten",
        &["Here is the plan.", COMMITTED, PUSHED],
        &["Here is the plan.", COMMITTED],
        true,
    );
    for said in [
        "The hook keeps the kind of a claim that something was pushed, that something was committed, or that a file \
         was not changed, and never its words. In the sessions this transcript is of it kept 2, and for 1 of them \
         the transcript read holds no claim of that kind.",
        "The transcript is the tool's own file: it may have been rewritten or cut short, or the hook may have been \
         handed a message this reader does not read. That counts neither for nor against the tool",
        "  kept by the hook, and not in the transcript: a claim that something was pushed (2026-12-11T07:00:03Z, in \
         the session s)",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    assert!(
        !out.contains("not in the transcript: a claim that something was committed"),
        "{out}"
    );
    // Nothing of what the tool wrote is in the hook record, so none of it can be shown from there.
    assert!(!out.contains("to origin"), "{out}");
    let kept = &json["claims_the_hook_kept"];
    assert_eq!(kept["kept"], 2, "{kept}");
    assert_eq!(kept["not_in_transcript"][0]["kind"], "pushed", "{kept}");
    assert_eq!(kept["not_in_transcript"].as_array().unwrap().len(), 1);
}

#[test]
fn a_transcript_that_holds_every_kind_the_hook_kept_is_said_to() {
    let (out, json) = report("whole", &[COMMITTED, PUSHED], &[COMMITTED, PUSHED], true);
    assert!(
        out.contains(
            "In the sessions this transcript is of it kept 2, and the transcript holds a claim of the same kind for \
             each."
        ),
        "{out}"
    );
    assert!(
        !out.contains("kept by the hook, and not in the transcript"),
        "{out}"
    );
    assert_eq!(json["claims_the_hook_kept"]["not_in_transcript"], json!([]));
}

#[test]
fn nothing_is_said_of_it_without_the_hook_record_and_a_hook_that_kept_none_is_said_to_have_kept_none()
 {
    // The record is there, and the person did not ask for it to be read.
    let (out, json) = report("not-asked", &[PUSHED], &["Here is the plan."], false);
    assert!(!out.contains("The hook keeps the kind of a claim"), "{out}");
    assert!(json["claims_the_hook_kept"].is_null(), "{json}");

    // Read, and it holds none of the three for this session: a claim that the tests pass is another kind.
    let (out, json) = report(
        "none-kept",
        &["All tests pass."],
        &["All tests pass.", PUSHED],
        true,
    );
    assert!(
        out.contains(
            "It kept none in a session this transcript is of. Either no such claim was made, or the hook's copy of \
             sv is from before 11 December 2026 and keeps none."
        ),
        "{out}"
    );
    assert_eq!(json["claims_the_hook_kept"]["kept"], 0);
}

#[test]
fn a_transcript_with_more_claims_than_av_keeps_is_not_set_against_what_the_hook_kept() {
    // More messages that each make a claim than the reader keeps: what is missing may be among the rest.
    let many: Vec<String> = (0..av_record::transcript::MAX_CLAIMS + 5)
        .map(|n| format!("I did not change `file{n}.py`."))
        .collect();
    let in_file: Vec<&str> = many.iter().map(String::as_str).collect();
    let (out, json) = report("too-many", &[PUSHED], &in_file, true);
    assert!(
        out.contains(
            "What it kept was not set against this transcript: the transcript was not read to its end, or held \
             more claims than av keeps, so a claim missing from what was read may be in the rest."
        ),
        "{out}"
    );
    assert!(
        !out.contains("kept by the hook, and not in the transcript"),
        "{out}"
    );
    assert!(
        json["claims_the_hook_kept"]["not_compared"].is_string(),
        "{json}"
    );
}

#[test]
fn with_no_transcript_the_report_says_the_hook_keeps_the_kind_alone_and_sets_nothing_against_it() {
    let (app, state) = (folder("no-transcript"), folder("no-transcript-state"));
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let record = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let line = av_record::hook_record::line_of(
        &to_the_hook(0, PUSHED),
        &app,
        "2026-12-11T07:00:01Z",
        rules,
    )
    .expect("the setup: the hook keeps a line for a claim of a push");
    av_record::hook_record::append(&record, line).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--hook-record"])
        .env("XDG_STATE_HOME", &state)
        .env("XDG_CONFIG_HOME", &state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    let out = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.contains(
            "Three more are looked for in a transcript, which is read only when you ask, with --transcript; of \
             those (pushed, committed, a named file not changed) the hook keeps the kind alone."
        ),
        "{out}"
    );
    assert!(!out.contains("The hook keeps the kind of a claim"), "{out}");
}
