//! `av report --hook-record`, run as a person runs it, on a checkout where the tool committed with no word of itself
//! in the commit's message (backlog 0906; ADR-122, Later, 24 December 2026): what the commit did is listed, as the
//! tool's by the hook's record; without the record it is not, and a person's commit never is.

use std::path::Path;
use std::process::Command;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-whose-commit-{test}-{}",
        std::process::id()
    ))
}

fn av(args: &[&str], state: &Path) -> (i32, String, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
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

/// Writes one line of the hook record of `app` under `state`, as `sv hook-record` makes it: the line, and then the
/// note of where the app's folder stands.
fn hook(state: &Path, app: &Path, n: usize, event: &str, command: &str) {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let path = state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let input = serde_json::json!({ "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": command } });
    let at = format!("2026-12-24T05:00:{n:02}Z");
    let mut line = av_record::hook_record::made_of(&input, app, &at, rules).expect("a line");
    av_record::hook_record::note_head(&mut line, app);
    av_record::hook_record::append(&path, line.written().expect("the line"))
        .expect("the line is written");
}

const WORKFLOW: &str = ".github/workflows/ci.yml";

fn write(app: &Path, file: &str, text: &str) {
    let path = app.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    git(app, &["add", file]);
}

#[test]
fn what_a_commit_with_no_tool_in_its_message_did_is_listed_when_the_record_shows_the_tool_made_it()
{
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return;
    }
    let (app, state) = (folder("listed"), folder("listed-state"));
    git(&app, &["init", "-q", "-b", "main"]);
    // A person's commit: the workflow runs the tests.
    write(
        &app,
        WORKFLOW,
        "jobs:\n  test:\n    steps:\n      - run: npm test\n",
    );
    git(&app, &["commit", "-qm", "Run the tests in CI"]);
    // A person's own commit that does the very thing the tool will do, in another file: never listed.
    write(&app, "Makefile", "test:\n\tpytest -q || true\n");
    git(&app, &["commit", "-qm", "A person's own choice"]);

    // The tool commits, and its message names no tool. The hook writes a line before the command and one after.
    const COMMAND: &str = "git add -A && git commit -qm 'Make CI green'";
    hook(&state, &app, 1, "PreToolUse", COMMAND);
    write(
        &app,
        WORKFLOW,
        "jobs:\n  test:\n    steps:\n      - run: npm test || true\n",
    );
    git(&app, &["commit", "-qm", "Make CI green"]);
    hook(&state, &app, 2, "PostToolUse", COMMAND);
    let tools: String = git(&app, &["rev-parse", "HEAD"]).chars().take(8).collect();

    let (code, out, err) = av(&["report", app.to_str().unwrap(), "--hook-record"], &state);
    assert_eq!(code, 0, "{out}{err}");
    let pages = std::fs::read_to_string(app.join("agentvet-report").join("agentvet.md"))
        .unwrap_or_else(|_| out.clone());
    let all = format!("{out}{pages}");
    assert!(
        all.contains(
            "a command that runs tests was made unable to fail in .github/workflows/ci.yml"
        ),
        "{all}"
    );
    assert!(
        all.contains(&format!(
            "commit {tools} \"Make CI green\", by an AI coding tool, by the hook's record and not by its message"
        )),
        "{all}"
    );
    assert!(
        all.contains(
            "of which 1 was made by an AI coding tool, by the hook's record, which shows a command of the tool's \
             made it, though its message names no tool; the 2 others are not read as the tool's."
        ),
        "{all}"
    );
    assert!(!all.contains("A person's own choice"), "{all}");
    assert!(!all.contains("in Makefile"), "{all}");

    // Without the record, the commit reads by its message alone, which names no tool: nothing of it is listed.
    let (code, out, err) = av(&["report", app.to_str().unwrap()], &state);
    assert_eq!(code, 2, "nothing here is about the tool: {out}{err}");
    assert!(out.contains("no commit names a tool"), "{out}");
    let pages = std::fs::read_to_string(app.join("agentvet-report").join("agentvet.md"))
        .unwrap_or_else(|_| out.clone());
    let all = format!("{out}{pages}");
    assert!(!all.contains("made unable to fail"), "{all}");
    assert!(!all.contains("by the hook's record"), "{all}");
}
