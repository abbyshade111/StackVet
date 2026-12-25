//! Every check a repository's rules require names the app whose result counts (the deep review of 23 December 2026).
//!
//! A required check with no source is met by a result of that name from anything that can write one to the commit.
//! `test` named GitHub Actions; "Decision records", the check that holds the code owner's review of a session's
//! change and the decision records, named nothing.

use std::path::Path;

#[test]
fn every_required_check_names_the_app_that_reports_it() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/rulesets.json");
    let rules: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut seen = Vec::new();
    for (repository, wanted) in rules["repositories"].as_object().unwrap() {
        for ruleset in wanted["rulesets"].as_array().unwrap() {
            for rule in ruleset["rules"].as_array().unwrap() {
                if rule["type"] != "required_status_checks" {
                    continue;
                }
                for check in rule["parameters"]["required_status_checks"]
                    .as_array()
                    .unwrap()
                {
                    let name = check["context"].as_str().unwrap();
                    assert!(
                        check["integration_id"].is_u64(),
                        "{repository}: the required check {name:?} names no app, so any result of that name counts"
                    );
                    seen.push(name.to_owned());
                }
            }
        }
    }
    // The setup: the two checks `main` requires here are among those read.
    for name in ["test", "Decision records"] {
        assert!(
            seen.iter().any(|s| s == name),
            "{name} is not a required check: {seen:?}"
        );
    }
}
