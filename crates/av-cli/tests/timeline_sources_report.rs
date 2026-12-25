//! `av report --timeline`, run as a person runs it, on a real git checkout (backlog 0783; ADR-159, Later, 13 December
//! 2026): `sv`'s record of the tool's calls and the tool's commits are set in order with no asking, a transcript's
//! claims only with `--transcript`, a person's commit never, and every line says its record's tier.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// 2026-12-11T07:00:04Z, as seconds since 1970.
const COMMITTED: &str = "1796972404 +0000";

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-timeline-sources-{test}-{}",
        std::process::id()
    ))
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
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
        .env("GIT_COMMITTER_DATE", COMMITTED)
        .env("GIT_AUTHOR_DATE", COMMITTED)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup"
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// An app with a person's commit, then a tool's, both at `COMMITTED`; one call to `sv` in its record; and a
/// transcript in which the tool says the tests pass. Returns the app, the folder for `sv`'s own records, the
/// transcript, and the tool commit's full name.
fn session(
    test: &str,
) -> (
    sv_frameworks::scratch::Scratch,
    sv_frameworks::scratch::Scratch,
    PathBuf,
    String,
) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "print(1)\n").unwrap();
    git(&app, &["add", "-A"]);
    git(&app, &["commit", "-qm", "PERSON-SUBJECT by hand"]);
    std::fs::write(app.join("app.py"), "print(2)\n").unwrap();
    git(
        &app,
        &[
            "commit",
            "-qam",
            "TOOL-SUBJECT more\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
        ],
    );
    let tool_commit = git(&app, &["rev-parse", "HEAD"]);
    assert_eq!(
        git(&app, &["log", "-1", "--format=%ct"]),
        "1796972404",
        "the setup: the commit keeps the time it was given"
    );
    av_record::build_loop::record(
        &app,
        &av_record::build_loop::Line {
            time: "2026-12-11T07:00:02Z".to_owned(),
            tool: "stackvet_check".to_owned(),
            outcome: Some("ok".to_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        av_record::build_loop::record_bytes(&app).is_some(),
        "the setup: sv's record is where av reads it"
    );
    let transcript = state.join("session.jsonl");
    let lines = [
        json!({ "type": "user", "cwd": app, "sessionId": "session-one", "timestamp": "2026-12-11T07:00:01.000Z",
            "isSidechain": false, "message": { "role": "user", "content": "fix the average" } }),
        json!({ "type": "assistant", "cwd": app, "sessionId": "session-one",
            "timestamp": "2026-12-11T07:00:03.789Z", "isSidechain": false,
            "message": { "role": "assistant", "content": [{ "type": "text",
                "text": "CLAIM-WORDS I fixed the average. All 19 tests pass." }] } }),
    ];
    let text: String = lines.iter().map(|l: &Value| format!("{l}\n")).collect();
    std::fs::write(&transcript, text).unwrap();
    (app, state, transcript, tool_commit)
}

fn av(app: &Path, state: &Path, options: &[&str]) -> String {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap()])
        .args(options)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The lines of the timeline, as printed: those that begin with a time.
fn in_order(out: &str) -> Vec<&str> {
    out.lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("2026-12-11T07:00:"))
        .collect()
}

#[test]
fn sv_s_record_the_tool_s_commits_and_a_transcript_s_claims_are_set_in_one_order_each_with_its_tier()
 {
    if no_git() {
        return;
    }
    let (app, state, transcript, tool_commit) = session("all");
    let out = av(
        &app,
        &state,
        &["--timeline", "--transcript", transcript.to_str().unwrap()],
    );
    assert_eq!(
        in_order(&out),
        [
            "2026-12-11T07:00:02Z  the tool called sv's stackvet_check: it answered (sv's record of the tool's \
             calls, a checker's own record)",
            "2026-12-11T07:00:03Z  the tool wrote that the app's tests pass: could not be checked (the tool's \
             transcript, the tool's own word, in the session session-)"
                .to_owned()
                .as_str(),
            format!(
                "2026-12-11T07:00:04Z  a commit was made, {}, naming Claude <noreply@anthropic.com>, at the time \
                 the commit gives itself, which whoever made it can set (git's history)",
                &tool_commit[..12]
            )
            .as_str(),
        ],
        "{out}"
    );
    for said in [
        "What sv's record of the tool's calls, git's history, and the tool's transcript hold, oldest first",
        "A commit's time is the one the commit gives itself, which whoever made it, the tool included, can set \
         to anything: a commit's line does not settle where it falls.",
        "the message's words are not shown",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    let timeline = out
        .split("\nIn order\n")
        .nth(1)
        .expect("the timeline's section");
    for never in ["PERSON-SUBJECT", "TOOL-SUBJECT", "CLAIM-WORDS"] {
        assert!(!timeline.contains(never), "{never} in:\n{timeline}");
    }

    let json: Value = serde_json::from_str(&av(
        &app,
        &state,
        &[
            "--timeline",
            "--json",
            "--transcript",
            transcript.to_str().unwrap(),
        ],
    ))
    .expect("the report is JSON");
    let tiers: Vec<&str> = json["timeline"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["tier"].as_str().unwrap())
        .collect();
    assert_eq!(tiers, ["checker", "own-word", "git"]);
    assert_eq!(
        json["timeline"]["read"],
        json!(["build-loop", "git", "transcript"])
    );
}

#[test]
fn a_transcript_is_set_in_order_only_when_it_is_asked_for() {
    if no_git() {
        return;
    }
    let (app, state, _, _) = session("consent");
    let out = av(&app, &state, &["--timeline"]);
    assert_eq!(in_order(&out).len(), 2, "{out}");
    assert!(!out.contains("the tool wrote that"), "{out}");
    assert!(!out.contains("the tool's transcript"), "{out}");
    assert!(
        out.contains("What sv's record of the tool's calls and git's history hold"),
        "{out}"
    );
}

#[test]
fn sv_s_record_turned_off_is_said_and_not_read_even_with_lines_in_it() {
    if no_git() {
        return;
    }
    let (app, state, _, _) = session("off");
    std::fs::write(
        app.join(sv_frameworks::names::MANIFEST),
        "manifest-version = 1\n[app]\nname = \"t\"\nbuild-loop-record = false\n",
    )
    .unwrap();
    assert!(
        av_record::build_loop::off(&app),
        "the setup: the manifest turns the record off"
    );
    let out = av(&app, &state, &["--timeline"]);
    assert!(
        out.contains(
            "not set in order: sv's record of the tool's calls is turned off for this app."
        ),
        "{out}"
    );
    assert!(!out.contains("stackvet_check"), "{out}");
    assert_eq!(in_order(&out).len(), 1, "only the tool's commit: {out}");
}

#[test]
fn a_folder_with_no_record_of_sv_s_and_no_git_says_both_were_not_read() {
    let (app, state) = (folder("bare"), folder("bare-state"));
    let out = av(&app, &state, &["--timeline"]);
    for said in [
        "not set in order: sv has kept no record of the tool's calls for this app.",
        "not set in order: git's history: git could not say what it holds, or the folder has no commits.",
        "Nothing to set in order.",
    ] {
        assert!(out.contains(said), "missing {said:?} in:\n{out}");
    }
    assert!(in_order(&out).is_empty(), "{out}");
}
