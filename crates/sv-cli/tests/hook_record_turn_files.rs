//! The hook's two looks at the app's files, through the command the hook runs (backlog 0907; ADR-122, Later, 25
//! December 2026): `sv hook-record` before a turn's first command, after it, and at the turn's end, with a file
//! changed in between as `sed -i` would change it. The record's last line names the file; the note kept between
//! the looks is in a folder of its own beside the records', outside the app's folder, and is gone at the turn's end.
//!
//! It runs on every system. Until 25 December 2026 it was for Unix alone, for no reason the test had: nothing in it
//! is Unix's, and the hook tests beside it that set their folders the same way already ran on Windows. So on Windows
//! the looks were tested and the command that takes them was not.

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sv_frameworks::paths::Canonical;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    // With what git said, so a setup that fails on one system says why there.
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn a_file_changed_by_a_command_is_named_on_the_turns_end_line() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return;
    }
    let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-hook-turn-files-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&scratch).ok();
    let app = scratch.join("app");
    std::fs::create_dir_all(&app).unwrap();
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "one\n").unwrap();
    std::fs::write(app.join("other.py"), "other\n").unwrap();
    git(&app, &["add", "."]);
    git(&app, &["commit", "-qm", "one"]);
    let app = app.canonical().unwrap();
    let home = scratch.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let records: PathBuf = home.join("state").join("stackvet").join("hook-records");
    let notes: PathBuf = home.join("state").join("stackvet").join("hook-turns");

    let hook = |input: &str| {
        let mut child = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(["hook-record", "--app"])
            .arg(&app)
            .current_dir(&app)
            .env("HOME", &home)
            .env("XDG_STATE_HOME", home.join("state"))
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("sv runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let call = r#""session_id":"s","tool_name":"Bash","tool_input":{"command":"sed -i s/one/two/ app.py"}"#;
    let in_the_app = names_in(&app);

    hook(&format!(r#"{{"hook_event_name":"PreToolUse",{call}}}"#));
    // The setup: the first look left its note in a folder of its own beside the records', and nowhere in the
    // app's folder. The records' folder holds the record and nothing else, as every reader of it expects.
    let noted = names_in(&notes);
    assert_eq!(noted.len(), 1, "the setup: {noted:?}");
    assert!(noted[0].ends_with(".turn"), "{noted:?}");
    assert_eq!(names_in(&records).len(), 1, "{:?}", names_in(&records));
    let note = std::fs::read_to_string(notes.join(&noted[0])).unwrap();
    assert!(!note.contains("app.py") && !note.contains("one"), "{note}");

    // What the command does, with no editor of the tool's.
    std::fs::write(app.join("app.py"), "two\n").unwrap();
    hook(&format!(r#"{{"hook_event_name":"PostToolUse",{call}}}"#));
    hook(
        r#"{"hook_event_name":"Stop","session_id":"s","last_assistant_message":"I did not change app.py."}"#,
    );

    let record: Vec<String> = names_in(&records);
    assert_eq!(record.len(), 1, "{record:?}");
    assert_eq!(
        names_in(&notes),
        Vec::<String>::new(),
        "the note is gone at the turn's end"
    );
    let lines: Vec<Value> = std::fs::read_to_string(records.join(&record[0]))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).expect("a line of the record is JSON"))
        .collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0]["event"], "Before");
    assert_eq!(lines[0]["compares"], true);
    assert_eq!(lines[1].get("compares"), None);
    assert_eq!(lines[2]["event"], "Stop");
    assert_eq!(
        lines[2]["compared"]["changed"],
        serde_json::json!(["app.py"])
    );
    assert_eq!(lines[2]["compared"]["files"], 2);
    // The line is part of the chain, as every line is.
    assert!(lines[2]["chain"].is_string());
    assert_eq!(
        names_in(&app),
        in_the_app,
        "the hook wrote into the app's folder"
    );

    // A turn that runs nothing says nothing of the files.
    hook(r#"{"hook_event_name":"Stop","session_id":"s","last_assistant_message":"Done."}"#);
    let last: Value = serde_json::from_str(
        std::fs::read_to_string(records.join(&record[0]))
            .unwrap()
            .lines()
            .last()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(last.get("compared"), None);
}
