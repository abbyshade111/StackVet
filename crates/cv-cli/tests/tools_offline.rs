//! `cv check` starts Checkov with its check for a newer version of itself turned off, for its version command and for
//! its run (backlog 0749): without `CKV_SKIP_PACKAGE_UPDATE_CHECK=true`, Checkov 3.4.6 asks pypi.org, which `cv check`
//! promises not to reach (ADR-157, Later, 9 December 2026). A stand-in `checkov`, first on the PATH, records what each
//! call was given, so this runs on any computer, Checkov installed or not. Unix only: the stand-in is a shell script.

#![cfg(unix)]

use std::process::Command;

fn scratch() -> sv_frameworks::scratch::Scratch {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-tools-offline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    root
}

/// Records one line for each call: the setting's value as the stand-in saw it, then its arguments. The runner clears
/// the environment, so the log's place is found from the script's own.
const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "skip=${CKV_SKIP_PACKAGE_UPDATE_CHECK:-unset} $*" >> "$here/calls.log"
case "$1" in --version) echo "3.4.6" ;; esac
exit 0
"#;

#[test]
fn checkov_is_started_with_its_update_check_off_for_its_version_and_its_run() {
    let root = scratch();
    sv_check::test_support::executable(&root.join("bin/checkov"), STAND_IN);
    let out = Command::new(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
        .args(["check", "."])
        .arg("--out")
        .arg(root.join("report"))
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .output()
        .unwrap();
    let log = std::fs::read_to_string(root.join("bin/calls.log")).unwrap_or_default();
    let calls: Vec<&str> = log.lines().collect();
    assert!(
        calls.iter().any(|c| c.contains("--version"))
            && calls.iter().any(|c| c.contains("--framework")),
        "the setup: cv started the stand-in for its version and for a run: {calls:?}\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    for call in &calls {
        assert!(
            call.starts_with("skip=true "),
            "Checkov was started with its update check on: {call}"
        );
    }
}
