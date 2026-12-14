//! Drift between a folder's Terraform plan and the live account (backlog 0733): each pair the same, different, and not
//! assessed with either side missing, and each tie that does not hold.

use super::*;
use cv_rules::outcome::Evidence;
use serde_json::json;

fn res(address: &str, kind: &str, values: Value) -> Value {
    json!({"address": address, "type": kind, "name": "x", "values": values})
}

fn cfg(address: &str, expressions: Value) -> Value {
    json!({"address": address, "expressions": expressions})
}

fn c(v: Value) -> Value {
    json!({"constant_value": v})
}

/// A plan as `terraform show -json` writes one: what Terraform worked out, and what the files wrote.
fn plan(planned: Vec<Value>, configured: Vec<Value>, owner: Option<&str>) -> Vec<(String, String)> {
    let mut providers = json!({});
    if let Some(o) = owner {
        providers["github"] = json!({"name": "github", "full_name": "registry.terraform.io/integrations/github",
            "expressions": {"owner": {"constant_value": o}}});
    } else {
        providers["github"] =
            json!({"name": "github", "full_name": "registry.terraform.io/integrations/github"});
    }
    let text = serde_json::to_string_pretty(&json!({
        "format_version": "1.2",
        "planned_values": {"root_module": {"resources": planned}},
        "configuration": {"provider_config": providers, "root_module": {"resources": configured}},
    }))
    .unwrap();
    vec![("infra/plan.json".to_owned(), text)]
}

fn by<'a>(all: &'a [Assessed], setting: &str) -> &'a Assessed {
    let found: Vec<&Assessed> = all.iter().filter(|a| a.setting == setting).collect();
    assert_eq!(found.len(), 1, "{setting}: {all:#?}");
    found[0]
}

fn differs(a: &Assessed) -> bool {
    matches!(a.outcome, Outcome::Joined { .. })
}

fn same(a: &Assessed) -> bool {
    matches!(a.outcome, Outcome::JoinHolds { .. })
}

fn why(a: &Assessed) -> &str {
    match &a.outcome {
        Outcome::Unknown { why } => why,
        other => panic!("{} was settled: {other:?}", a.setting),
    }
}

// ---- Cloudflare -------------------------------------------------------------------------------------------------

mod zone {
    use crate::cloudflare::cloudflare_tests::{Fake, user_token, whole};
    use crate::cloudflare::{Reading, Zone, read};

    pub fn reading(change: impl FnOnce(Fake) -> Fake) -> Reading {
        read(
            &Zone::parse("stackvet.dev").unwrap(),
            &user_token(),
            &mut change(whole()),
        )
    }
}

fn setting(address: &str, id: &str, zone_id: Option<&str>, value: Value) -> Value {
    let mut values = json!({"setting_id": id, "value": value});
    if let Some(z) = zone_id {
        values["zone_id"] = json!(z);
    }
    res(address, "cloudflare_zone_setting", values)
}

#[test]
fn a_zone_setting_the_plan_intends_is_compared_with_what_the_zone_holds() {
    let plans = plan(
        vec![
            setting(
                "cloudflare_zone_setting.ssl",
                "ssl",
                Some("z1"),
                json!("flexible"),
            ),
            setting(
                "cloudflare_zone_setting.tls",
                "min_tls_version",
                Some("z1"),
                json!("1.2"),
            ),
            setting(
                "cloudflare_zone_setting.hsts",
                "security_header",
                Some("z1"),
                json!({"strict_transport_security": {"enabled": true, "max_age": 86400}}),
            ),
        ],
        vec![],
        None,
    );
    let all = cloudflare(&plans, &zone::reading(|f| f));
    assert!(differs(by(&all, "ssl")), "{all:#?}");
    assert!(same(by(&all, "min_tls_version")));
    assert!(same(by(
        &all,
        "security_header.strict_transport_security.enabled"
    )));
    let age = by(&all, "security_header.strict_transport_security.max_age");
    match &age.outcome {
        Outcome::Joined { found, at } => {
            assert!(
                found.contains("`86400`") && found.contains("`31536000`"),
                "{found}"
            );
            assert_eq!(at.file, "infra/plan.json");
            assert!(at.line > 1, "the finding points at the resource's line");
        }
        other => panic!("{other:?}"),
    }
    // HSTS keys the plan leaves out intend nothing.
    assert!(!all.iter().any(|a| a.setting.ends_with(".preload")));
    let mut e = Evidence::default();
    for a in &all {
        e.add(&CLOUDFLARE_DRIFT, a);
    }
    assert_eq!(e.findings.len(), 2, "{:?}", e.findings);
    assert!(
        e.verified.is_empty(),
        "agreeing with the plan is not a credit"
    );
}

#[test]
fn a_zone_setting_is_tied_by_the_zone_s_id_or_a_zone_the_plan_makes_and_otherwise_not() {
    let other = plan(
        vec![setting(
            "cloudflare_zone_setting.ssl",
            "ssl",
            Some("z9"),
            json!("flexible"),
        )],
        vec![],
        None,
    );
    let all = cloudflare(&other, &zone::reading(|f| f));
    assert_eq!(all.len(), 1);
    assert!(why(&all[0]).contains("no Terraform plan in the folder manages the zone stackvet.dev"));
    // The zone made by the same plan, named as the zone is.
    let made = |name: &str| {
        plan(
            vec![
                res(
                    "cloudflare_zone.main",
                    "cloudflare_zone",
                    json!({"name": name}),
                ),
                setting(
                    "cloudflare_zone_setting.ssl",
                    "ssl",
                    None,
                    json!("flexible"),
                ),
            ],
            vec![cfg(
                "cloudflare_zone_setting.ssl",
                json!({"zone_id": {"references": ["cloudflare_zone.main.id", "cloudflare_zone.main"]}}),
            )],
            None,
        )
    };
    assert!(differs(by(
        &cloudflare(&made("stackvet.dev"), &zone::reading(|f| f)),
        "ssl"
    )));
    let elsewhere = cloudflare(&made("example.com"), &zone::reading(|f| f));
    assert!(
        why(&elsewhere[0]).contains("no Terraform plan"),
        "{elsewhere:?}"
    );
    // An ID left to apply time, through nothing the plan names.
    let open = plan(
        vec![setting(
            "cloudflare_zone_setting.ssl",
            "ssl",
            None,
            json!("flexible"),
        )],
        vec![],
        None,
    );
    let all = cloudflare(&open, &zone::reading(|f| f));
    assert!(
        why(&all[0]).contains("decided only when the plan is applied"),
        "{all:?}"
    );
}

#[test]
fn v4_s_override_is_compared_only_where_the_files_set_it() {
    let plans = plan(
        vec![res(
            "cloudflare_zone_settings_override.main",
            "cloudflare_zone_settings_override",
            json!({"zone_id": "z1", "settings": [{"ssl": "full", "tls_1_3": "off", "min_tls_version": "1.0",
                "security_header": [{"enabled": true, "max_age": 600, "preload": true}]}]}),
        )],
        vec![cfg(
            "cloudflare_zone_settings_override.main",
            json!({"zone_id": c(json!("z1")), "settings": [{"ssl": c(json!("full")),
                "security_header": [{"max_age": c(json!(600))}]}]}),
        )],
        None,
    );
    let all = cloudflare(&plans, &zone::reading(|f| f));
    assert_eq!(
        all.len(),
        2,
        "only ssl and max_age are the files': {all:#?}"
    );
    assert!(differs(by(&all, "ssl")));
    assert!(differs(by(
        &all,
        "security_header.strict_transport_security.max_age"
    )));
}

#[test]
fn either_side_missing_is_not_assessed() {
    let none = cloudflare(&[], &zone::reading(|f| f));
    assert!(
        why(&none[0]).contains("holds no Terraform plan"),
        "{none:?}"
    );
    let plans = plan(
        vec![
            setting(
                "cloudflare_zone_setting.tls",
                "min_tls_version",
                Some("z1"),
                json!("1.2"),
            ),
            setting(
                "cloudflare_zone_setting.auto",
                "ssl_automatic_mode",
                Some("z1"),
                json!("custom"),
            ),
        ],
        vec![],
        None,
    );
    let all = cloudflare(
        &plans,
        &zone::reading(|f| f.answer("/zones/z1/settings/min_tls_version", 403, "{}")),
    );
    assert!(why(by(&all, "min_tls_version")).contains("was not read"));
    assert!(why(by(&all, "ssl_automatic_mode")).contains("no Terraform attribute"));
}

// ---- GitHub -----------------------------------------------------------------------------------------------------

mod repository {
    use crate::github::github_tests::{Fake, fine, whole_repository};
    use crate::github::{Reading, Repo, read};

    pub fn reading(change: impl FnOnce(Fake) -> Fake) -> Reading {
        read(
            &Repo::parse("o/r").unwrap(),
            &fine(),
            &mut change(whole_repository()),
        )
    }
}

fn repo() -> github::Repo {
    github::Repo::parse("o/r").unwrap()
}

/// A resource and its configuration, with every value given written by the files.
fn written(address: &str, kind: &str, values: Value) -> (Value, Value) {
    let expressions: serde_json::Map<String, Value> = values
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), c(v.clone())))
        .collect();
    (
        res(address, kind, values),
        cfg(address, Value::Object(expressions)),
    )
}

fn github_plan(resources: Vec<(Value, Value)>, owner: Option<&str>) -> Vec<(String, String)> {
    let (planned, configured) = resources.into_iter().unzip();
    plan(planned, configured, owner)
}

#[test]
fn the_repository_s_simple_settings_are_compared() {
    let plans = github_plan(
        vec![
            written(
                "github_workflow_repository_permissions.r",
                "github_workflow_repository_permissions",
                json!({"repository": "r", "default_workflow_permissions": "write", "can_approve_pull_request_reviews": false}),
            ),
            written(
                "github_actions_repository_permissions.r",
                "github_actions_repository_permissions",
                json!({"repository": "r", "allowed_actions": "selected", "sha_pinning_required": false, "enabled": true}),
            ),
            written(
                "github_branch_default.r",
                "github_branch_default",
                json!({"repository": "r", "branch": "main"}),
            ),
            (
                res(
                    "github_repository.r",
                    "github_repository",
                    json!({"name": "r", "visibility": "private", "security_and_analysis": [{
                        "secret_scanning": [{"status": "enabled"}],
                        "secret_scanning_push_protection": [{"status": "disabled"}]}]}),
                ),
                cfg(
                    "github_repository.r",
                    json!({"name": c(json!("r")), "visibility": c(json!("private")), "security_and_analysis": [{
                        "secret_scanning": [{"status": c(json!("enabled"))}],
                        "secret_scanning_push_protection": [{"status": c(json!("disabled"))}]}]}),
                ),
            ),
        ],
        Some("o"),
    );
    let all = github(&plans, &repository::reading(|f| f), &repo());
    assert!(
        differs(by(&all, "default_workflow_permissions")),
        "{all:#?}"
    );
    assert!(same(by(&all, "can_approve_pull_request_reviews")));
    assert!(differs(by(&all, "allowed_actions")));
    assert!(same(by(&all, "sha_pinning_required")));
    assert!(same(by(&all, "enabled")));
    assert!(same(by(&all, "branch")));
    assert!(differs(by(&all, "visibility")), "the account is public");
    assert!(same(by(
        &all,
        "security_and_analysis.secret_scanning.status"
    )));
    assert!(differs(by(
        &all,
        "security_and_analysis.secret_scanning_push_protection.status"
    )));
}

#[test]
fn a_github_resource_is_tied_only_by_its_repository_and_a_written_owner() {
    let one = |owner, name: &str| {
        github_plan(
            vec![written(
                "github_branch_default.r",
                "github_branch_default",
                json!({"repository": name, "branch": "trunk"}),
            )],
            owner,
        )
    };
    let all = github(&one(None, "r"), &repository::reading(|f| f), &repo());
    assert!(why(&all[0]).contains("GITHUB_OWNER"), "{all:?}");
    for (owner, name) in [(Some("someone-else"), "r"), (Some("o"), "other")] {
        let all = github(&one(owner, name), &repository::reading(|f| f), &repo());
        assert_eq!(all.len(), 1);
        assert!(
            why(&all[0]).contains("no Terraform plan in the folder manages"),
            "{all:?}"
        );
    }
    assert!(differs(by(
        &github(&one(Some("O"), "r"), &repository::reading(|f| f), &repo()),
        "branch"
    )));
    let none = github(&[], &repository::reading(|f| f), &repo());
    assert!(why(&none[0]).contains("holds no Terraform plan"));
}

fn ruleset(name: &str, target: &str, rules: Value) -> (Value, Value) {
    written(
        &format!(
            "github_repository_ruleset.{}",
            name.to_lowercase().replace(' ', "_")
        ),
        "github_repository_ruleset",
        json!({"repository": "r", "name": name, "target": target, "enforcement": "active", "rules": [rules]}),
    )
}

#[test]
fn a_ruleset_is_matched_by_name_and_its_rule_types_compared_where_named_alike() {
    let plans = github_plan(
        vec![
            ruleset(
                "Main",
                "branch",
                json!({"pull_request": [{"required_approving_review_count": 1}], "deletion": true, "creation": false}),
            ),
            ruleset(
                "Release tags",
                "tag",
                json!({"creation": true, "required_signatures": true}),
            ),
            ruleset("Gone", "branch", json!({"deletion": true})),
        ],
        Some("o"),
    );
    let all = github(&plans, &repository::reading(|f| f), &repo());
    let of = |name: &str, setting: &str| {
        all.iter()
            .find(|a| a.unit.contains(&format!("ruleset `{name}`")) && a.setting == setting)
            .unwrap_or_else(|| panic!("{name} {setting}: {all:#?}"))
    };
    assert!(same(of("Main", "enforcement")));
    assert!(same(of("Main", "rules")), "{:?}", of("Main", "rules"));
    assert!(differs(of("Release tags", "rules")));
    match &of("Gone", "ruleset").outcome {
        Outcome::Joined { found, .. } => assert!(found.contains("holds none"), "{found}"),
        other => panic!("{other:?}"),
    }
    let scanning = github_plan(
        vec![ruleset(
            "Main",
            "branch",
            json!({"required_code_scanning": [{}]}),
        )],
        Some("o"),
    );
    let all = github(&scanning, &repository::reading(|f| f), &repo());
    assert!(why(by(&all, "rules")).contains("required_code_scanning"));
    assert!(
        same(by(&all, "enforcement")),
        "enforcement is still compared"
    );
}

#[test]
fn an_environment_is_matched_by_name_and_compared_where_the_files_set_it() {
    let plans = github_plan(
        vec![
            written(
                "github_repository_environment.release",
                "github_repository_environment",
                json!({"repository": "r", "environment": "release", "reviewers": [{"users": [1, 2], "teams": []}],
                    "prevent_self_review": true, "deployment_branch_policy": [{"protected_branches": false, "custom_branch_policies": true}]}),
            ),
            written(
                "github_repository_environment.prod",
                "github_repository_environment",
                json!({"repository": "r", "environment": "prod"}),
            ),
            written(
                "github_repository_environment.staging",
                "github_repository_environment",
                json!({"repository": "r", "environment": "staging", "wait_timer": 10}),
            ),
        ],
        Some("o"),
    );
    let all = github(&plans, &repository::reading(|f| f), &repo());
    let of = |env: &str, setting: &str| {
        all.iter()
            .find(|a| a.unit.contains(&format!("environment `{env}`")) && a.setting == setting)
            .unwrap_or_else(|| panic!("{env} {setting}: {all:#?}"))
    };
    assert!(differs(of("release", "reviewers")));
    assert!(differs(of("release", "prevent_self_review")));
    assert!(same(of("release", "deployment_branch_policy")));
    assert!(differs(of("prod", "environment")));
    assert!(
        !all.iter().any(|a| a.unit.contains("`staging`")),
        "wait_timer is not paired, and nothing else is set: {all:#?}"
    );
}

#[test]
fn classic_protection_is_compared_on_the_default_branch_when_it_was_read() {
    let plans = github_plan(
        vec![written(
            "github_branch_protection.main",
            "github_branch_protection",
            json!({"repository_id": "r", "pattern": "main", "required_pull_request_reviews": [{"required_approving_review_count": 1}]}),
        )],
        Some("o"),
    );
    // A ruleset already asks for pull requests, so classic protection is not read.
    let all = github(&plans, &repository::reading(|f| f), &repo());
    assert!(why(by(&all, "required_pull_request_reviews")).contains("classic branch protection"));
    let unprotected = |f: crate::github::github_tests::Fake| {
        f.ok("/repos/o/r/rules/branches/main", "[]").ok(
            "/repos/o/r/branches/main/protection",
            r#"{"enforce_admins":{"enabled":true}}"#,
        )
    };
    let all = github(&plans, &repository::reading(unprotected), &repo());
    assert!(
        differs(by(&all, "required_pull_request_reviews")),
        "{all:#?}"
    );
}

#[test]
fn a_plan_in_a_folder_is_kept_for_drift() {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-drift-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("infra")).unwrap();
    let plans = plan(
        vec![setting(
            "cloudflare_zone_setting.ssl",
            "ssl",
            Some("z1"),
            json!("flexible"),
        )],
        vec![],
        None,
    );
    std::fs::write(root.join("infra/plan.json"), &plans[0].1).unwrap();
    let folder = cv_rules::Folder::read(&root);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        folder.plans.len(),
        1,
        "read {:?}, unread {:?}",
        folder.read,
        folder.unread
    );
    assert!(differs(by(
        &cloudflare(&folder.plans, &zone::reading(|f| f)),
        "ssl"
    )));
}

#[test]
fn protection_for_another_branch_is_passed_over() {
    let plans = github_plan(
        vec![written(
            "github_branch_protection.release",
            "github_branch_protection",
            json!({"repository_id": "r", "pattern": "release/*", "required_pull_request_reviews": [{}]}),
        )],
        Some("o"),
    );
    let unprotected = |f: crate::github::github_tests::Fake| {
        f.ok("/repos/o/r/rules/branches/main", "[]").ok(
            "/repos/o/r/branches/main/protection",
            r#"{"enforce_admins":{"enabled":true}}"#,
        )
    };
    let all = github(&plans, &repository::reading(unprotected), &repo());
    assert_eq!(all.len(), 1, "{all:#?}");
    assert!(
        why(&all[0]).contains("no Terraform plan in the folder manages"),
        "classic protection is read for the default branch only: {all:#?}"
    );
}
