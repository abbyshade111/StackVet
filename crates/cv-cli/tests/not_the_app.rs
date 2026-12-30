//! `cv check` over a repository whose `stackvet.toml` names folders as not the app (backlog 0756 and 1005; ADR-157,
//! Later, 29 December 2026). A finding in such a folder is listed apart and still counts, `cv`'s own and a tool's alike.
//! A folder that is also named like test code is read by neither, and the file left out is named.
//!
//! `cv`'s own rules are asked on every computer. A stand-in `trivy`, first on the PATH, reports each manifest it is
//! handed and nothing else, so what a tool is handed is held where Trivy is not installed too; it is a shell script, so
//! that part runs on Unix. The real Trivy is asked the same where it is installed, and without it that part says so.

use std::path::Path;

const MANIFEST: &str = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: sample\nspec:\n  template:\n    spec:\n      containers:\n        - name: sample\n          image: nginx\n          securityContext:\n            privileged: true\n";

const BOTH: &str = "[repository]\nnot-the-app = [\"sandbox\", \"tests/fixtures\"]\n";

fn repository(name: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::new(format!("cv-not-the-app-e2e-{name}"));
    for (file, text) in [
        (
            "Dockerfile",
            "FROM node:24-alpine\nUSER node\nCMD [\"node\", \"index.js\"]\n",
        ),
        ("sandbox/Dockerfile", "FROM node:24-alpine\nUSER root\n"),
        ("sandbox/deploy/deployment.yaml", MANIFEST),
        (
            "tests/fixtures/Dockerfile",
            "FROM node:24-alpine\nUSER root\n",
        ),
        ("tests/fixtures/deploy/deployment.yaml", MANIFEST),
        ("stackvet.toml", BOTH),
    ] {
        let path = root.join("app").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

/// The exit status, what was printed, and `report.json`.
fn check(root: &Path, more: &[&str], path: Option<String>) -> (i32, String, serde_json::Value) {
    let mut command = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"));
    command
        .current_dir(root.join("app"))
        .args(["check", "."])
        .args(more)
        .arg("--out")
        .arg(root.join("report"));
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let out = command.output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let report = std::fs::read_to_string(root.join("report/report.json"))
        .unwrap_or_else(|e| panic!("no report.json ({e}): {said}"));
    (
        out.status.code().unwrap(),
        said,
        serde_json::from_str(&report).unwrap(),
    )
}

/// Whether each of `findings` in a folder starting `folder` is marked, for those there are.
fn marked(findings: &serde_json::Value, folder: &str) -> Vec<bool> {
    findings
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            f["location"]["file"]
                .as_str()
                .unwrap_or("")
                .starts_with(folder)
        })
        .map(|f| f["marked_test_code"] == true)
        .collect()
}

#[test]
fn cv_s_own_finding_in_a_folder_named_as_not_the_app_is_listed_apart_and_still_counts() {
    let root = repository("own");
    let (code, said, report) = check(&root, &["--no-tools", "--fail-on", "attention"], None);
    let findings = &report["checked"]["findings"];
    assert!(
        !marked(findings, "sandbox/").is_empty(),
        "the setup: {said}"
    );
    assert!(
        marked(findings, "sandbox/").iter().all(|m| *m),
        "{findings}"
    );
    assert_eq!(code, 1, "a finding there counts: {said}");
    assert!(marked(findings, "tests/fixtures/").is_empty(), "{findings}");
    assert_eq!(
        report["not_the_app"]["folders"],
        serde_json::json!(["sandbox", "tests/fixtures"])
    );
    // What is said of each folder is true of it.
    assert!(
        said.contains("not the app: sandbox. Findings there still count, and are listed apart."),
        "{said}"
    );
    assert!(
        said.contains("not the app: tests/fixtures. cv reads nothing there"),
        "{said}"
    );
    for file in ["Dockerfile", "deploy/deployment.yaml"] {
        assert!(
            said.contains(&format!("Left out tests/fixtures/{file}")),
            "{said}"
        );
    }
}

/// What holds of a tool's findings, whoever the tool is.
fn a_tools_findings(said: &str, report: &serde_json::Value) {
    let findings = &report["outside_tools"]["findings"];
    let sandbox = marked(findings, "sandbox/");
    assert!(
        !sandbox.is_empty(),
        "the setup: Trivy reported the manifest: {said}"
    );
    assert!(sandbox.iter().all(|m| *m), "not listed apart: {findings}");
    assert!(
        said.contains("In folders stackvet.toml names as not the app"),
        "{said}"
    );
    assert!(marked(findings, "tests/fixtures/").is_empty(), "{findings}");
}

#[cfg(unix)]
#[test]
fn a_tool_is_handed_the_folder_named_and_not_the_one_named_like_test_code() {
    // Reports a file system that is not read-only in each `deployment.yaml` under the folder it is given last: a rule cv
    // has none of its own for, or the finding would be folded into cv's (backlog 0904).
    const STAND_IN: &str = r#"#!/bin/sh
case "$1" in --version) echo "Version: 0.74.0"; exit 0 ;; esac
step="$1"
out=
dir=
while [ $# -gt 0 ]; do
  if [ "$1" = -o ]; then out="$2"; fi
  dir="$1"
  shift
done
# It looks once, naming what it read, and then writes what it found as SARIF.
if [ "$step" = convert ]; then mv "$dir.sarif" "$out"; exit 0; fi
printf '{"SchemaVersion":2}' > "$out"
results=
for file in $(cd "$dir" && find . -name deployment.yaml | sort | sed 's|^\./||'); do
  if [ -n "$results" ]; then results="$results,"; fi
  results="$results{\"ruleId\":\"KSV-0014\",\"level\":\"error\",\"message\":{\"text\":\"not read-only\"},\"locations\":[{\"physicalLocation\":{\"artifactLocation\":{\"uri\":\"$file\"},\"region\":{\"startLine\":12}}}]}"
done
printf '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Trivy","rules":[]}},"results":[%s]}]}' "$results" > "$out.sarif"
"#;
    let root = repository("stand-in");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    sv_check::test_support::executable(&root.join("bin/trivy"), STAND_IN);
    let path = format!("{}:/usr/bin:/bin", root.join("bin").display());
    let (_, said, report) = check(&root, &[], Some(path));
    a_tools_findings(&said, &report);
}

#[test]
fn the_real_trivy_s_findings_are_listed_apart_the_same_way() {
    if !std::process::Command::new("trivy")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        println!("trivy is not installed here, so only the stand-in was asked");
        return;
    }
    let root = repository("real");
    let (_, said, report) = check(&root, &[], None);
    a_tools_findings(&said, &report);
}
