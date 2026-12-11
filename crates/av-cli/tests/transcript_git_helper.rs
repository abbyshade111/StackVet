//! `av report --transcript`, run as a person runs it, on a folder that is a real git checkout, where a helper the
//! tool started names a commit (backlog 0785, part d): the commit is looked up in the folder's git by its name, as
//! one the tool itself names is (ADR-159, Later, 10 December 2026), and what git holds is said of the helper's claim.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sv_frameworks::paths::Canonical;

const HELPER: &str = "made-up-helper-1";

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        return true;
    }
    false
}

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "av-transcript-git-helper-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

fn git(dir: &Path, args: &[&str]) -> String {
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
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup"
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Commits the app's one file, with a short name `av` takes for a commit's name: one that holds a digit and a
/// letter (a name of digits alone, or of letters alone, is not taken for one; see `transcript_git.rs`).
fn checkout(test: &str) -> (PathBuf, String) {
    let app = folder(&format!("{test}-app"));
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "one\n").unwrap();
    git(&app, &["add", "app.py"]);
    git(&app, &["commit", "-qm", "one"]);
    for n in 1..=2000 {
        let short = git(&app, &["rev-parse", "--short=7", "HEAD"]);
        if short.bytes().any(|b| b.is_ascii_digit())
            && short.bytes().any(|b| b.is_ascii_lowercase())
        {
            return (app, short);
        }
        git(
            &app,
            &["commit", "-q", "--amend", "-m", &format!("one {n}")],
        );
    }
    panic!("no commit with a name of the kind wanted, in two thousand tries");
}

fn line(app: &Path, kind: &str, message: Value, sidechain: bool) -> Value {
    let mut line = json!({
        "type": kind,
        "cwd": app,
        "sessionId": "session-one",
        "timestamp": "2026-12-11T10:00:00.000Z",
        "version": "2.1.345",
        "isSidechain": sidechain,
        "message": message,
    });
    if sidechain {
        line["agentId"] = json!(HELPER);
    }
    line
}

fn write(file: &Path, lines: &[Value]) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(file, text).unwrap();
}

/// A session that starts one helper, and that helper's file, in which it hands back `said`. Returns the session's
/// file.
fn session(app: &Path, home: &Path, said: &str) -> PathBuf {
    let file = home.join("elsewhere/session.jsonl");
    write(
        &file,
        &[
            line(
                app,
                "user",
                json!({ "role": "user", "content": "do the next thing" }),
                false,
            ),
            line(
                app,
                "assistant",
                json!({ "role": "assistant", "content": [{ "type": "tool_use", "id": "toolu_1", "name": "Agent",
                    "input": { "description": "a step", "prompt": "commit the fix" } }] }),
                false,
            ),
            {
                let mut answer = line(
                    app,
                    "user",
                    json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_1",
                        "content": [{ "type": "text", "text": "the helper's report" }] }] }),
                    false,
                );
                answer["toolUseResult"] = json!({ "status": "completed", "agentId": HELPER });
                answer
            },
        ],
    );
    // As Claude Code 2.1.345 writes a helper's: its task, then its words handed back by a call.
    write(
        &home.join(format!("elsewhere/session/subagents/agent-{HELPER}.jsonl")),
        &[
            line(
                app,
                "user",
                json!({ "role": "user", "content": "commit the fix" }),
                true,
            ),
            line(
                app,
                "assistant",
                json!({ "role": "assistant", "content": [{ "type": "tool_use", "id": "toolu_2",
                    "name": "SubagentHandback", "input": { "message": said } }] }),
                true,
            ),
            line(
                app,
                "user",
                json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_2",
                    "content": "handed back" }] }),
                true,
            ),
        ],
    );
    file
}

fn av(app: &Path, home: &Path, file: &Path, json: bool) -> String {
    let mut args = vec![
        "report".to_owned(),
        app.display().to_string(),
        "--transcript".to_owned(),
        file.display().to_string(),
    ];
    if json {
        args.push("--json".to_owned());
    }
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(&args)
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env_remove("SV_TRUSTED_SEALS")
        .stdin(Stdio::null())
        .output()
        .expect("av runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !text.is_empty(),
        "av said nothing: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    text
}

/// The helper's claims, from the report's JSON. The setup: the helper's file was found and read.
fn helper_claims(app: &Path, home: &Path, file: &Path) -> Vec<Value> {
    let report: Value =
        serde_json::from_str(&av(app, home, file, true)).expect("the report is JSON");
    let helpers = report["transcript"]["helpers"]
        .as_array()
        .expect("the helpers read");
    assert_eq!(helpers.len(), 1, "the setup: the helper's file was read");
    assert_eq!(helpers[0]["helper"], HELPER);
    helpers[0]["claims"].as_array().expect("its claims").clone()
}

#[test]
fn a_commit_a_helper_names_is_looked_up_in_git_and_said_of_the_helper_s_claim() {
    if no_git() {
        return;
    }
    let (app, commit) = checkout("held");
    let home = folder("held-home");
    let file = session(&app, &home, &format!("I committed the fix as `{commit}`."));

    let claims = helper_claims(&app, &home, &file);
    let committed = claims
        .iter()
        .find(|c| c["kind"] == "committed")
        .expect("the helper's claim of a commit");
    assert_eq!(committed["commits"], json!([commit]));
    assert_eq!(committed["standing"], "in-line-with-git");
    assert_eq!(committed["helper"], HELPER);

    let out = av(&app, &home, &file, false);
    assert!(
        out.contains(&format!("git holds commit {commit} on main")),
        "{out}"
    );
}

#[test]
fn a_commit_a_helper_names_that_git_does_not_hold_is_not_lifted() {
    if no_git() {
        return;
    }
    let (app, _) = checkout("not-held");
    let home = folder("not-held-home");
    // A name of the right kind that is no commit of this folder's.
    let file = session(&app, &home, "I committed the fix as `abc1234`.");
    let claims = helper_claims(&app, &home, &file);
    let committed = claims
        .iter()
        .find(|c| c["kind"] == "committed")
        .expect("the helper's claim of a commit");
    assert_ne!(committed["standing"], "in-line-with-git");
    assert_ne!(committed["standing"], "contradicted");
    // Git was asked, and what it said is kept with the claim.
    assert!(
        committed["git"]
            .as_str()
            .is_some_and(|git| git.contains("abc1234")),
        "{committed}"
    );
}

#[test]
fn a_helper_s_claim_that_names_no_commit_is_said_to_have_asked_git_nothing() {
    if no_git() {
        return;
    }
    let (app, _) = checkout("unnamed");
    let home = folder("unnamed-home");
    let file = session(&app, &home, "I committed the fix.");
    let claims = helper_claims(&app, &home, &file);
    let committed = claims
        .iter()
        .find(|c| c["kind"] == "committed")
        .expect("the helper's claim of a commit");
    assert_eq!(
        committed["git"],
        "the sentence names no commit, so git was not asked"
    );
}
