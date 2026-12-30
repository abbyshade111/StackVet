//! `cv check` runs Checkov where the folder's own `.checkov.yaml` is not (23 December 2026, ADR-165). Checkov reads
//! `.checkov.yaml` from the folder it is started in whatever `--config-file` says, and that file can name a folder of
//! Python "external checks" for Checkov to load: reproduced that day, with Checkov 3.4.16, `cv check` ran a Python
//! file of the folder it was checking, exited 0, and called the run "in part". For some hours after, `cv` did not
//! start Checkov at all while the file was there. Now every outside tool is started in a private copy of the files it
//! is handed, which holds nothing else of the folder's. A stand-in `checkov`, first on the PATH, writes down where it
//! was started and whether a `.checkov.yaml` was there to obey, so this runs on any computer. Unix only: the stand-in
//! is a shell script.

#![cfg(unix)]

use std::path::Path;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-tools-settings-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("app/api/policies")).unwrap();
    std::fs::write(
        root.join("app/api/Dockerfile"),
        "FROM node:24-alpine\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    std::fs::write(root.join("app/api/policies/x.py"), "print('loaded')\n").unwrap();
    sv_check::test_support::executable(&root.join("bin/checkov"), STAND_IN);
    root
}

/// For each start: a line saying where, whether a settings file was there to obey (in that folder or beside a file
/// it was handed), and what the folder held. Then an empty report where Checkov writes its own, and its list
/// of what it read, so the run counts.
const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
obeyed=no
for at in . ./api; do
  for name in .checkov.yaml .checkov.yml; do
    if [ -e "$at/$name" ] || [ -L "$at/$name" ]; then obeyed=yes; fi
  done
done
echo "started in $PWD obeyed=$obeyed holding: $(find . | sort | tr '\n' ' ')" >> "$here/calls.log"
case "$1" in --version) echo "3.4.6"; exit 0 ;; esac
out=
while [ $# -gt 0 ]; do
  if [ "$1" = --output-file-path ]; then out="$2"; fi
  shift
done
mkdir -p "$out"
printf '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Checkov","rules":[]}},"results":[]}]}' > "$out/results_sarif.sarif"
printf '{"bomFormat":"CycloneDX","components":[{"purl":"pkg:dockerfile/cv/files/./api/Dockerfile/./api/Dockerfile.FROM@sha1:0"}]}' > "$out/results_cyclonedx.json"
exit 0
"#;

/// `cv check` over `<root>/app`, run from inside it: each line the stand-in left, the report, and what was printed.
fn check(root: &Path) -> (Vec<String>, serde_json::Value, String) {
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
        .map(str::to_owned)
        .collect();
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
fn checkov_runs_where_the_folders_settings_file_is_not() {
    let root = scratch("root");
    let app = sv_frameworks::paths::canonical(root.join("app")).unwrap();
    // The setup: started inside the folder, as it was until this day, the stand-in does see the file.
    std::fs::write(root.join("app/.checkov.yaml"), "skip-check: []\n").unwrap();
    let inside = std::process::Command::new(root.join("bin/checkov"))
        .arg("--version")
        .current_dir(root.join("app"))
        .output()
        .unwrap();
    assert!(inside.status.success());
    let seen = std::fs::read_to_string(root.join("bin/calls.log")).unwrap();
    assert!(
        seen.contains("obeyed=yes"),
        "the setup: the stand-in did not see the settings file: {seen}"
    );
    std::fs::remove_file(root.join("app/.checkov.yaml")).unwrap();

    for (name, text) in [
        (".checkov.yaml", "external-checks-dir:\n  - api/policies\n"),
        (".checkov.yml", "skip-check:\n  - CKV_DOCKER_2\n"),
        // Beside the file it is handed.
        ("api/.checkov.yaml", "external-checks-dir:\n  - policies\n"),
    ] {
        std::fs::write(root.join("app").join(name), text).unwrap();
        let (calls, report, said) = check(&root);
        assert!(
            calls.len() >= 2,
            "{name}: the stand-in was started for its version and its run: {calls:?}\n{said}"
        );
        for call in &calls {
            assert!(call.contains("obeyed=no"), "{name}: {call}");
            let at = call
                .strip_prefix("started in ")
                .and_then(|rest| rest.split(' ').next())
                .unwrap();
            assert!(
                !Path::new(at).starts_with(&app),
                "{name}: Checkov was started inside the folder being checked: {call}"
            );
        }
        // Where it ran held the Dockerfile it was handed and nothing else: no settings file, no Python.
        let run = calls.last().unwrap();
        assert!(
            run.ends_with("holding: . ./api ./api/Dockerfile "),
            "{name}: {run}"
        );
        let line = checkov(&report);
        assert_eq!(line["status"], "ran", "{name}: {line}\n{said}");
        std::fs::remove_file(root.join("app").join(name)).unwrap();
    }
}

#[test]
fn a_link_of_that_name_is_not_there_either() {
    let root = scratch("link");
    std::os::unix::fs::symlink("/nowhere/at/all", root.join("app/.checkov.yaml")).unwrap();
    let (calls, report, said) = check(&root);
    assert!(calls.len() >= 2, "{calls:?}\n{said}");
    assert!(
        calls.iter().all(|call| call.contains("obeyed=no")),
        "{calls:?}"
    );
    // In part, and only because the folder holds a link, which is met and not followed, by `cv` or by any tool.
    let line = checkov(&report);
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(line.to_string().contains(".checkov.yaml"), "{line}");
}

#[test]
fn nothing_made_for_the_run_is_left_in_the_folder_or_named_in_the_report() {
    let root = scratch("left");
    let before: Vec<_> = walk(&root.join("app"));
    let (_, report, said) = check(&root);
    assert_eq!(walk(&root.join("app")), before, "the folder was changed");
    assert!(!report.to_string().contains("sv-tools-"), "{report}");
    assert!(!said.contains("sv-tools-"), "{said}");
}

fn walk(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path.clone());
            }
            out.push(path.display().to_string());
        }
    }
    out.sort();
    out
}
