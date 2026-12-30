//! `cv check` on Terraform's own files (backlog 1039): the configuration that `tests/terraform_plan/plan/plan.json` was
//! made from by Terraform 1.17.3, read without a plan.

use std::path::Path;

fn config() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/terraform_plan/config/main.tf"),
    )
    .unwrap()
}

/// What `cv check` prints, its exit code, and its report, for a folder that holds `text` as `infra/main.tf`.
fn check(test: &str, text: &str, more: &[&str]) -> (String, i32, serde_json::Value) {
    let root = sv_frameworks::scratch::Scratch::new(format!("cv-terraform-source-{test}"));
    let app = root.path().join("app");
    std::fs::create_dir_all(app.join("infra")).unwrap();
    std::fs::write(app.join("infra/main.tf"), text).unwrap();
    let out = root.path().join("report");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(&app)
        .arg("--out")
        .arg(&out)
        .args(more)
        .output()
        .unwrap();
    let report = std::fs::read_to_string(out.join("report.json")).unwrap();
    (
        String::from_utf8(ran.stdout).unwrap(),
        ran.status.code().unwrap(),
        serde_json::from_str(&report).unwrap(),
    )
}

#[test]
fn the_real_configuration_gives_the_plan_s_findings_and_names_what_was_not_assessed() {
    let text = config();
    let (said, code, report) = check("real", &text, &["--no-tools", "--fail-on", "attention"]);
    let findings = report["checked"]["findings"].as_array().unwrap();
    // Each on the line that sets it.
    let written: Vec<(&str, &str)> = findings
        .iter()
        .map(|f| {
            assert_eq!(f["location"]["file"], "infra/main.tf");
            let line = usize::try_from(f["location"]["line"].as_u64().unwrap()).unwrap();
            let rule = f["rule_id"].as_str().unwrap();
            (rule, text.lines().nth(line - 1).unwrap().trim())
        })
        .map(|(rule, line)| (rule, line.split_whitespace().next().unwrap()))
        .collect();
    assert_eq!(
        written,
        [
            ("cv.container-root", "user"),
            ("cv.ecs-privileged", "privileged")
        ]
    );
    assert_eq!(code, 1, "{said}");
    // The open SSH port has no rule of cv's, so it is named and never passed over.
    assert!(said.contains("infra/main.tf (Terraform source)"), "{said}");
    let past = said
        .lines()
        .find(|l| l.contains("`aws_security_group`"))
        .unwrap_or_else(|| panic!("{said}"));
    assert!(past.contains("not assessed, safe or not"), "{past}");
}

#[test]
fn a_folder_of_terraform_is_not_told_that_it_holds_no_deployment_file() {
    let text = "resource \"aws_s3_bucket\" \"a\" {\n  bucket = var.name\n}\n";
    let (said, code, _) = check("bucket", text, &["--no-tools", "--fail-on", "not-assessed"]);
    assert!(said.contains("Read 1 deployment files"), "{said}");
    assert!(!said.contains("was found"), "{said}");
    assert_eq!(
        code, 2,
        "a kind of resource with no rule was not assessed: {said}"
    );
}

/// The outside tools are not given the file yet, and none of them is said to have found nothing in it.
#[test]
fn no_outside_tool_is_said_to_have_read_it() {
    let (said, _, report) = check("tools", &config(), &[]);
    let tools = report["outside_tools"]["tools"].as_array().unwrap();
    for tool in tools {
        assert!(
            tool["handed"].as_array().is_none_or(Vec::is_empty),
            "{tool}"
        );
    }
    for name in ["Checkov", "Trivy"] {
        let not_given = format!("cv does not give {name} Terraform's own files");
        assert!(said.contains(&not_given), "{name}: {said}");
    }
    assert!(
        !said.contains("does not give hadolint"),
        "hadolint reads no Terraform: {said}"
    );
}
