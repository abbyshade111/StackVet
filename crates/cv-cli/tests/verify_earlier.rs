//! `cv verify` says when a report is an earlier one put back over a newer one (the review of 23 December 2026), run as
//! a person runs it.

use std::path::Path;

fn cv(root: &Path, args: &[&dyn AsRef<std::ffi::OsStr>]) -> (i32, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args.iter().map(|a| a.as_ref()))
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .expect("cv runs");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn files(dir: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| (e.file_name(), std::fs::read(e.path()).unwrap()))
        .collect()
}

#[test]
fn an_earlier_report_put_back_is_said_to_be_earlier_and_needs_attention() {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-verify-earlier-{}",
        std::process::id()
    ));
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    let report = app.join("cv-report");
    std::fs::write(app.join("Dockerfile"), "FROM alpine:3.20\nUSER app\n").unwrap();
    cv(&root, &[&"check", &app, &"--no-tools"]);
    let first = files(&report);
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 0, "the setup: the first report verifies: {said}");

    // The folder is changed for the worse, and checked again.
    std::fs::write(app.join("Dockerfile"), "FROM alpine:latest\nUSER root\n").unwrap();
    cv(&root, &[&"check", &app, &"--no-tools"]);
    assert_ne!(
        first,
        files(&report),
        "the setup: the second report differs"
    );
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 0, "the newest report verifies: {said}");

    for (name, bytes) in &first {
        std::fs::write(report.join(name), bytes).unwrap();
    }
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("it is not the newest"), "{said}");
}
