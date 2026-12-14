//! `cv check` over a repository whose `stackvet.toml` names a fixtures folder as not the app (backlog 0756): Trivy, handed
//! the whole folder, reports the fixtures too, and those findings are listed apart, still counted. Run with the real
//! Trivy where it is installed; without it, the part that needs it says so and is skipped, as `tools.rs` does.

use std::path::Path;
use std::process::Command;

const MANIFEST: &str = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: sample\nspec:\n  template:\n    spec:\n      containers:\n        - name: sample\n          image: nginx\n          securityContext:\n            privileged: true\n";

fn installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn trivy_s_findings_in_a_folder_named_as_not_the_app_are_listed_apart_and_still_counted() {
    if !installed("trivy") {
        println!(
            "trivy is not installed here, so its findings in a fixtures folder could not be listed apart"
        );
        return;
    }
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-not-the-app-e2e-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join("app");
    std::fs::create_dir_all(app.join("tests/fixtures/deploy")).unwrap();
    std::fs::write(
        app.join("Dockerfile"),
        "FROM node:24-alpine\nUSER node\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    std::fs::write(app.join("tests/fixtures/deploy/deployment.yaml"), MANIFEST).unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        "[repository]\nnot-the-app = [\"tests/fixtures\"]\n",
    )
    .unwrap();
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(&app)
        .args(["check", "."])
        .arg("--out")
        .arg(root.join("report"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("report/report.json")).unwrap())
            .unwrap();
    let findings = report["outside_tools"]["findings"].as_array().unwrap();
    let in_fixtures: Vec<&serde_json::Value> = findings
        .iter()
        .filter(|f| {
            f["location"]["file"]
                .as_str()
                .unwrap_or("")
                .starts_with("tests/fixtures/")
        })
        .collect();
    assert!(
        !in_fixtures.is_empty(),
        "the setup: Trivy reported the fixture: {said}"
    );
    for f in &in_fixtures {
        assert_eq!(
            f["marked_test_code"], true,
            "a fixture's finding is not listed apart: {f}"
        );
    }
    assert!(Path::new(&root.join("report/report.json")).is_file());
    assert_eq!(
        report["not_the_app"]["folders"],
        serde_json::json!(["tests/fixtures"])
    );
    assert!(
        said.contains("In folders stackvet.toml names as not the app"),
        "{said}"
    );
}
