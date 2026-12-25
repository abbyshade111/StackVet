//! `av report --fail-on not-assessed` exits 2 when a record it was asked to read could not be read, or a claim could
//! not be checked, and says which (backlog 0848), as `sv` and `cv` do; without it the exit code is as before.

use std::path::Path;
use std::process::Command;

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

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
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
        .is_ok_and(|o| o.status.success());
    assert!(ok, "git {args:?} failed in the test's setup");
}

#[test]
fn a_record_asked_for_and_not_read_fails_only_when_asked() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return;
    }
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-fail-on-{}",
        std::process::id()
    ));
    let (app, state) = (root.join("app"), root.join("state"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "print(1)\n").unwrap();
    git(&app, &["add", "-A"]);
    git(
        &app,
        &[
            "commit",
            "-qm",
            "start\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
        ],
    );
    let a = app.to_str().unwrap();

    // The setup: the tool's commit is something the record holds, so the report is made, and exits 0.
    let (plain, said, _) = av(&["report", a], &state);
    assert_eq!(plain, 0, "{said}");
    // Nothing asked for is missing: --fail-on not-assessed leaves it at 0.
    let (strict, said, err) = av(&["report", a, "--fail-on", "not-assessed"], &state);
    assert_eq!(strict, 0, "{said}{err}");

    // The hook record asked for, and there is none: still 0 unless asked, and 2 with the reason when asked.
    let (asked, said, _) = av(&["report", a, "--hook-record"], &state);
    assert_eq!(asked, 0, "{said}");
    let (failed, said, err) = av(
        &["report", a, "--hook-record", "--fail-on", "not-assessed"],
        &state,
    );
    assert_eq!(failed, 2, "{said}{err}");
    assert!(err.contains("the hook record was not read"), "{err}");

    // The report itself is as before: on standard output, with --json too.
    let (json, said, _) = av(
        &[
            "report",
            a,
            "--hook-record",
            "--json",
            "--fail-on",
            "not-assessed",
        ],
        &state,
    );
    assert_eq!(json, 2);
    assert!(
        serde_json::from_str::<serde_json::Value>(&said).is_ok(),
        "{said}"
    );

    // Only not-assessed: av judges nothing, so it has nothing that needs attention.
    let (wrong, _, err) = av(&["report", a, "--fail-on", "attention"], &state);
    assert_eq!(wrong, 3, "{err}");
    assert!(err.contains("--fail-on takes `not-assessed`"), "{err}");
}
