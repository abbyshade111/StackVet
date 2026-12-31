//! A deployment file in a folder named like test code is left out by `cv check`, and named as left out (backlog 1005):
//! on the terminal, in `report.json`, on the page of what was not examined, and in the SARIF notes.

use std::path::Path;

const MANIFEST: &str = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: sample\nspec:\n  template:\n    spec:\n      containers:\n        - name: sample\n          image: nginx\n          securityContext:\n            privileged: true\n";
const SAFE: &str = "FROM node:24-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nUSER node\n";
const ROOT: &str = "FROM node:24-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nUSER root\n";

struct Ran {
    code: i32,
    said: String,
    report: serde_json::Value,
    page: String,
    sarif: String,
}

fn folder(name: &str, files: &[(&str, &str)]) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::new(format!("cv-left-out-{name}"));
    for (file, text) in files {
        let path = root.join("app").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cv(root: &Path, more: &[&str]) -> Ran {
    let out = root.join(format!("out{}", more.len()));
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .args(more)
        .output()
        .unwrap();
    let read = |file: &str| std::fs::read_to_string(out.join(file)).unwrap_or_default();
    Ran {
        code: ran.status.code().unwrap(),
        said: flat(&String::from_utf8_lossy(&ran.stdout)),
        report: serde_json::from_str(&read("report.json")).unwrap(),
        page: flat(&read("not-examined.md")),
        sarif: read("report.sarif"),
    }
}

const STRICT: &[&str] = &["--fail-on", "not-assessed"];

#[test]
fn each_deployment_file_left_out_is_named_with_the_folder_that_did_it() {
    let root = folder(
        "named",
        &[
            ("Dockerfile", SAFE),
            ("tests/fixtures/deploy/deployment.yaml", MANIFEST),
            ("deploy/examples/Dockerfile", ROOT),
            // Neither is a deployment file, so neither is named.
            ("tests/data.yaml", "a: 1\n"),
            ("tests/package.json", "{}\n"),
        ],
    );
    let ran = cv(&root, &[]);
    for (file, kind, folder) in [
        (
            "tests/fixtures/deploy/deployment.yaml",
            "Kubernetes manifest",
            "tests",
        ),
        (
            "deploy/examples/Dockerfile",
            "Dockerfile",
            "deploy/examples",
        ),
    ] {
        let why =
            format!("it is in a folder named like test code (`{folder}`), which cv leaves out");
        assert!(
            ran.said
                .contains(&format!("Left out {file} ({kind}): {why}")),
            "{}",
            ran.said
        );
        for (name, text) in [("page", &ran.page), ("sarif", &ran.sarif)] {
            assert!(text.contains(file) && text.contains(&why), "{name}: {text}");
        }
    }
    let left = ran.report["checked"]["left_out"].as_array().unwrap();
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(left.iter().all(|l| l["named_not_the_app"] == false));
    // Not read is not found, and not a pass: the examined line says so, and the exit says so when asked.
    assert_eq!(ran.report["checked"]["findings"], serde_json::json!([]));
    assert_eq!(ran.report["examined"][0]["state"], "partly");
    assert_eq!(ran.code, 0, "{}", ran.said);
    assert_eq!(cv(&root, STRICT).code, 2);
}

#[test]
fn a_folder_with_nothing_left_out_says_nothing_of_it() {
    let root = folder("none", &[("Dockerfile", SAFE)]);
    let ran = cv(&root, STRICT);
    assert!(!ran.said.contains("Left out"), "{}", ran.said);
    assert_eq!(ran.report["checked"]["left_out"], serde_json::json!([]));
    assert_eq!(ran.report["examined"][0]["state"], "ran");
    assert_eq!(ran.code, 0, "{}", ran.said);
}

#[test]
fn when_every_deployment_file_is_left_out_cv_does_not_say_there_was_none() {
    let root = folder("all", &[("examples/deploy.yaml", MANIFEST)]);
    let ran = cv(&root, &[]);
    assert!(
        !ran.said.contains("Terraform plan was found"),
        "{}",
        ran.said
    );
    assert!(
        ran.said.contains("Left out examples/deploy.yaml"),
        "{}",
        ran.said
    );
    assert_eq!(ran.code, 2);
    let why = ran.report["examined"][0]["why"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(why.contains("left out"), "{why}");
}

/// The owner's word that the folder is not the app settles the gap, and not the naming (ADR-157, Later, 29 December
/// 2026). It settles nothing outside the folder named.
#[test]
fn a_folder_the_owner_named_as_not_the_app_is_said_and_is_no_gap() {
    let named = "[repository]\nnot-the-app = [\"tests/fixtures\"]\n";
    let root = folder(
        "declared",
        &[
            ("Dockerfile", SAFE),
            ("tests/fixtures/deployment.yaml", MANIFEST),
            ("stackvet.toml", named),
        ],
    );
    let ran = cv(&root, STRICT);
    assert_eq!(ran.code, 0, "{}", ran.said);
    assert!(
        ran.said.contains("Left out tests/fixtures/deployment.yaml"),
        "{}",
        ran.said
    );
    assert!(
        ran.page.contains("tests/fixtures/deployment.yaml"),
        "{}",
        ran.page
    );
    assert_eq!(
        ran.report["checked"]["left_out"][0]["named_not_the_app"],
        true
    );
    // It no longer says of a folder it does not read that findings there count.
    assert!(
        !ran.said.contains("Findings there still count"),
        "{}",
        ran.said
    );

    std::fs::create_dir_all(root.join("app/examples")).unwrap();
    std::fs::write(root.join("app/examples/Dockerfile"), ROOT).unwrap();
    assert_eq!(
        cv(&root, STRICT).code,
        2,
        "another folder left out is a gap still"
    );
}
