//! `cv check` with the real tools (backlog 0757): Checkov and Trivy both report a Dockerfile with no HEALTHCHECK, and
//! `cv` shows it once, naming both. Where either tool is not installed, this says so and checks nothing, as `tools.rs`
//! does.

use std::process::Command;

fn installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn checkov_and_trivy_saying_no_healthcheck_is_one_finding_naming_both() {
    if !(installed("checkov") && installed("trivy")) {
        println!(
            "Checkov or Trivy is not installed here, so two tools agreeing could not be tried"
        );
        return;
    }
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-tools-shared-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nUSER node\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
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
    let healthcheck: Vec<&serde_json::Value> = findings
        .iter()
        .filter(|f| {
            matches!(
                f["rule_id"].as_str(),
                Some("checkov.CKV_DOCKER_2" | "trivy.DS-0026")
            )
        })
        .collect();
    assert_eq!(healthcheck.len(), 1, "shown twice: {said}");
    assert_eq!(
        healthcheck[0]["also_reported_by"],
        serde_json::json!(["trivy.DS-0026"]),
        "{said}"
    );
    assert!(
        said.contains("checkov.CKV_DOCKER_2, also trivy.DS-0026"),
        "{said}"
    );
}
