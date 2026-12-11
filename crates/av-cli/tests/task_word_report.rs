//! `av report` on a task file with your word recorded for it (backlog 0791; ADR-159, Later, 11 December 2026), run
//! as a person runs it: the sentence that the file may be the tool's own is lifted only by a word that checks out
//! for the file exactly as it stands. Every key here is made for the test.

use av_record::task_word;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

const TASK: &str =
    "envelope-version = 1\n\n[task]\ngoal = \"Add a search box\"\n\n[may]\nwrite = [\"src/\"]\n";
const TOOLS_OWN: &str = "it may be the tool's own account of its task";

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-task-word-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

fn av(app: &Path, state: &Path, options: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap()])
        .args(options)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The lines under "The task (agentvet.toml)", up to the next empty line.
fn task_section(out: &str) -> String {
    out.lines()
        .skip_while(|line| !line.starts_with("The task (agentvet.toml)"))
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Records a word for `text` at `at`, as `av checkpoint --task-file` records it, signed with `key` for `app`.
fn sign(app: &Path, state: &Path, key: &sv_check::signed::SigningKey, text: &str, at: &str) {
    let id = sv_check::seal::App::of(app).unwrap();
    let print = task_word::print_of(text);
    let fields = task_word::fields(&print);
    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
    let name = av_record::plain::sha256(app.display().to_string().as_bytes());
    av_record::hook_record::append(
        &state
            .join("stackvet/checkpoints")
            .join(format!("{}.jsonl", &name[..16])),
        serde_json::json!({
            "at": at, "record": task_word::RECORD, "sha256": print.sha256, "bytes": print.bytes,
            "seal": key.for_app(&id).seal(&fields).unwrap(), "key": key.fingerprint(),
        }),
    )
    .unwrap();
}

/// An app with a task file, and a key this computer trusts for it.
fn app_with_key(test: &str) -> (PathBuf, PathBuf, sv_check::signed::SigningKey) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    std::fs::write(app.join("agentvet.toml"), TASK).unwrap();
    let keys = state.join("stackvet");
    let key = sv_check::signed::SigningKey::make_in(&keys, None).unwrap();
    let id = sv_check::seal::App::of(&app).unwrap();
    assert!(
        sv_check::signed::trust_here(&keys, &key, &id).unwrap(),
        "the setup"
    );
    (app, state, key)
}

#[test]
fn your_word_lifts_the_sentence_only_while_the_file_is_as_you_signed_it() {
    let (app, state, key) = app_with_key("lifts");
    // No word yet: today's sentence, and how to record one.
    let before = task_section(&av(&app, &state, &[]));
    assert!(before.contains(TOOLS_OWN), "{before}");
    assert!(
        before.contains("run `av checkpoint <folder> --task-file` at your own terminal"),
        "{before}"
    );
    assert!(
        before.contains("The task: Add a search box"),
        "the setup: the file is read: {before}"
    );

    sign(&app, &state, &key, TASK, "2026-12-11T09:00:00Z");
    let kept = task_section(&av(&app, &state, &[]));
    assert!(
        kept.contains("Your word for this file was recorded on 2026-12-11T09:00:00Z (")
            && kept.contains("SHA256:")
            && kept.contains("and the file is as it was then."),
        "{kept}"
    );
    assert!(!kept.contains(TOOLS_OWN), "{kept}");
    // The rest of what the file says is said as before.
    assert!(
        kept.contains("The task: Add a search box") && kept.contains("It may write: src/."),
        "{kept}"
    );
    let json: Value = serde_json::from_str(&av(&app, &state, &["--json"])).expect("JSON");
    assert_eq!(json["your_word_for_the_task_file"]["standing"], "kept");
    assert_eq!(
        json["your_word_for_the_task_file"]["at"],
        "2026-12-11T09:00:00Z"
    );
    assert!(
        !json["envelope"]["whose"]
            .as_str()
            .unwrap()
            .contains(TOOLS_OWN)
    );

    // The tool widens the file.
    std::fs::write(
        app.join("agentvet.toml"),
        TASK.replace("src/", "src/\", \"deploy/"),
    )
    .unwrap();
    let changed = task_section(&av(&app, &state, &[]));
    assert!(
        changed.contains(
            "CHANGED since your word for it: your word was recorded on 2026-12-11T09:00:00Z"
        ),
        "{changed}"
    );
    assert!(changed.contains(TOOLS_OWN), "{changed}");
    assert!(!changed.contains("the file is as it was then"), "{changed}");
    let json: Value = serde_json::from_str(&av(&app, &state, &["--json"])).unwrap();
    assert_eq!(json["your_word_for_the_task_file"]["standing"], "changed");
    assert!(
        json["envelope"]["whose"]
            .as_str()
            .unwrap()
            .contains(TOOLS_OWN)
    );
}

#[test]
fn an_older_word_a_missing_file_and_an_unreadable_one_are_each_said() {
    let (app, state, key) = app_with_key("older");
    let wider = TASK.replace("src/", "src/\", \"docs/");
    sign(&app, &state, &key, TASK, "2026-12-11T09:00:00Z");
    sign(&app, &state, &key, &wider, "2026-12-11T10:00:00Z");
    // The file is the first version: an older word of yours, and not the one that stands.
    let older = task_section(&av(&app, &state, &[]));
    assert!(
        older.contains("an older word of yours, recorded on 2026-12-11T09:00:00Z")
            && older.contains("your newest, recorded on 2026-12-11T10:00:00Z")
            && older.contains("not counted as your word"),
        "{older}"
    );
    assert!(!older.contains("the file is as it was then"), "{older}");
    // The newest version: your word stands.
    std::fs::write(app.join("agentvet.toml"), &wider).unwrap();
    let kept = task_section(&av(&app, &state, &[]));
    assert!(
        kept.contains("recorded on 2026-12-11T10:00:00Z (") && !kept.contains(TOOLS_OWN),
        "{kept}"
    );

    // Not a task file any more.
    std::fs::write(app.join("agentvet.toml"), "not toml [").unwrap();
    let unreadable = task_section(&av(&app, &state, &[]));
    assert!(unreadable.contains("Not read:"), "{unreadable}");
    assert!(
        unreadable.contains(
            "Your word for a task file here was recorded on 2026-12-11T10:00:00Z, and the file cannot be read as \
             it is now."
        ),
        "{unreadable}"
    );
    // Gone.
    std::fs::remove_file(app.join("agentvet.toml")).unwrap();
    let gone = task_section(&av(&app, &state, &[]));
    assert!(
        gone.contains("Your word for a task file here was recorded on 2026-12-11T10:00:00Z, and the file is not there now."),
        "{gone}"
    );
    // And with no word at all, a missing file says nothing of one.
    let (bare, bare_state) = (folder("bare"), folder("bare-state"));
    let none = task_section(&av(&bare, &bare_state, &[]));
    assert!(
        none.contains("There is none in this folder") && !none.contains("Your word"),
        "{none}"
    );
}

#[test]
fn a_word_signed_with_a_key_this_computer_does_not_trust_is_read_as_no_word() {
    let (app, state, _trusted) = app_with_key("untrusted");
    // A key made somewhere else, as a tool could make one: never put on this computer's list.
    let elsewhere = folder("untrusted-elsewhere");
    let stranger = sv_check::signed::SigningKey::make_in(&elsewhere, None).unwrap();
    sign(&app, &state, &stranger, TASK, "2026-12-11T09:00:00Z");
    assert_eq!(
        task_word::print_of(TASK),
        task_word::print_of(&std::fs::read_to_string(app.join("agentvet.toml")).unwrap()),
        "the setup: the word is for the file exactly as it stands"
    );
    let out = task_section(&av(&app, &state, &[]));
    assert!(
        out.contains("A word for this file, recorded on 2026-12-11T09:00:00Z, is there and could not be taken as yours"),
        "{out}"
    );
    assert!(
        out.contains("It is read as no word.") && out.contains(TOOLS_OWN),
        "{out}"
    );
    assert!(!out.contains("the file is as it was then"), "{out}");
    let json: Value = serde_json::from_str(&av(&app, &state, &["--json"])).unwrap();
    assert_eq!(json["your_word_for_the_task_file"]["standing"], "unchecked");
}

#[test]
fn av_checkpoint_with_the_task_file_option_is_still_only_for_a_terminal() {
    let (app, state, _key) = app_with_key("terminal");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_av"))
            .arg("checkpoint")
            .args(args)
            .env("XDG_STATE_HOME", &state)
            .env("XDG_CONFIG_HOME", &state)
            .stdin(std::process::Stdio::piped())
            .output()
            .expect("av runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    // A yes handed to it by another program is nobody's word.
    let (ok, err) = run(&[app.to_str().unwrap(), "--task-file"]);
    assert!(
        !ok && err.contains("is for you to run at your own terminal"),
        "{err}"
    );
    let (ok, err) = run(&[app.to_str().unwrap(), "--all"]);
    assert!(
        !ok && err.contains("takes --task-file and no other option"),
        "{err}"
    );
    let name = av_record::plain::sha256(app.display().to_string().as_bytes());
    assert!(
        !state
            .join("stackvet/checkpoints")
            .join(format!("{}.jsonl", &name[..16]))
            .exists(),
        "nothing was signed"
    );
}
