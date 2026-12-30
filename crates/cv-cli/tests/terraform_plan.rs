//! `cv check` on a real Terraform plan (backlog 0736; ADR-157, Later, 10 December 2026): `tests/terraform_plan/`, made
//! by Terraform 1.17.3 with nothing applied. Where Checkov and Trivy are installed, each reports the open SSH port it
//! was measured to report; neither reported the root, privileged ECS container, which `cv`'s own rule does. Trivy names
//! its plan findings as a `main.tf` it makes from the plan, and they are put on the plan instead (the owner's choice,
//! 10 December 2026). A plan `cv` cannot read is never handed to a tool, and is said as not assessed.

use std::path::Path;
use std::process::Command;

fn plan() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/terraform_plan/plan/plan.json"),
    )
    .unwrap()
}

fn folder(test: &str, files: &[(&str, &str)]) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-terraform-plan-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join("app").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn cv(root: &Path, path_env: Option<&str>) -> (i32, serde_json::Value) {
    let out = root.join("report");
    let mut command = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"));
    command
        .current_dir(root.join("app"))
        .args(["check", ".", "--fail-on", "not-assessed"])
        .arg("--out")
        .arg(&out);
    if let Some(path) = path_env {
        command.env("PATH", path);
    }
    let ran = command.output().unwrap();
    let report = std::fs::read_to_string(out.join("report.json")).unwrap_or_default();
    (
        ran.status.code().unwrap(),
        serde_json::from_str(&report).unwrap_or_default(),
    )
}

fn installed(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn tool<'r>(report: &'r serde_json::Value, id: &str) -> &'r serde_json::Value {
    report["outside_tools"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id)
        .unwrap()
}

fn findings(report: &serde_json::Value) -> Vec<&serde_json::Value> {
    report["checked"]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(
            report["outside_tools"]["findings"]
                .as_array()
                .into_iter()
                .flatten(),
        )
        .collect()
}

#[test]
fn the_real_plan_is_read_by_cv_and_each_installed_tool_reports_the_open_ssh_port_on_the_plan() {
    let plan = plan();
    let root = folder("real", &[("infra/plan.json", &plan)]);
    let (_, report) = cv(&root, None);
    assert_eq!(
        report["checked"]["read"][0][1], "infra/plan.json",
        "the setup: cv read the plan: {}",
        report["checked"]
    );
    // cv's own rule finds the root container, which neither tool reported (10 December 2026).
    let all = findings(&report);
    assert!(
        all.iter()
            .any(|f| f["rule_id"] == "cv.container-root"
                && f["location"]["file"] == "infra/plan.json"),
        "{all:?}"
    );
    // The same container is privileged (backlog 1045), and the security group is named as having no rule of cv's.
    assert!(
        all.iter().any(|f| f["rule_id"] == "cv.ecs-privileged"),
        "{all:?}"
    );
    let past = &report["checked"]["read_past"];
    assert!(past.to_string().contains("aws_security_group"), "{past}");
    let on_plan = |rule: &str| {
        all.iter()
            .any(|f| f["rule_id"] == rule && f["location"]["file"] == "infra/plan.json")
    };
    if installed("checkov") {
        assert_eq!(
            tool(&report, "checkov")["status"],
            "ran",
            "{}",
            tool(&report, "checkov")
        );
        assert!(
            on_plan("checkov.CKV_AWS_24"),
            "Checkov's open SSH port: {all:?}"
        );
    } else {
        println!("Checkov is not installed here, so its half of this test was not run");
    }
    if installed("trivy") {
        assert_eq!(
            tool(&report, "trivy")["status"],
            "ran",
            "{}",
            tool(&report, "trivy")
        );
        assert!(
            on_plan("trivy.AWS-0107"),
            "Trivy's open SSH port, put on the plan: {all:?}"
        );
        assert!(
            !all.iter().any(|f| f["location"]["file"] == "main.tf"),
            "no finding is left on Trivy's own main.tf: {all:?}"
        );
    } else {
        println!("Trivy is not installed here, so its half of this test was not run");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_plan_cv_cannot_read_is_handed_to_no_tool_and_said_as_not_assessed() {
    let plan = plan();
    // The same plan, cut short: JSON no reader can parse.
    let root = folder("cut", &[("infra/plan.json", &plan[..plan.len() / 2])]);
    let (code, report) = cv(&root, None);
    assert_eq!(code, 2, "not assessed, never a pass: {}", report["checked"]);
    assert!(
        report["checked"]["unread"]
            .to_string()
            .contains("infra/plan.json"),
        "the plan is named as not read: {}",
        report["checked"]
    );
    for id in ["checkov", "trivy"] {
        let line = tool(&report, id);
        assert_eq!(line["status"], "not run", "{line}");
        assert_eq!(line["findings"], 0, "{line}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
