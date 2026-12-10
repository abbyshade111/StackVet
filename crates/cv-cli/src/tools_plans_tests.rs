//! Trivy's findings in a Terraform plan, put on the plan (backlog 0736; the owner's choice, 10 December 2026). Trivy
//! 0.74.0 names them as a `main.tf` it makes from the plan, with its own lines.

use super::tools_tests::finding;
use super::*;

/// As Trivy 0.74.0 gave AWS-0107 for the plan in `tests/terraform_plan/` on 10 December 2026.
fn from_a_plan() -> Finding {
    let mut f = finding("trivy.AWS-0107", "main.tf");
    f.location.line = 21;
    f.description =
        "Artifact: main.tf\nType: terraformplan\nVulnerability AWS-0107\nSeverity: HIGH".to_owned();
    f
}

fn trivy() -> Adapter {
    load()
        .unwrap()
        .all()
        .iter()
        .find(|a| a.id == "trivy")
        .unwrap()
        .clone()
}

#[test]
fn with_one_plan_a_finding_is_put_on_it_keeping_where_trivy_said() {
    let mut found = vec![from_a_plan()];
    let said = place_plan_findings(&trivy(), &mut found, &["infra/plan.json".to_owned()]);
    assert_eq!(said, None, "one plan: the run is whole");
    assert_eq!(found[0].location.file, "infra/plan.json");
    assert_eq!(found[0].location.line, 1);
    assert!(
        found[0].description.contains("`main.tf`, line 21"),
        "{}",
        found[0].description
    );
}

#[test]
fn with_several_plans_each_is_named_and_the_run_is_partial() {
    let mut found = vec![from_a_plan()];
    let plans = ["a/plan.json".to_owned(), "b/plan.json".to_owned()];
    let said = place_plan_findings(&trivy(), &mut found, &plans).expect("the run line says why");
    assert!(said.contains("a/plan.json, b/plan.json"), "{said}");
    assert_eq!(found[0].location.file, "a/plan.json");
    assert!(
        found[0]
            .description
            .contains("`a/plan.json`, `b/plan.json`")
            && found[0].description.contains("not known"),
        "{}",
        found[0].description
    );
}

#[test]
fn a_finding_in_a_real_main_tf_or_from_another_tool_is_left_as_it_is() {
    let mut hcl = from_a_plan();
    hcl.description = "Artifact: main.tf\nType: terraform\nVulnerability AWS-0107".to_owned();
    let mut found = vec![hcl];
    assert_eq!(
        place_plan_findings(&trivy(), &mut found, &["infra/plan.json".to_owned()]),
        None
    );
    assert_eq!(found[0].location.file, "main.tf");
    assert_eq!(found[0].location.line, 21);
    let checkov = load()
        .unwrap()
        .all()
        .iter()
        .find(|a| a.id == "checkov")
        .unwrap()
        .clone();
    let mut found = vec![from_a_plan()];
    assert_eq!(
        place_plan_findings(&checkov, &mut found, &["infra/plan.json".to_owned()]),
        None
    );
    assert_eq!(found[0].location.file, "main.tf");
}
