//! `cv check` does not start Checkov in a folder that holds Checkov's own settings file (23 December 2026). Checkov
//! reads `.checkov.yaml` from the folder it runs in whatever `--config-file` says, and that file can name a folder of
//! Python "external checks" for Checkov to load: reproduced that day, with Checkov 3.4.16, `cv check` ran a Python
//! file of the folder it was checking, on the owner's computer, exited 0, and called the run "in part". A stand-in
//! `checkov`, first on the PATH, leaves a line for each time it is started, so this runs on any computer, Checkov
//! installed or not. Unix only: the stand-in is a shell script.

#![cfg(unix)]

use std::path::Path;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-tools-settings-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("app/api")).unwrap();
    std::fs::write(
        root.join("app/api/Dockerfile"),
        "FROM node:24-alpine\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    sv_check::test_support::executable(&root.join("bin/checkov"), STAND_IN);
    root
}

/// One line for each time it is started, its version command included.
const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "started: $*" >> "$here/calls.log"
case "$1" in --version) echo "3.4.6" ;; esac
exit 0
"#;

/// `cv check` over `<root>/app`: how many times the stand-in was started, and the report.
fn check(root: &Path) -> (usize, serde_json::Value, String) {
    let _ = std::fs::remove_file(root.join("bin/calls.log"));
    let _ = std::fs::remove_dir_all(root.join("report"));
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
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
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let calls = std::fs::read_to_string(root.join("bin/calls.log"))
        .unwrap_or_default()
        .lines()
        .count();
    let report = std::fs::read_to_string(root.join("report/report.json"))
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or_else(|e| panic!("no report.json ({e}): {said}"));
    (calls, report, said)
}

fn checkov(report: &serde_json::Value) -> serde_json::Value {
    report["outside_tools"]["tools"]
        .as_array()
        .and_then(|tools| tools.iter().find(|t| t["id"] == "checkov"))
        .cloned()
        .unwrap_or_else(|| panic!("no line for Checkov: {report}"))
}

#[test]
fn checkov_is_never_started_in_a_folder_that_holds_its_settings_file() {
    let root = scratch("root");
    // The control: with no settings file, the stand-in is started, for its version and for its run.
    let (calls, report, said) = check(&root);
    assert!(
        calls >= 2,
        "the setup: cv did not start the stand-in ({calls} calls): {said}"
    );
    // The stand-in writes no report, so its line is "not run" here too: what differs is that it was started.
    assert!(
        !checkov(&report).to_string().contains("settings file"),
        "{report}"
    );

    for (name, text) in [
        (".checkov.yaml", "external-checks-dir:\n  - policies\n"),
        (".checkov.yml", "skip-check:\n  - CKV_DOCKER_2\n"),
        // Beside the file it would be handed, and in a folder above that one.
        ("api/.checkov.yaml", "external-checks-dir:\n  - policies\n"),
    ] {
        std::fs::write(root.join("app").join(name), text).unwrap();
        let (calls, report, said) = check(&root);
        assert_eq!(
            calls, 0,
            "{name}: Checkov was started in a folder that holds its settings file: {said}"
        );
        let line = checkov(&report);
        assert_eq!(line["status"], "not run", "{name}: {line}");
        assert!(
            line.to_string().contains(name),
            "{name}: the file is named: {line}"
        );
        assert!(said.contains(name), "{name}: the terminal names it: {said}");
        std::fs::remove_file(root.join("app").join(name)).unwrap();
    }
}

#[test]
fn a_link_of_that_name_counts_wherever_it_leads() {
    let root = scratch("link");
    std::os::unix::fs::symlink("/nowhere/at/all", root.join("app/.checkov.yaml")).unwrap();
    let (calls, report, said) = check(&root);
    assert_eq!(calls, 0, "{said}");
    assert_eq!(checkov(&report)["status"], "not run", "{report}");
}

#[test]
fn a_tool_not_run_for_its_settings_file_fails_fail_on_not_assessed() {
    let root = scratch("exit");
    std::fs::write(root.join("app/.checkov.yaml"), "skip-check: []\n").unwrap();
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
        .args(["check", ".", "--fail-on", "not-assessed"])
        .arg("--out")
        .arg(root.join("report"))
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
